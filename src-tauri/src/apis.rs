//! Third-party APIs an app calls (an AI model's API, SMS, maps…), in general: the AI finds them in the code and shows the
//! connect step for one (`show connect` with service `api-<slug>`, its name, key names and where to make a key). Pubbi keeps
//! what was found on the project (`p.apis`), saves the key as an account (once, for every project; kind `api-<slug>`), and
//! puts it where the code reads it: the project's .env, and Supabase's function secrets when a server function reads it.
//! No list of known APIs: the AI reads the code. Services with their own setup (Supabase, Stripe…) live in connect.rs.
use crate::store;
use serde_json::{json, Value};
use std::path::Path;

type R<T> = Result<T, String>;
type St<'a> = tauri::State<'a, std::sync::Arc<crate::State>>;

/// An API account kind: `api-` and a short lowercase slug.
pub(crate) fn is_api(kind: &str) -> bool {
    kind.strip_prefix("api-").is_some_and(|s| !s.is_empty() && s.len() <= 30 && s.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-'))
}
/// A key name as code writes it: CAPS, digits and underscores.
fn key_ok(k: &str) -> bool { !k.is_empty() && k.len() <= 60 && k.bytes().all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'_') }

/// The AI's connect step for an API: kept on the project (so Accounts shows it, connected or not), cleaned for the page.
pub(crate) fn seen(st: &crate::State, pid: &str, a: &Value) -> R<Value> {
    let kind = a["service"].as_str().unwrap_or("");
    let keys: Vec<String> = a["keys"].as_array().into_iter().flatten().filter_map(|k| k.as_str()).filter(|k| key_ok(k)).map(String::from).take(6).collect();
    if keys.is_empty() { return Err("an API's connect step needs `keys`: the key names the code reads, like XAI_API_KEY".into()) }
    let name: String = a["name"].as_str().unwrap_or(&kind[4..]).chars().take(40).collect();
    let url = a["url"].as_str().filter(|u| u.starts_with("https://")).unwrap_or("");
    let v = json!({"kind": kind, "name": name, "keys": keys, "url": url});
    let mut cfg = st.cfg.lock().unwrap();
    if let Some(p) = cfg.projects.iter_mut().find(|p| p.id == pid) {
        p.apis.retain(|x| x["kind"] != kind);
        p.apis.push(v.clone());
        store::save(&cfg);
    }
    Ok(v)
}

/// The secret-looking names a project's Supabase server functions read (Deno.env.get), Supabase's own SUPABASE_* aside.
pub(crate) fn fn_secrets(dir: &str) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    let mut stack = vec![Path::new(dir).join("supabase").join("functions")];
    while let Some(d) = stack.pop() {
        for e in std::fs::read_dir(&d).into_iter().flatten().flatten() {
            let p = e.path();
            if p.is_dir() { stack.push(p); continue }
            if !p.extension().is_some_and(|x| matches!(x.to_str(), Some("ts" | "js" | "tsx" | "mjs"))) { continue }
            let t = std::fs::read_to_string(&p).unwrap_or_default();
            for part in t.split("env.get(").skip(1) {
                let n: String = part.trim_start_matches(['\'', '"', '`']).chars().take_while(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || *c == '_').collect();
                if key_ok(&n) && !n.starts_with("SUPABASE_") && !out.contains(&n) { out.push(n); }
            }
        }
    }
    out
}

/// The APIs the AI found in this project's code, each with its state: "connected" (an account of it is picked), "env" (its keys
/// are only in .env: one press keeps them as a connection) or "missing".
#[tauri::command(async)]
pub(crate) fn api_found(st: St, pid: String) -> R<Value> {
    let p = st.project(&pid).ok_or("no such project")?;
    let devs = st.cfg.lock().unwrap().devs.clone();
    let env = store::env_parse(&store::env_text(&Path::new(&p.path).join(".env")).unwrap_or_default());
    let fns = fn_secrets(&p.path);
    Ok(json!(p.apis.iter().map(|a| {
        let kind = a["kind"].as_str().unwrap_or("");
        let keys: Vec<&str> = a["keys"].as_array().into_iter().flatten().filter_map(|k| k.as_str()).collect();
        let acct = devs.iter().find(|d| d.kind == kind && p.devs.contains(&d.id));
        let state = if acct.is_some() { "connected" } else if !keys.is_empty() && keys.iter().all(|k| env.iter().any(|(x, v)| x == k && !v.is_empty())) { "env" } else { "missing" };
        json!({"kind": kind, "name": a["name"], "keys": keys, "url": a["url"], "supabase": keys.iter().any(|k| fns.iter().any(|f| f == k)), "state": state, "acct": acct.map(|d| d.name.clone())})
    }).collect::<Vec<_>>()))
}

/// Keys already in the project's .env kept as a Pubbi connection (for every project), without the page or the AI seeing them.
#[tauri::command(async)]
pub(crate) fn api_adopt(st: St, pid: String, kind: String) -> R<String> {
    let p = st.project(&pid).ok_or("no such project")?;
    let a = p.apis.iter().find(|a| a["kind"] == kind.as_str()).ok_or("the AI hasn't found that API in this project")?.clone();
    let name = a["name"].as_str().unwrap_or(&kind).to_string();
    let env = store::env_parse(&store::env_text(&Path::new(&p.path).join(".env")).unwrap_or_default());
    let keys: Vec<(String, String)> = a["keys"].as_array().into_iter().flatten().filter_map(|k| k.as_str())
        .filter_map(|k| env.iter().find(|(x, v)| x == k && !v.is_empty()).cloned()).collect();
    if keys.is_empty() { return Err(format!("{} has no {name} key in .env", p.name)) }
    let taken: Vec<String> = st.cfg.lock().unwrap().devs.iter().map(|d| d.name.clone()).collect();
    let n = (1..).map(|i| if i == 1 { name.clone() } else { format!("{name} {i}") }).find(|n| !taken.contains(n)).unwrap();
    let d = crate::setup::dev_put(&st, String::new(), kind, n, keys)?;
    use_in(&st, &pid, &d.id);
    Ok(format!("{name} is kept as a connection: {}", d.name))
}
/// The project takes this account (in place of another of the same kind).
pub(crate) fn use_in(st: &crate::State, pid: &str, id: &str) {
    let mut cfg = st.cfg.lock().unwrap();
    let kind = cfg.devs.iter().find(|d| d.id == id).map(|d| d.kind.clone()).unwrap_or_default();
    let others: Vec<String> = cfg.devs.iter().filter(|x| x.kind == kind && x.id != id).map(|x| x.id.clone()).collect();
    if let Some(p) = cfg.projects.iter_mut().find(|p| p.id == pid) {
        p.devs.retain(|x| !others.contains(x));
        if !p.devs.iter().any(|x| x == id) { p.devs.push(id.into()); }
    }
    store::save(&cfg);
}
