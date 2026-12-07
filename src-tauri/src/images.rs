//! Local pictures: the AI's `image` tool drives SwarmUI or ComfyUI headless (whichever answers on this computer, SwarmUI first:
//! it picks the right workflow for each kind of model). Pubbi starts the engine it knows when nothing answers, sends the prompt
//! with any reference pictures, shows the progress (with the engine's live preview) and the results in the chat, and saves
//! them in the project. Talks to both over plain HTTP plus a minimal WebSocket client (no new crates).
use crate::store;
use serde_json::{json, Value};
use std::io::{Read, Write};
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Manager};

type R<T> = Result<T, String>;

/// The engine Pubbi knows (Settings-free: the AI registers it after installing): where it answers, how to start it, where it lives,
/// and the model last used (so later pictures keep the same look unless the AI picks another).
#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct Engine { pub url: String, pub kind: String, pub start: String, pub dir: String, pub model: String }

static STOP: Mutex<Vec<(String, Arc<AtomicBool>)>> = Mutex::new(vec![]);
static JOBS: Mutex<Vec<(String, String, bool)>> = Mutex::new(vec![]); // (id, pid, the call already reported it)

fn agent(secs: u64) -> ureq::Agent { ureq::AgentBuilder::new().timeout_connect(Duration::from_secs(3)).timeout(Duration::from_secs(secs)).build() }
fn jget(url: &str) -> R<Value> { agent(20).get(url).call().map_err(|e| e.to_string())?.into_string().map_err(|e| e.to_string()).and_then(|t| serde_json::from_str(&t).map_err(|e| e.to_string())) }
fn jpost(url: &str, body: &Value) -> R<Value> {
    match agent(60).post(url).set("Content-Type", "application/json").send_string(&body.to_string()) {
        Ok(r) => r.into_string().map_err(|e| e.to_string()).and_then(|t| serde_json::from_str(&t).map_err(|e| e.to_string())),
        Err(ureq::Error::Status(c, r)) => Err(format!("{c}: {}", r.into_string().unwrap_or_default().chars().take(300).collect::<String>())),
        Err(e) => Err(e.to_string()),
    }
}

/// SwarmUI answers a new session; ComfyUI its system stats.
fn swarm_session(url: &str) -> Option<String> { jpost(&format!("{url}/API/GetNewSession"), &json!({})).ok()?["session_id"].as_str().map(String::from) }
fn comfy_up(url: &str) -> bool { jget(&format!("{url}/system_stats")).map(|v| v.get("system").is_some()).unwrap_or(false) }

/// Which engine answers now: the known one first, then SwarmUI's and ComfyUI's usual ports.
fn find(known: &Engine) -> Option<(String, String)> {
    let mut c: Vec<(String, String)> = vec![];
    if !known.url.is_empty() { c.push((known.kind.clone(), known.url.trim_end_matches('/').to_string())); }
    c.extend([("swarmui", "http://127.0.0.1:7801"), ("comfyui", "http://127.0.0.1:8188"), ("comfyui", "http://127.0.0.1:8000")].map(|(k, u)| (k.to_string(), u.to_string())));
    for (k, u) in c {
        if k != "comfyui" && swarm_session(&u).is_some() { return Some(("swarmui".into(), u)) }
        if k != "swarmui" && comfy_up(&u) { return Some(("comfyui".into(), u)) }
    }
    None
}

/// Starts the known engine (its own window stays hidden; it keeps running after Pubbi closes, like the engine's own launcher)
/// and waits up to 4 minutes for it to answer.
fn start(e: &Engine, say: &dyn Fn(&str)) -> R<(String, String)> {
    if e.start.is_empty() { return Err("none".into()) }
    say(&format!("Starting {}…", if e.kind == "comfyui" { "ComfyUI" } else { "SwarmUI" }));
    let dir = if e.dir.is_empty() { None } else { Some(PathBuf::from(&e.dir)) };
    #[cfg(windows)] let mut c = { use std::os::windows::process::CommandExt; let mut c = std::process::Command::new("cmd"); c.raw_arg(format!("/c {}", e.start)); c.creation_flags(0x0800_0000); c };
    #[cfg(not(windows))] let mut c = { let mut c = std::process::Command::new("sh"); c.arg("-c").arg(&e.start); c };
    if let Some(d) = &dir { c.current_dir(d); }
    let log = store::home().join("image-engine.log");
    c.stdin(std::process::Stdio::null()).stdout(std::fs::File::create(&log).map(std::process::Stdio::from).unwrap_or(std::process::Stdio::null())).stderr(std::process::Stdio::null());
    c.spawn().map_err(|x| format!("couldn't start it with `{}`: {x}", e.start))?;
    let t = Instant::now();
    while t.elapsed() < Duration::from_secs(240) {
        std::thread::sleep(Duration::from_secs(2));
        if let Some(f) = find(e) { return Ok(f) }
    }
    let tail: String = std::fs::read_to_string(&log).unwrap_or_default().lines().rev().take(15).collect::<Vec<_>>().into_iter().rev().collect::<Vec<_>>().join("\n");
    Err(format!("it was started with `{}` but didn't answer within 4 minutes. Its output ({}):\n{tail}", e.start, log.display()))
}

