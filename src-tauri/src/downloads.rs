//! The AI's `download` tool: Pubbi fetches big files (models, installers) itself, so the chat shows each one as its name with a
//! live progress bar instead of "x of y MB" lines from a shell. Each file runs in its own thread (three at a time), resumes from
//! its `.part` after a break or a restart, and signs in to Hugging Face / Civitai with the key in the project's .env, the
//! environment or the Hugging Face CLI's token file: the AI never sees it. The call waits a little; what is still running when
//! it returns ends with a message to the AI from Pubbi.
use crate::store;
use serde_json::{json, Value};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Manager};

/// One file: `state` = wait | run | done | err | stop. `told` = the AI already has the outcome (from the call itself).
#[derive(serde::Serialize, Clone, Debug, Default)]
pub struct Dl { pub id: String, pub batch: String, pub pid: String, pub name: String, pub url: String, pub path: String,
    pub got: u64, pub total: u64, pub bps: u64, pub state: String, pub err: String, #[serde(skip)] told: bool }

static DLS: Mutex<Vec<Dl>> = Mutex::new(vec![]);
static STOP: Mutex<Vec<(String, Arc<AtomicBool>)>> = Mutex::new(vec![]);
const PARALLEL: usize = 3;

fn put(app: &AppHandle, d: &Dl) {
    { let mut l = DLS.lock().unwrap(); if let Some(x) = l.iter_mut().find(|x| x.id == d.id) { let told = x.told; *x = d.clone(); x.told = told; } else { l.push(d.clone()); } }
    crate::claude::emit(app, "dl", serde_json::to_value(d).unwrap_or_default());
}

/// The page asks after a restart which downloads still run (the rest of a shown card stopped with Pubbi).
#[tauri::command]
pub(crate) fn dl_list() -> Value { json!(DLS.lock().unwrap().clone()) }
/// The card's Stop button.
#[tauri::command]
pub(crate) fn dl_stop(id: String) { if let Some((_, f)) = STOP.lock().unwrap().iter().find(|(i, _)| *i == id) { f.store(true, SeqCst); } }

/// A sign-in key for the hosts that gate files, from wherever the user keeps it. Never shown to the AI.
fn token(host: &str, proj: &str) -> Option<String> {
    let names: &[&str] = if host.ends_with("huggingface.co") || host.ends_with("hf.co") { &["HF_TOKEN", "HUGGING_FACE_HUB_TOKEN", "HUGGINGFACE_TOKEN", "HUGGINGFACE_API_KEY"] }
        else if host.ends_with("civitai.com") { &["CIVITAI_API_KEY", "CIVITAI_TOKEN", "CIVITAI_API_TOKEN"] } else { return None };
    let env: Vec<(String, String)> = store::env_files(proj).iter().flat_map(|f| store::env_parse(&store::env_text(&Path::new(proj).join(f)).unwrap_or_default())).collect();
    for n in names {
        if let Some((_, v)) = env.iter().find(|(k, v)| k == n && !v.is_empty()) { return Some(v.clone()) }
        if let Ok(v) = std::env::var(n) { if !v.is_empty() { return Some(v) } }
    }
    if names[0] == "HF_TOKEN" { return std::fs::read_to_string(dirs::home_dir()?.join(".cache/huggingface/token")).ok().map(|t| t.trim().to_string()).filter(|t| !t.is_empty()) }
    None
}

/// The file name a URL points at (the last path part, without the query), or the server's Content-Disposition.
fn url_name(url: &str) -> String {
    let p = url.split(['?', '#']).next().unwrap_or("").trim_end_matches('/');
    let n = p.rsplit('/').next().unwrap_or("download");
    let n = n.replace("%20", " ");
    if n.is_empty() || n.contains(':') { "download".into() } else { n }
}
fn disp_name(h: Option<&str>) -> Option<String> {
    let h = h?; let i = h.find("filename=")?;
    Some(h[i + 9..].split(';').next()?.trim().trim_matches('"').to_string()).filter(|n| !n.is_empty() && !n.contains(['/', '\\']))
}

/// One download, start to end, with retries that resume where the file stopped.
fn fetch(app: &AppHandle, mut d: Dl, proj: String, to_dir: bool, stop: Arc<AtomicBool>) {
    while DLS.lock().unwrap().iter().filter(|x| x.state == "run").count() >= PARALLEL {
        if stop.load(SeqCst) { d.state = "stop".into(); put(app, &d); return }
        std::thread::sleep(Duration::from_millis(500));
    }
    d.state = "run".into(); put(app, &d);
    let host = d.url.split("://").nth(1).unwrap_or("").split(['/', ':']).next().unwrap_or("").to_lowercase();
    let key = token(&host, &proj);
    let agent = ureq::AgentBuilder::new().timeout_connect(Duration::from_secs(30)).timeout_read(Duration::from_secs(90)).redirects(10).build();
    let mut tries = 0;
    let r: Result<(), String> = loop {
        let path = PathBuf::from(&d.path); let part = PathBuf::from(format!("{}.part", d.path));
        let have = std::fs::metadata(&part).map(|m| m.len()).unwrap_or(0);
        let mut q = agent.get(&d.url).set("User-Agent", "pubbi");
        if let Some(k) = &key { q = q.set("Authorization", &format!("Bearer {k}")); }
        if have > 0 { q = q.set("Range", &format!("bytes={have}-")); }
        let res = match q.call() {
            Ok(r) => r,
            Err(ureq::Error::Status(416, _)) if have > 0 => { let _ = std::fs::rename(&part, &path); break Ok(()) } // the .part is already whole
            Err(ureq::Error::Status(c @ (401 | 403), _)) => break Err(if key.is_none() && !host.is_empty() && (host.contains("huggingface") || host.contains("civitai")) {
                format!("{host} wants a sign-in key for this file (code {c}). Ask for it with show part connect, service api-{}, then call download again.", if host.contains("civitai") { "civitai" } else { "huggingface" }) }
                else { format!("{host} refused the file (code {c}): the key may lack access (a gated model must be accepted on its page first).") }),
            Err(ureq::Error::Status(c, _)) => break Err(format!("the server answered {c}")),
            Err(e) => { tries += 1; if tries > 5 || stop.load(SeqCst) { break Err(e.to_string()) } std::thread::sleep(Duration::from_secs(3)); continue }
        };
        let partial = res.status() == 206;
        if to_dir && have == 0 { if let Some(n) = disp_name(res.header("Content-Disposition")) { // a folder was given: the server's name beats the URL's
            let np = path.with_file_name(&n); if np != path { d.name = n; d.path = np.to_string_lossy().into(); put(app, &d); continue } } }
        let len: u64 = res.header("Content-Length").and_then(|l| l.parse().ok()).unwrap_or(0);
        let start = if partial { have } else { 0 };
        d.total = if len > 0 { start + len } else { 0 }; d.got = start;
        let file = std::fs::OpenOptions::new().create(true).write(true).append(partial).truncate(!partial).open(&part);
        let mut out = match file { Ok(f) => std::io::BufWriter::with_capacity(1 << 20, f), Err(e) => break Err(format!("can't write {}: {e}", part.display())) };
        let (mut body, mut buf) = (res.into_reader(), vec![0u8; 1 << 20]);
        let (mut last, mut win, mut win_got) = (Instant::now(), Instant::now(), d.got);
        let broke = loop {
            if stop.load(SeqCst) { break Some("stop".to_string()) }
            match body.read(&mut buf) {
                Ok(0) => break None,
                Ok(n) => { if let Err(e) = out.write_all(&buf[..n]) { break Some(format!("disk: {e}")) } d.got += n as u64; }
                Err(e) => break Some(e.to_string()),
            }
            if last.elapsed() > Duration::from_millis(300) {
                let s = win.elapsed().as_secs_f64(); if s > 2.0 { d.bps = ((d.got - win_got) as f64 / s) as u64; win = Instant::now(); win_got = d.got; } else if d.bps == 0 && s > 0.3 { d.bps = ((d.got - win_got) as f64 / s) as u64; }
                put(app, &d); last = Instant::now();
            }
        };
        let _ = out.flush(); drop(out);
        match broke {
            Some(s) if s == "stop" => break Err("stop".into()),
            Some(s) if s.starts_with("disk") => break Err(s),
            Some(e) => { tries += 1; if tries > 8 { break Err(format!("broke off: {e}")) } d.bps = 0; put(app, &d); std::thread::sleep(Duration::from_secs(3)); continue }
            None if d.total > 0 && d.got < d.total => { tries += 1; if tries > 8 { break Err("the server ended the file early".into()) } continue }
            None => { let _ = std::fs::remove_file(&path); break std::fs::rename(&part, &path).map_err(|e| e.to_string()) }
        }
    };
    d.bps = 0;
    match r { Ok(()) => { d.state = "done".into(); d.got = std::fs::metadata(&d.path).map(|m| m.len()).unwrap_or(d.got); d.total = d.got; }
        Err(e) if e == "stop" => d.state = "stop".into(), Err(e) => { d.state = "err".into(); d.err = e; } }
    put(app, &d);
    STOP.lock().unwrap().retain(|(i, _)| *i != d.id);
    // the last of this project's downloads ended: tell the AI about the ones its call didn't report
    let (pid, open, news) = { let mut l = DLS.lock().unwrap();
        let open = l.iter().any(|x| x.pid == d.pid && (x.state == "run" || x.state == "wait"));
        let news: Vec<String> = if open { vec![] } else { l.iter_mut().filter(|x| x.pid == d.pid && !x.told).map(|x| { x.told = true; line(x) }).collect() };
        (d.pid.clone(), open, news) };
    if !open && !news.is_empty() {
        let st = app.state::<Arc<crate::State>>();
        crate::claude::session(app, &st, &pid).inbox.push(crate::claude::Input::Msg(format!("(Pubbi, not the user) Downloads ended:\n{}", news.join("\n"))));
    }
}

fn mb(b: u64) -> String { if b >= 1 << 30 { format!("{:.2} GB", b as f64 / (1u64 << 30) as f64) } else { format!("{:.1} MB", b as f64 / (1u64 << 20) as f64) } }
fn line(d: &Dl) -> String {
    match d.state.as_str() {
        "done" => format!("- {} done: {} ({})", d.name, d.path, mb(d.got)),
        "err" => format!("- {} failed: {}", d.name, d.err),
        "stop" => format!("- {} stopped ({} of it kept in {}.part; download it again to go on from there)", d.name, mb(d.got), d.path),
        _ => format!("- {} {}: {}{}", d.name, if d.state == "wait" { "waiting" } else { "downloading" }, mb(d.got), if d.total > 0 { format!(" of {} ({}%)", mb(d.total), d.got * 100 / d.total.max(1)) } else { String::new() }),
    }
}

/// The tool: `files` [{url, to}] (or one `url` + `to`); `to` = a file or a folder (ends with / or exists), relative = in the project.
/// No url = how the project's downloads stand.
pub(crate) async fn run(app: &AppHandle, st: &Arc<crate::State>, pid: &str, a: &Value) -> String {
    let proj = st.project(pid).map(|p| p.path).unwrap_or_default();
    let mut want: Vec<(String, String)> = a["files"].as_array().into_iter().flatten().filter_map(|f| Some((f["url"].as_str()?.trim().to_string(), f["to"].as_str().unwrap_or("").to_string()))).collect();
    if let Some(u) = a["url"].as_str() { want.push((u.trim().to_string(), a["to"].as_str().unwrap_or("").to_string())); }
    // stop: names, paths or addresses (a part of one is enough), or "all": this project's running and waiting downloads
    let stop: Vec<String> = match &a["stop"] { Value::String(s) => vec![s.clone()], Value::Array(v) => v.iter().filter_map(|x| x.as_str().map(String::from)).collect(), _ => vec![] };
    if !stop.is_empty() {
        let all = stop.iter().any(|s| s.eq_ignore_ascii_case("all"));
        let hit: Vec<String> = DLS.lock().unwrap().iter().filter(|x| x.pid == pid && (x.state == "run" || x.state == "wait")
            && (all || stop.iter().any(|s| { let s = s.to_lowercase(); [&x.name, &x.path, &x.url, &x.id].iter().any(|v| v.to_lowercase().contains(&s)) }))).map(|x| x.id.clone()).collect();
        if hit.is_empty() { return "None of this project's running or waiting downloads matches that.".into() }
        for (i, f) in STOP.lock().unwrap().iter() { if hit.contains(i) { f.store(true, SeqCst); } }
        let t = Instant::now();
        while t.elapsed() < Duration::from_secs(5) && DLS.lock().unwrap().iter().any(|x| hit.contains(&x.id) && (x.state == "run" || x.state == "wait")) { tokio::time::sleep(Duration::from_millis(200)).await; }
        let mut l = DLS.lock().unwrap();
        return format!("Stopped:\n{}", l.iter_mut().filter(|x| hit.contains(&x.id)).map(|x| { x.told = true; line(x) }).collect::<Vec<_>>().join("\n"));
    }
    if want.is_empty() {
        let l: Vec<String> = DLS.lock().unwrap().iter().filter(|x| x.pid == pid).map(line).collect();
        return if l.is_empty() { "No downloads in this project.".into() } else { l.join("\n") };
    }
    let batch = store::new_id();
    let mut ids = vec![];
    for (i, (url, to)) in want.into_iter().enumerate() {
        if !url.starts_with("https://") && !url.starts_with("http://") { return format!("Not a web address: {url}") }
        let base = if to.is_empty() { PathBuf::from(&proj).join("downloads") } else { let p = PathBuf::from(&to); if p.is_absolute() { p } else { PathBuf::from(&proj).join(p) } };
        let to_dir = to.is_empty() || to.ends_with('/') || to.ends_with('\\') || base.is_dir();
        let path = if to_dir { base.join(url_name(&url)) } else { base };
        if let Some(d) = path.parent() { if let Err(e) = std::fs::create_dir_all(d) { return format!("Can't make {}: {e}", d.display()) } }
        let path_s = path.to_string_lossy().to_string();
        if DLS.lock().unwrap().iter().any(|x| x.path == path_s && (x.state == "run" || x.state == "wait")) { continue } // already on its way
        let d = Dl { id: format!("{batch}{i}"), batch: batch.clone(), pid: pid.into(), name: path.file_name().map(|n| n.to_string_lossy().into()).unwrap_or_default(),
            url: url.clone(), path: path_s, state: "wait".into(), ..Default::default() };
        if path.is_file() && !a["again"].as_bool().unwrap_or(false) { // there already: done at once (again = fetch anew)
            let n = path.metadata().map(|m| m.len()).unwrap_or(0);
            put(app, &Dl { state: "done".into(), got: n, total: n, ..d.clone() }); ids.push(d.id); continue }
        let stop = Arc::new(AtomicBool::new(false));
        STOP.lock().unwrap().push((d.id.clone(), stop.clone()));
        put(app, &d); ids.push(d.id.clone());
        let (app2, proj2) = (app.clone(), proj.clone());
        std::thread::spawn(move || fetch(&app2, d, proj2, to_dir, stop));
    }
    // small files finish while the call waits; big ones keep going and Pubbi messages the AI when the last ends
    let t = Instant::now();
    while t.elapsed() < Duration::from_secs(20) && DLS.lock().unwrap().iter().any(|x| ids.contains(&x.id) && (x.state == "run" || x.state == "wait")) {
        tokio::time::sleep(Duration::from_millis(400)).await;
    }
    let mut l = DLS.lock().unwrap();
    let all_done = !l.iter().any(|x| ids.contains(&x.id) && (x.state == "run" || x.state == "wait"));
    let lines: Vec<String> = l.iter_mut().filter(|x| ids.contains(&x.id)).map(|x| { if all_done { x.told = true; } line(x) }).collect();
    format!("{}\n{}", if all_done { "Finished:" } else { "The chat shows each file with a progress bar. Pubbi messages you when the last one ends: carry on with what doesn't need them, or end the turn. Now:" }, lines.join("\n"))
}

#[cfg(test)]
mod t {
    use super::*;
    #[test] fn names() {
        assert_eq!(url_name("https://huggingface.co/a/b/resolve/main/model.safetensors?download=true"), "model.safetensors");
        assert_eq!(disp_name(Some("attachment; filename=\"x y.safetensors\"")), Some("x y.safetensors".into()));
        assert_eq!(disp_name(Some("attachment; filename=\"../x\"")), None);
    }
}
