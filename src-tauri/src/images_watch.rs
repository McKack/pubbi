//! Pubbi watches the image engine while an AI works with it, so anything made there shows in the chat with a bar and the live
//! preview, also jobs the AI sends itself (a script, a curl). ComfyUI sends progress and previews of a job sent without a
//! client id to every listener, so one WebSocket on the ComfyUI that does the work (SwarmUI's own backend, or plain ComfyUI) is
//! enough. Jobs from Pubbi's image tool are skipped (they have their own card). The results come from /history when the job
//! is gone from the queue, saved under ~/.clauracle/engine-shots and shown in the card.
use crate::store;
use serde_json::{json, Value};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tauri::AppHandle;

/// The project the engine work is for (the last one whose AI touched the engine) and since when.
static FOR: Mutex<Option<(String, Instant)>> = Mutex::new(None);
static RUNNING: Mutex<bool> = Mutex::new(false);
/// prompt ids sent by the image tool itself
pub(crate) static OWN: Mutex<Vec<String>> = Mutex::new(vec![]);

/// The AI of `pid` works with the engine: watch it (for 30 minutes after the last touch).
pub(crate) fn watch(app: &AppHandle, pid: &str) {
    *FOR.lock().unwrap() = Some((pid.to_string(), Instant::now()));
    let mut r = RUNNING.lock().unwrap();
    if *r { return }
    *r = true;
    let app = app.clone();
    std::thread::spawn(move || { run(&app); *RUNNING.lock().unwrap() = false; });
}

/// A shell command that talks to an image engine (its ports, folders or names).
pub(crate) fn touches_engine(cmd: &str) -> bool {
    let c = cmd.to_lowercase();
    [":7801", ":7821", ":7822", ":8188", "swarmui", "comfyui", "comfy_", "studio.mjs"].iter().any(|k| c.contains(k))
}

/// The ComfyUI that runs the jobs: plain ComfyUI's own address, or the backend SwarmUI starts (7821 and up).
fn comfy_url() -> Option<String> {
    let ok = |u: &str| ureq::AgentBuilder::new().timeout(Duration::from_secs(2)).build().get(&format!("{u}/system_stats")).call().is_ok();
    (7821..=7826).map(|p| format!("http://127.0.0.1:{p}")).chain(["http://127.0.0.1:8188".to_string(), "http://127.0.0.1:8000".to_string()]).find(|u| ok(u))
}

fn get(url: &str) -> Option<Value> { ureq::AgentBuilder::new().timeout(Duration::from_secs(20)).build().get(url).call().ok()?.into_string().ok().and_then(|t| serde_json::from_str(&t).ok()) }

/// The longest text going into the job (its prompt), from the queue while it runs.
fn job_text(url: &str, prompt_id: &str) -> String {
    let q = get(&format!("{url}/queue")).unwrap_or_default();
    let job = q["queue_running"].as_array().into_iter().chain(q["queue_pending"].as_array()).flatten().find(|j| j[1] == prompt_id).cloned().unwrap_or_default();
    let mut best = String::new();
    for n in job[2].as_object().into_iter().flat_map(|o| o.values()) {
        if !n["class_type"].as_str().unwrap_or("").to_lowercase().contains("text") { continue }
        for v in n["inputs"].as_object().into_iter().flat_map(|o| o.values()) { if let Some(s) = v.as_str() { if s.len() > best.len() { best = s.to_string(); } } }
    }
    best.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(240).collect()
}

/// The pictures a finished job saved, fetched into ~/.clauracle/engine-shots.
fn job_files(url: &str, prompt_id: &str) -> Option<(bool, Vec<String>, String)> {
    let h = get(&format!("{url}/history/{prompt_id}"))?;
    let j = h.get(prompt_id)?;
    let ok = j["status"]["status_str"] == "success";
    let err = j["status"]["messages"].as_array().into_iter().flatten().find(|m| m[0] == "execution_error").map(|m| m[1]["exception_message"].as_str().unwrap_or("the job failed").trim().to_string()).unwrap_or_default();
    let dir = store::home().join("engine-shots"); let _ = std::fs::create_dir_all(&dir);
    let mut files = vec![];
    for out in j["outputs"].as_object().into_iter().flat_map(|o| o.values()) {
        for i in out["images"].as_array().into_iter().flatten().filter(|i| i["type"] == "output") {
            let name = i["filename"].as_str().unwrap_or("");
            let q = format!("{url}/view?filename={}&subfolder={}&type=output", crate::images::enc(name), crate::images::enc(i["subfolder"].as_str().unwrap_or("")));
            let mut v = vec![];
            if let Ok(r) = ureq::get(&q).call() { use std::io::Read; let _ = r.into_reader().read_to_end(&mut v); }
            if v.is_empty() { continue }
            let p = dir.join(format!("{}-{name}", &prompt_id[..8.min(prompt_id.len())]));
            if std::fs::write(&p, v).is_ok() { files.push(p.to_string_lossy().to_string()); }
        }
    }
    Some((ok, files, err))
}