/// SwarmUI found running but Pubbi has no start command for it: the listening process's exe tells where it lives
/// (<dir>/src/bin/…/SwarmUI.exe), and its launcher starts it headless next time. Windows only; elsewhere the AI registers it.
fn learn(url: &str) -> Option<(String, String)> {
    if !cfg!(windows) { return None }
    let port = url.rsplit(':').next()?.trim_end_matches('/').to_string();
    let ns = String::from_utf8_lossy(&store::command(Path::new("netstat")).args(["-ano", "-p", "TCP"]).output().ok()?.stdout).to_string();
    let pid = ns.lines().map(|l| l.split_whitespace().collect::<Vec<_>>()).find(|w| w.len() >= 5 && w[1].ends_with(&format!(":{port}")) && w[3] == "LISTENING")?[4].to_string();
    let exe = String::from_utf8_lossy(&store::command(Path::new("powershell")).args(["-NoProfile", "-Command", &format!("(Get-Process -Id {pid}).Path")]).output().ok()?.stdout).trim().to_string();
    let i = exe.to_lowercase().find(r"\src\bin\")?;
    let dir = exe[..i].to_string();
    Path::new(&dir).join("launch-windows.bat").is_file().then(|| (format!("launch-windows.bat --launch_mode none --port {port}"), dir))
}

// ---- a minimal WebSocket client: both engines report progress (and SwarmUI takes the job) over one --------------------------
pub(crate) struct Ws { s: TcpStream, buf: Vec<u8> }
impl Ws {
    pub(crate) fn timeout(&self, d: Duration) -> std::io::Result<()> { self.s.set_read_timeout(Some(d)) }
    pub(crate) fn open(http: &str, path: &str) -> R<Ws> {
        let hp = http.split("://").nth(1).unwrap_or(http).trim_end_matches('/').to_string();
        let mut s = TcpStream::connect(&hp).map_err(|e| e.to_string())?;
        s.set_read_timeout(Some(Duration::from_secs(900))).ok();
        let mut k = [0u8; 16]; let _ = getrandom::getrandom(&mut k);
        write!(s, "GET {path} HTTP/1.1\r\nHost: {hp}\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Key: {}\r\nSec-WebSocket-Version: 13\r\n\r\n", crate::claude::opencode::b64(k)).map_err(|e| e.to_string())?;
        let mut w = Ws { s, buf: vec![] };
        let end = loop { if let Some(i) = w.buf.windows(4).position(|x| x == b"\r\n\r\n") { break i + 4 } if !w.more()? { return Err("the engine closed the connection".into()) } };
        let head = String::from_utf8_lossy(&w.buf[..end]).to_string();
        if !head.starts_with("HTTP/1.1 101") { return Err(format!("no WebSocket: {}", head.lines().next().unwrap_or(""))) }
        w.buf.drain(..end);
        Ok(w)
    }
    fn more(&mut self) -> R<bool> { let mut b = [0u8; 65536]; let n = self.s.read(&mut b).map_err(|e| e.to_string())?; self.buf.extend_from_slice(&b[..n]); Ok(n > 0) }
    fn need(&mut self, n: usize) -> R<()> { while self.buf.len() < n { if !self.more()? { return Err("the engine closed the connection".into()) } } Ok(()) }
    fn frame(&mut self, op: u8, data: &[u8]) -> R<()> {
        let mut f = vec![0x80 | op];
        let n = data.len();
        if n < 126 { f.push(0x80 | n as u8) } else if n < 65536 { f.push(0x80 | 126); f.extend((n as u16).to_be_bytes()) } else { f.push(0x80 | 127); f.extend((n as u64).to_be_bytes()) }
        let mut m = [0u8; 4]; let _ = getrandom::getrandom(&mut m); f.extend(m);
        f.extend(data.iter().enumerate().map(|(i, b)| b ^ m[i % 4]));
        self.s.write_all(&f).map_err(|e| e.to_string())
    }
    /// The next whole message: (1 text | 2 binary, data); None = closed.
    pub(crate) fn recv(&mut self) -> R<Option<(u8, Vec<u8>)>> {
        let mut msg: Option<(u8, Vec<u8>)> = None;
        loop {
            self.need(2)?;
            let (fin, op, masked, l0) = (self.buf[0] & 0x80 != 0, self.buf[0] & 15, self.buf[1] & 0x80 != 0, (self.buf[1] & 127) as usize);
            let (len, mut at) = match l0 { 126 => { self.need(4)?; (u16::from_be_bytes([self.buf[2], self.buf[3]]) as usize, 4) }
                127 => { self.need(10)?; (u64::from_be_bytes(self.buf[2..10].try_into().unwrap()) as usize, 10) } n => (n, 2) };
            let mask = if masked { self.need(at + 4)?; let m = [self.buf[at], self.buf[at + 1], self.buf[at + 2], self.buf[at + 3]]; at += 4; Some(m) } else { None };
            self.need(at + len)?;
            let mut data: Vec<u8> = self.buf[at..at + len].to_vec(); self.buf.drain(..at + len);
            if let Some(m) = mask { data.iter_mut().enumerate().for_each(|(i, b)| *b ^= m[i % 4]); }
            match op {
                8 => return Ok(None),
                9 => { self.frame(10, &data)?; continue }
                10 => continue,
                0 => { if let Some((_, d)) = msg.as_mut() { d.extend(data); } }
                o => msg = Some((o, data)),
            }
            if fin { if let Some(m) = msg.take() { return Ok(Some(m)) } }
        }
    }
}

// ---- the job --------------------------------------------------------------------------------------------------------------
#[derive(Default, Clone)]
struct Ask { prompt: String, negative: String, refs: Vec<PathBuf>, init: Option<PathBuf>, strength: f64, width: u64, height: u64,
    steps: u64, cfg: f64, seed: i64, model: String, count: u64, params: Value, to: PathBuf }

fn data_url(p: &Path) -> R<String> {
    let b = std::fs::read(p).map_err(|e| format!("can't read {}: {e}", p.display()))?;
    let mt = match p.extension().map(|e| e.to_string_lossy().to_lowercase()).as_deref() { Some("jpg" | "jpeg") => "image/jpeg", Some("webp") => "image/webp", _ => "image/png" };
    Ok(format!("data:{mt};base64,{}", crate::claude::opencode::b64(b)))
}
fn slug(s: &str) -> String {
    let w: Vec<String> = s.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).take(6).map(|w| w.to_lowercase()).collect();
    let s = w.join("-"); if s.is_empty() { "image".into() } else { s.chars().take(48).collect() }
}
fn stamp() -> String { let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_millis(); format!("{t}") }

/// What the chat card shows: state = start | run | done | err | stop, pct 0..100, a live preview, the saved files.
pub(crate) fn ev(app: &AppHandle, pid: &str, id: &str, v: Value) {
    let mut d = json!({"pid": pid, "id": id}); if let (Some(o), Some(x)) = (d.as_object_mut(), v.as_object()) { o.extend(x.clone()); }
    crate::claude::emit(app, "img", d);
}

fn save(to: &Path, base: &str, n: usize, bytes: &[u8], ext: &str) -> R<String> {
    std::fs::create_dir_all(to).map_err(|e| e.to_string())?;
    let p = to.join(format!("{base}-{}.{ext}", n + 1));
    std::fs::write(&p, bytes).map_err(|e| e.to_string())?;
    Ok(p.to_string_lossy().into())
}

fn swarm(url: &str, a: &Ask, eng: &mut Engine, stop: &AtomicBool, say: &dyn Fn(Value)) -> R<Vec<String>> {
    let sid = swarm_session(url).ok_or("SwarmUI stopped answering")?;
    let model = if !a.model.is_empty() { a.model.clone() } else if !eng.model.is_empty() { eng.model.clone() } else {
        let l = jpost(&format!("{url}/API/ListModels"), &json!({"session_id": sid, "path": "", "depth": 8}))?;
        l["files"].as_array().into_iter().flatten().find(|f| f["is_supported_model_format"] != false).and_then(|f| f["name"].as_str()).map(String::from)
            .ok_or("SwarmUI has no models yet: download one with the download tool into SwarmUI's Models/Stable-Diffusion folder (or Models/diffusion_models for split models), then try again.")?
    };
    let mut req = json!({"session_id": sid, "images": a.count.max(1), "prompt": a.prompt, "negativeprompt": a.negative, "model": model, "seed": a.seed});
    let o = req.as_object_mut().unwrap();
    if a.width > 0 { o.insert("width".into(), json!(a.width)); o.insert("aspectratio".into(), json!("Custom")); }
    if a.height > 0 { o.insert("height".into(), json!(a.height)); o.insert("aspectratio".into(), json!("Custom")); }
    if a.steps > 0 { o.insert("steps".into(), json!(a.steps)); }
    if a.cfg > 0.0 { o.insert("cfgscale".into(), json!(a.cfg)); }
    if let Some(p) = &a.init { o.insert("initimage".into(), json!(data_url(p)?)); o.insert("initimagecreativity".into(), json!(if a.strength > 0.0 { a.strength } else { 0.6 })); }
    if !a.refs.is_empty() { o.insert("promptimages".into(), json!(a.refs.iter().map(|p| data_url(p)).collect::<R<Vec<_>>>()?.join("|"))); }
    if let Some(x) = a.params.as_object() { for (k, v) in x { o.insert(k.clone(), v.clone()); } }
    let mut ws = Ws::open(url, "/API/GenerateText2ImageWS")?;
    ws.frame(1, req.to_string().as_bytes())?;
    let (base, mut files, mut last) = (format!("{}-{}", stamp(), slug(&a.prompt)), vec![], Instant::now() - Duration::from_secs(5));
    while let Some((op, data)) = ws.recv()? {
        if stop.load(SeqCst) { let _ = jpost(&format!("{url}/API/InterruptAll"), &json!({"session_id": sid, "other_sessions": false})); return Err("stop".into()) }
        if op != 1 { continue }
        let m: Value = serde_json::from_slice(&data).unwrap_or_default();
        if let Some(e) = m["error"].as_str() { return Err(format!("SwarmUI: {e}")) }
        if let Some(g) = m.get("gen_progress") {
            let pct = (g["overall_percent"].as_f64().unwrap_or(0.0) * 100.0).round();
            if last.elapsed() > Duration::from_millis(400) { last = Instant::now();
                say(json!({"state": "run", "pct": pct, "preview": g["preview"].as_str().filter(|p| p.starts_with("data:")).unwrap_or("")})); }
        }
        if let Some(i) = m.get("image") {
            let s = i["image"].as_str().or(i.as_str()).unwrap_or("");
            let bytes = if let Some(b) = s.strip_prefix("data:").and_then(|x| x.split_once(",")) { store::b64(b.1).ok_or("a bad picture from SwarmUI")? }
                else { let mut v = vec![]; agent(120).get(&format!("{url}/{}", s.trim_start_matches('/'))).call().map_err(|e| e.to_string())?.into_reader().read_to_end(&mut v).map_err(|e| e.to_string())?; v };
            let ext = s.rsplit('.').next().filter(|e| ["png", "jpg", "jpeg", "webp", "gif"].contains(e)).unwrap_or("png");
            files.push(save(&a.to, &base, files.len(), &bytes, ext)?);
            say(json!({"state": "run", "files": files}));
        }
    }
    eng.model = model;
    if files.is_empty() { return Err("SwarmUI made no picture (the model may not fit this kind of request: try another model)".into()) }
    Ok(files)
}