fn run(app: &AppHandle) {
    let mut cur: Option<(String, String, String, Instant)> = None; // (prompt id, card id, pid, last news)
    let mut last_pv = Instant::now() - Duration::from_secs(5);
    loop {
        let pid = match FOR.lock().unwrap().clone() { Some((p, t)) if t.elapsed() < Duration::from_secs(1800) || cur.is_some() => p, _ => return };
        let Some(url) = comfy_url() else { std::thread::sleep(Duration::from_secs(10)); continue };
        let Ok(mut ws) = crate::images::Ws::open(&url, &format!("/ws?clientId=pubbiwatch{}", std::process::id())) else { std::thread::sleep(Duration::from_secs(10)); continue };
        let _ = ws.timeout(Duration::from_secs(2));
        loop {
            let pid_now = FOR.lock().unwrap().clone().map(|x| x.0).unwrap_or(pid.clone());
            let msg = match ws.recv() { Ok(Some(m)) => Some(m), Ok(None) => break, Err(e) if e.contains("timed out") || e.contains("os error 10060") || e.contains("WouldBlock") || e.contains("os error 11") => None, Err(_) => break };
            // a job that went quiet: done when /history has it
            if let Some((pr, id, p, t)) = cur.clone() {
                if t.elapsed() > Duration::from_secs(3) {
                    if let Some((ok, files, err)) = job_files(&url, &pr) {
                        crate::images::ev(app, &p, &id, if ok { json!({"state": "done", "files": files, "preview": ""}) } else { json!({"state": "err", "err": if err.is_empty() { "The job stopped.".into() } else { err }, "preview": ""}) });
                        cur = None;
                    } else if t.elapsed() > Duration::from_secs(600) { crate::images::ev(app, &p, &id, json!({"state": "stop", "preview": ""})); cur = None; }
                }
            }
            if FOR.lock().unwrap().as_ref().map_or(true, |x| x.1.elapsed() > Duration::from_secs(1800)) && cur.is_none() { return }
            let Some((op, data)) = msg else { continue };
            if op == 2 && data.len() > 8 {
                if let Some((_, id, p, t)) = cur.as_mut() { *t = Instant::now();
                    if last_pv.elapsed() > Duration::from_millis(500) { last_pv = Instant::now();
                        let mt = if data[7] == 2 { "image/png" } else { "image/jpeg" };
                        crate::images::ev(app, p, id, json!({"state": "run", "preview": format!("data:{mt};base64,{}", crate::claude::opencode::b64(&data[8..]))})); } }
                continue;
            }
            if op != 1 { continue }
            let m: Value = serde_json::from_slice(&data).unwrap_or_default();
            if m["type"] != "progress" { continue }
            let Some(pr) = m["data"]["prompt_id"].as_str().map(String::from) else { continue };
            if OWN.lock().unwrap().contains(&pr) { continue }
            let pct = (m["data"]["value"].as_f64().unwrap_or(0.0) / m["data"]["max"].as_f64().unwrap_or(1.0).max(1.0) * 100.0).round();
            if cur.as_ref().map(|c| c.0 != pr).unwrap_or(true) {
                if let Some((opr, oid, op_, _)) = cur.take() { // the one before ended when this one began
                    let r = job_files(&url, &opr);
                    crate::images::ev(app, &op_, &oid, match r { Some((true, f, _)) => json!({"state": "done", "files": f, "preview": ""}), Some((false, _, e)) => json!({"state": "err", "err": e, "preview": ""}), None => json!({"state": "stop", "preview": ""}) });
                }
                let id = format!("w{}", &pr[..12.min(pr.len())]);
                let text = job_text(&url, &pr);
                crate::images::ev(app, &pid_now, &id, json!({"state": "start", "prompt": if text.is_empty() { "A picture the AI is making on the engine".to_string() } else { text }, "refs": [], "count": 1, "watch": true}));
                crate::images::ev(app, &pid_now, &id, json!({"state": "run", "engine": "ComfyUI", "pct": pct}));
                cur = Some((pr, id, pid_now.clone(), Instant::now()));
            } else if let Some((_, id, p, t)) = cur.as_mut() { *t = Instant::now(); crate::images::ev(app, p, id, json!({"state": "run", "pct": pct})); }
        }
        std::thread::sleep(Duration::from_secs(2));
    }
}

#[cfg(test)]
mod t {
    #[test] fn engine_words() {
        assert!(super::touches_engine("cd /e/TOOLS/SwarmUI/pubbi-studio && node qwen-studio.mjs"));
        assert!(super::touches_engine("curl -s http://127.0.0.1:7821/queue"));
        assert!(!super::touches_engine("npm run build"));
    }
}
#[cfg(test)]
mod live {
    /// The watcher's 2 s wait on a quiet engine must read as a timeout, not a closed socket (`cargo test ws_quiet -- --ignored --nocapture`).
    #[test] #[ignore] fn ws_quiet() {
        let u = super::comfy_url().expect("no ComfyUI");
        let mut ws = crate::images::Ws::open(&u, "/ws?clientId=pubbitest").unwrap();
        ws.timeout(std::time::Duration::from_secs(2)).unwrap();
        for _ in 0..3 { match ws.recv() { Ok(Some((op, d))) => println!("msg {op} {}", String::from_utf8_lossy(&d).chars().take(120).collect::<String>()), Ok(None) => println!("closed"), Err(e) => println!("err {e}") } }
    }
}