/// Uploads a picture into ComfyUI's input folder; its name there.
fn comfy_upload(url: &str, p: &Path) -> R<String> {
    let b = std::fs::read(p).map_err(|e| e.to_string())?;
    let name = format!("pubbi-{}-{}", stamp(), p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or("ref.png".into()));
    let bd = format!("----pubbi{}", stamp());
    let mut body = format!("--{bd}\r\nContent-Disposition: form-data; name=\"image\"; filename=\"{name}\"\r\nContent-Type: application/octet-stream\r\n\r\n").into_bytes();
    body.extend(b); body.extend(format!("\r\n--{bd}\r\nContent-Disposition: form-data; name=\"overwrite\"\r\n\r\ntrue\r\n--{bd}--\r\n").into_bytes());
    let v: Value = agent(60).post(&format!("{url}/upload/image")).set("Content-Type", &format!("multipart/form-data; boundary={bd}")).send_bytes(&body)
        .map_err(|e| e.to_string())?.into_string().ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
    v["name"].as_str().map(String::from).ok_or("ComfyUI didn't take the picture".into())
}

fn comfy(url: &str, a: &Ask, eng: &mut Engine, stop: &AtomicBool, say: &dyn Fn(Value)) -> R<Vec<String>> {
    let refs: Vec<String> = a.refs.iter().map(|p| comfy_upload(url, p)).collect::<R<_>>()?;
    let init = a.init.as_ref().map(|p| comfy_upload(url, p)).transpose()?;
    let seed = if a.seed < 0 { let mut b = [0u8; 6]; let _ = getrandom::getrandom(&mut b); b.iter().fold(0i64, |s, x| s * 256 + *x as i64) } else { a.seed };
    let wf = if let Some(w) = a.params.get("workflow") {
        // the AI's own graph (API format): {prompt} {negative} {seed} {ref1}… {init} are filled in
        let mut s = w.to_string().replace("{prompt}", &json!(a.prompt).to_string().trim_matches('"').to_string()).replace("{negative}", json!(a.negative).to_string().trim_matches('"')).replace("\"{seed}\"", &seed.to_string());
        for (i, r) in refs.iter().enumerate() { s = s.replace(&format!("{{ref{}}}", i + 1), r); }
        if let Some(i) = &init { s = s.replace("{init}", i); }
        serde_json::from_str(&s).map_err(|e| format!("the workflow isn't valid JSON after filling in: {e}"))?
    } else {
        if !refs.is_empty() { return Err("Plain ComfyUI takes reference pictures only through a workflow: pass params.workflow (API format) with {ref1}… where the LoadImage names go, or install SwarmUI, which handles them itself.".into()) }
        let ckpt = if !a.model.is_empty() { a.model.clone() } else if !eng.model.is_empty() { eng.model.clone() } else {
            jget(&format!("{url}/object_info/CheckpointLoaderSimple"))?["CheckpointLoaderSimple"]["input"]["required"]["ckpt_name"][0].as_array().and_then(|l| l.first()).and_then(|m| m.as_str()).map(String::from)
                .ok_or("ComfyUI has no checkpoints yet: download one with the download tool into ComfyUI's models/checkpoints folder.")?
        };
        eng.model = ckpt.clone();
        let (w, h) = (if a.width > 0 { a.width } else { 1024 }, if a.height > 0 { a.height } else { 1024 });
        let mut g = json!({
            "4": {"class_type": "CheckpointLoaderSimple", "inputs": {"ckpt_name": ckpt}},
            "5": {"class_type": "EmptyLatentImage", "inputs": {"width": w, "height": h, "batch_size": a.count.max(1)}},
            "6": {"class_type": "CLIPTextEncode", "inputs": {"text": a.prompt, "clip": ["4", 1]}},
            "7": {"class_type": "CLIPTextEncode", "inputs": {"text": a.negative, "clip": ["4", 1]}},
            "3": {"class_type": "KSampler", "inputs": {"seed": seed, "steps": if a.steps > 0 { a.steps } else { 25 }, "cfg": if a.cfg > 0.0 { a.cfg } else { 6.0 },
                "sampler_name": "euler", "scheduler": "normal", "denoise": 1.0, "model": ["4", 0], "positive": ["6", 0], "negative": ["7", 0], "latent_image": ["5", 0]}},
            "8": {"class_type": "VAEDecode", "inputs": {"samples": ["3", 0], "vae": ["4", 2]}},
            "9": {"class_type": "SaveImage", "inputs": {"filename_prefix": "pubbi", "images": ["8", 0]}}});
        if let Some(i) = &init {
            g["10"] = json!({"class_type": "LoadImage", "inputs": {"image": i}});
            g["11"] = json!({"class_type": "VAEEncode", "inputs": {"pixels": ["10", 0], "vae": ["4", 2]}});
            g["3"]["inputs"]["latent_image"] = json!(["11", 0]); g["3"]["inputs"]["denoise"] = json!(if a.strength > 0.0 { a.strength } else { 0.6 });
        }
        g
    };
    let cid = format!("pubbi{}", stamp());
    let mut ws = Ws::open(url, &format!("/ws?clientId={cid}"))?;
    let r = jpost(&format!("{url}/prompt"), &json!({"prompt": wf, "client_id": cid}))?;
    if let Some(p) = r["prompt_id"].as_str() { crate::images_watch::OWN.lock().unwrap().push(p.to_string()); } // the watcher leaves it to this card
    let Some(pr) = r["prompt_id"].as_str().map(String::from) else { return Err(format!("ComfyUI refused the job: {}", r["node_errors"].to_string().chars().take(400).collect::<String>())) };
    let mut last = Instant::now() - Duration::from_secs(5);
    loop {
        if stop.load(SeqCst) { let _ = jpost(&format!("{url}/interrupt"), &json!({})); return Err("stop".into()) }
        let Some((op, data)) = ws.recv()? else { return Err("ComfyUI closed the connection".into()) };
        if op == 2 && data.len() > 8 && last.elapsed() > Duration::from_millis(400) { // a live preview: 4 bytes type, 4 bytes format (1 jpeg, 2 png), the picture
            last = Instant::now();
            let mt = if data[7] == 2 { "image/png" } else { "image/jpeg" };
            say(json!({"state": "run", "preview": format!("data:{mt};base64,{}", crate::claude::opencode::b64(&data[8..]))}));
            continue;
        }
        if op != 1 { continue }
        let m: Value = serde_json::from_slice(&data).unwrap_or_default();
        if m["data"]["prompt_id"].as_str().is_some_and(|p| p != pr) { continue }
        match m["type"].as_str() {
            Some("progress") => { let (v, mx) = (m["data"]["value"].as_f64().unwrap_or(0.0), m["data"]["max"].as_f64().unwrap_or(1.0)); say(json!({"state": "run", "pct": (v / mx.max(1.0) * 100.0).round()})); }
            Some("execution_error") => return Err(format!("ComfyUI: {}", m["data"]["exception_message"].as_str().unwrap_or("the job failed").trim())),
            Some("executing") if m["data"]["node"].is_null() => break,
            Some("execution_success") => break,
            _ => {}
        }
    }
    let h = jget(&format!("{url}/history/{pr}"))?;
    let (base, mut files) = (format!("{}-{}", stamp(), slug(&a.prompt)), vec![]);
    for out in h[&pr]["outputs"].as_object().into_iter().flat_map(|o| o.values()) {
        for i in out["images"].as_array().into_iter().flatten().filter(|i| i["type"] == "output") {
            let q = format!("{url}/view?filename={}&subfolder={}&type=output", enc(i["filename"].as_str().unwrap_or("")), enc(i["subfolder"].as_str().unwrap_or("")));
            let mut v = vec![]; agent(120).get(&q).call().map_err(|e| e.to_string())?.into_reader().read_to_end(&mut v).map_err(|e| e.to_string())?;
            let ext = i["filename"].as_str().unwrap_or("").rsplit('.').next().unwrap_or("png").to_string();
            files.push(save(&a.to, &base, files.len(), &v, &ext)?);
        }
    }
    if files.is_empty() { return Err("ComfyUI finished without a saved picture (the workflow needs a SaveImage node)".into()) }
    Ok(files)
}
pub(crate) fn enc(s: &str) -> String { s.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect() }

/// The engine's models (and LoRAs), for `status`.
fn models(kind: &str, url: &str) -> String {
    if kind == "swarmui" {
        let Some(sid) = swarm_session(url) else { return String::new() };
        let l = |sub: &str| jpost(&format!("{url}/API/ListModels"), &json!({"session_id": sid, "path": "", "depth": 8, "subtype": sub})).ok()
            .map(|v| v["files"].as_array().into_iter().flatten().map(|f| format!("{}{}", f["name"].as_str().unwrap_or(""), f["architecture"].as_str().map(|a| format!(" ({a})")).unwrap_or_default())).collect::<Vec<_>>().join(", ")).unwrap_or_default();
        let b = jpost(&format!("{url}/API/ListBackends"), &json!({"session_id": sid})).ok().map(|v| v.as_object().into_iter().flat_map(|o| o.values()).map(|b| format!("{} {}", b["title"].as_str().unwrap_or("backend"), b["status"].as_str().unwrap_or(""))).collect::<Vec<_>>().join(", ")).unwrap_or_default();
        format!("Models: {}\nLoRAs: {}\nBackends: {b}", l("Stable-Diffusion"), l("LoRA"))
    } else {
        let l = |node: &str, k: &str| jget(&format!("{url}/object_info/{node}")).ok().and_then(|v| v[node]["input"]["required"][k][0].as_array().map(|a| a.iter().filter_map(|m| m.as_str()).collect::<Vec<_>>().join(", "))).unwrap_or_default();
        format!("Checkpoints: {}\nDiffusion models: {}\nLoRAs: {}", l("CheckpointLoaderSimple", "ckpt_name"), l("UNETLoader", "unet_name"), l("LoraLoader", "lora_name"))
    }
}

#[tauri::command]
pub(crate) fn img_stop(id: String) { if let Some((_, f)) = STOP.lock().unwrap().iter().find(|(i, _)| *i == id) { f.store(true, SeqCst); } }

const NONE_YET: &str = "No local image engine answers on this computer (SwarmUI on 7801, ComfyUI on 8188 or 8000) and Pubbi knows none to start. \
Set one up yourself, then register it with action engine (url, start = the command that runs it headless, dir = its folder) so Pubbi starts it from now on: \
SwarmUI is preferred (it runs ComfyUI inside and picks the right workflow per model): clone https://github.com/mcmonkeyprojects/SwarmUI, run its installer \
(launch-windows.bat --launch_mode none on Windows, launch-linux.sh / launch-macos.sh elsewhere), then models with the download tool. If one is installed but \
stopped, start it and register it. Then call image again.";

/// The tool. action: generate (default) | status | engine | stop.
pub(crate) async fn run(app: &AppHandle, st: &Arc<crate::State>, pid: &str, a: &Value) -> String {
    crate::images_watch::watch(app, pid); // anything else made on the engine meanwhile shows too
    let act = a["action"].as_str().unwrap_or("generate");
    let known = st.cfg.lock().unwrap().img.clone();
    let proj = st.project(pid).map(|p| p.path).unwrap_or_default();
    let s = |k: &str| a[k].as_str().unwrap_or("").trim().to_string();
    match act {
        "engine" => {
            let mut e = Engine { url: s("url").trim_end_matches('/').to_string(), kind: s("kind"), start: s("start"), dir: s("dir"), model: known.model.clone() };
            if e.url.is_empty() { e.url = if e.kind == "comfyui" { "http://127.0.0.1:8188".into() } else { "http://127.0.0.1:7801".into() } }
            if e.kind.is_empty() { e.kind = if e.url.ends_with(":8188") || e.url.ends_with(":8000") { "comfyui".into() } else { "swarmui".into() } }
            if !e.dir.is_empty() && !Path::new(&e.dir).is_dir() { return format!("{} isn't a folder.", e.dir) }
            st.cfg.lock().unwrap().img = e.clone(); store::save(&st.cfg.lock().unwrap());
            let up = tokio::task::spawn_blocking(move || find(&e)).await.ok().flatten();
            format!("Saved: Pubbi uses this engine for every project{}. {}", if s("start").is_empty() { " (no start command: Pubbi can't start it when it's off)" } else { " and starts it when it's off" },
                up.map(|(k, u)| format!("{k} answers at {u}.")).unwrap_or("It doesn't answer right now.".into()))
        }
        "stop" => { for (_, f) in STOP.lock().unwrap().iter() { f.store(true, SeqCst); } "Stopped what was being made.".into() }
        "status" => {
            let k2 = known.clone();
            let r = tokio::task::spawn_blocking(move || find(&k2).map(|(k, u)| { let m = models(&k, &u); let how = if k2.start.is_empty() && k == "swarmui" { learn(&u) } else { None }; (k, u, m, how) })).await.ok().flatten();
            if let Some((k, u, _, how)) = &r { let mut c = st.cfg.lock().unwrap(); if c.img.url.is_empty() { c.img.url = u.clone(); c.img.kind = k.clone(); }
                if let Some((s, d)) = how { if c.img.url == *u && c.img.start.is_empty() { c.img.start = s.clone(); c.img.dir = d.clone(); } } store::save(&c); }
            let has_start = !st.cfg.lock().unwrap().img.start.is_empty();
            match r { Some((k, u, m, _)) => format!("{k} answers at {u}.{}\n{m}", if has_start { "" } else { " Pubbi has no start command for it yet: register it with action engine." }),
                None if !known.start.is_empty() => format!("{} is off; Pubbi starts it with the next picture (`{}`).", known.kind, known.start),
                None => NONE_YET.into() }
        }
        _ => {
            let prompt = s("prompt"); if prompt.is_empty() { return "prompt: what to make.".into() }
            let path = |p: &str| { if let Some(r) = p.strip_prefix("~/").or(p.strip_prefix("~\\")) { return if r.starts_with(".clauracle") { store::home().join(r.trim_start_matches(".clauracle").trim_start_matches(['/', '\\'])) } else { dirs::home_dir().unwrap_or_default().join(r) } }
                let b = PathBuf::from(p); if b.is_absolute() { b } else { Path::new(&proj).join(b) } };
            let refs: Vec<PathBuf> = a["refs"].as_array().into_iter().flatten().filter_map(|r| r.as_str()).map(path).collect();
            if let Some(m) = refs.iter().find(|p| !p.is_file()) { return format!("No picture at {}", m.display()) }
            let init = a["init"].as_str().filter(|x| !x.is_empty()).map(path);
            if let Some(m) = init.as_ref().filter(|p| !p.is_file()) { return format!("No picture at {}", m.display()) }
            let ask = Ask { prompt: prompt.clone(), negative: s("negative"), refs: refs.clone(), init: init.clone(), strength: a["strength"].as_f64().unwrap_or(0.0).clamp(0.0, 1.0),
                width: a["width"].as_u64().unwrap_or(0), height: a["height"].as_u64().unwrap_or(0), steps: a["steps"].as_u64().unwrap_or(0), cfg: a["cfg"].as_f64().unwrap_or(0.0),
                seed: a["seed"].as_i64().unwrap_or(-1), model: s("model"), count: a["count"].as_u64().unwrap_or(1).clamp(1, 16), params: a["params"].clone(),
                to: if s("to").is_empty() { Path::new(&proj).join("generated") } else { path(&s("to")) } };
            let id = format!("img{}", stamp());
            let stop = Arc::new(AtomicBool::new(false));
            STOP.lock().unwrap().push((id.clone(), stop.clone()));
            JOBS.lock().unwrap().push((id.clone(), pid.to_string(), false));
            let names: Vec<String> = refs.iter().chain(init.iter()).map(|p| p.to_string_lossy().to_string()).collect();
            ev(app, pid, &id, json!({"state": "start", "prompt": prompt, "refs": names, "count": ask.count}));
            let (tx, rx) = tokio::sync::oneshot::channel::<R<Vec<String>>>();
            let (app2, pid2, id2, st2) = (app.clone(), pid.to_string(), id.clone(), st.clone());
            std::thread::spawn(move || {
                let say = |v: Value| ev(&app2, &pid2, &id2, v);
                let r = (|| {
                    let (kind, url) = match find(&known) { Some(f) => f, None => start(&known, &|t| say(json!({"state": "run", "note": t}))).map_err(|e| if e == "none" { NONE_YET.to_string() } else { format!("The image engine didn't come up: {e}") })? };
                    say(json!({"state": "run", "note": "", "engine": if kind == "swarmui" { "SwarmUI" } else { "ComfyUI" }}));
                    // the first engine found is the one Pubbi keeps (and SwarmUI's launcher, so it can start it later)
                    if known.url.is_empty() || known.start.is_empty() && kind == "swarmui" {
                        let how = if kind == "swarmui" { learn(&url) } else { None };
                        let mut c = st2.cfg.lock().unwrap(); if c.img.url.is_empty() { c.img.url = url.clone(); c.img.kind = kind.clone(); }
                        if let Some((s, d)) = how { if c.img.url == url && c.img.start.is_empty() { c.img.start = s; c.img.dir = d; } }
                        store::save(&c);
                    }
                    let mut eng = known.clone();
                    let r = if kind == "swarmui" && ask.params.get("workflow").is_some() { comfy(&format!("{url}/ComfyBackendDirect"), &ask, &mut eng, &stop, &say) } else if kind == "swarmui" { swarm(&url, &ask, &mut eng, &stop, &say) } else { comfy(&url, &ask, &mut eng, &stop, &say) };
                    if r.is_ok() { let mut c = st2.cfg.lock().unwrap(); c.img.model = eng.model.clone(); store::save(&c); }
                    r
                })();
                match &r { Ok(f) => say(json!({"state": "done", "files": f, "preview": ""})), Err(e) if e == "stop" => say(json!({"state": "stop", "preview": ""})), Err(e) => say(json!({"state": "err", "err": e, "preview": ""})) }
                STOP.lock().unwrap().retain(|(i, _)| *i != id2);
                let told = { let mut j = JOBS.lock().unwrap(); let t = j.iter().find(|x| x.0 == id2).map(|x| x.2).unwrap_or(false); j.retain(|x| x.0 != id2); t };
                if told { // the call had returned already: Pubbi tells the AI
                    let m = match &r { Ok(f) => format!("(Pubbi, not the user) The picture for \"{}\" is done, shown in the chat: {}", ask.prompt.chars().take(80).collect::<String>(), f.join(", ")),
                        Err(e) if e == "stop" => "(Pubbi, not the user) The user stopped the picture.".to_string(), Err(e) => format!("(Pubbi, not the user) The picture failed: {e}") };
                    let s = app2.state::<Arc<crate::State>>(); crate::claude::session(&app2, &s, &pid2).inbox.push(crate::claude::Input::Msg(m));
                } else { let _ = tx.send(r); }
            });
            match tokio::time::timeout(Duration::from_secs(50), rx).await {
                Ok(Ok(Ok(f))) => format!("Done and shown in the chat (no need to describe it again): {}", f.join(", ")),
                Ok(Ok(Err(e))) if e == "stop" => "The user stopped it.".into(),
                Ok(Ok(Err(e))) => e,
                _ => { if let Some(j) = JOBS.lock().unwrap().iter_mut().find(|x| x.0 == id) { j.2 = true; }
                    "Still being made: the chat shows its progress. Pubbi messages you with the files when it's done; queue more pictures meanwhile if the task has them, or end the turn.".into() }
            }
        }
    }
}

#[cfg(test)]
mod t {
    use super::*;
    #[test] fn slugs() { assert_eq!(slug("A red fox, in the snow!"), "a-red-fox-in-the-snow"); assert_eq!(slug("!!"), "image"); assert_eq!(enc("a b/c"), "a%20b%2Fc"); }
    #[test] #[ignore] fn learn_live() { println!("{:?}", learn("http://127.0.0.1:7801")); }
    /// Real SwarmUI on this computer (run by hand: `cargo test swarm_live -- --ignored --nocapture`).
    #[test] #[ignore] fn swarm_live() {
        let (k, u) = find(&Engine::default()).expect("no engine");
        println!("{k} {u}\n{}", models(&k, &u));
        let a = Ask { prompt: "a small red apple on a white table".into(), count: 1, width: 512, height: 512, steps: 8, seed: -1, to: std::env::temp_dir().join("pubbi-img"), ..Default::default() };
        let r = if k == "swarmui" { swarm(&u, &a, &mut Engine::default(), &AtomicBool::new(false), &|v| println!("{}", v.to_string().chars().take(120).collect::<String>())) }
            else { comfy(&u, &a, &mut Engine::default(), &AtomicBool::new(false), &|v| println!("{}", v.to_string().chars().take(120).collect::<String>())) };
        println!("{r:?}"); assert!(r.is_ok());
    }
}
