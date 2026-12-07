//! Android phones for every project: paired once over Wi-Fi (Pubbi shows a QR code the phone scans, or the phone's
//! six-digit code), remembered in the config and reconnected by Pubbi when they are in reach. The AI uses them through
//! `adb` and never asks the user for codes or addresses: it shows the `phone` part in the chat instead.
//! Pairing as Android Studio does it: the QR holds `WIFI:T:ADB;S:<name>;P:<password>;;`, the phone then announces a
//! `_adb-tls-pairing._tcp` service under that name over mDNS, and `adb pair` with the password finishes it.
use crate::store;
use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::Mutex;
use tauri::{AppHandle, Manager};

type R<T> = Result<T, String>;
type St<'a> = tauri::State<'a, std::sync::Arc<crate::State>>;

/// A phone paired with this computer: its serial (from the pairing guid), what it is called, the guid itself.
#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct Phone { pub serial: String, pub name: String, pub guid: String }

/// adb: on PATH, in the Android SDK, or where winget put Google's platform tools.
pub(crate) fn adb() -> Option<PathBuf> {
    if let Some(p) = store::which("adb") { return Some(p) }
    let (h, la) = (dirs::home_dir().unwrap_or_default(), dirs::data_local_dir().unwrap_or_default());
    let exe = if cfg!(windows) { "adb.exe" } else { "adb" };
    let mut roots: Vec<PathBuf> = ["ANDROID_HOME", "ANDROID_SDK_ROOT"].iter().filter_map(std::env::var_os).map(PathBuf::from).collect();
    roots.extend([la.join("Android/Sdk"), h.join("Library/Android/sdk"), h.join("Android/Sdk"), "/opt/homebrew/bin".into()]);
    let mut c: Vec<PathBuf> = roots.iter().flat_map(|r| [r.join("platform-tools").join(exe), r.join(exe)]).collect();
    c.push(la.join("Microsoft/WinGet/Links").join(exe));
    if let Ok(rd) = std::fs::read_dir(la.join("Microsoft/WinGet/Packages")) {
        for e in rd.flatten() { if e.file_name().to_string_lossy().starts_with("Google.PlatformTools") { c.push(e.path().join("platform-tools").join(exe)); } }
    }
    c.into_iter().find(|p| p.is_file())
}
fn adbx(args: &[&str]) -> (bool, String) {
    let Some(p) = adb() else { return (false, "adb not found".into()) };
    match store::command(&p).args(args).output() {
        Ok(o) => (o.status.success(), format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr))),
        Err(e) => (false, e.to_string()),
    }
}
/// mDNS services adb sees now: (instance name, service type, ip:port).
fn mdns() -> Vec<(String, String, String)> {
    adbx(&["mdns", "services"]).1.lines().filter_map(|l| { let v: Vec<&str> = l.split('\t').map(str::trim).collect();
        (v.len() >= 3 && v[1].starts_with("_adb")).then(|| (v[0].to_string(), v[1].trim_end_matches('.').to_string(), v[2].to_string())) }).collect()
}
/// Connected devices: (serial as adb names it, state, model).
fn devices() -> Vec<(String, String, String)> {
    adbx(&["devices", "-l"]).1.lines().skip(1).filter_map(|l| { let mut w = l.split_whitespace(); let s = w.next()?.to_string(); let st = w.next()?.to_string();
        let model = l.split_whitespace().find_map(|x| x.strip_prefix("model:")).unwrap_or("").replace('_', " ");
        Some((s, st, model)) }).collect()
}
/// "adb-2C191FDH3001TX-2KdumJ" → "2C191FDH3001TX"
fn serial_of(guid: &str) -> String { guid.strip_prefix("adb-").and_then(|s| s.rsplit_once('-')).map(|(a, _)| a.to_string()).unwrap_or_default() }
/// A saved phone's Wi-Fi address right now, when it is in reach with Wireless debugging on.
fn addr_of(p: &Phone, ms: &[(String, String, String)]) -> Option<String> {
    ms.iter().find(|(n, t, _)| t == "_adb-tls-connect._tcp" && (n == &p.guid || serial_of(n) == p.serial)).map(|m| m.2.clone())
}
fn on(p: &Phone, devs: &[(String, String, String)], addr: Option<&str>) -> bool {
    devs.iter().any(|(s, st, _)| st == "device" && (Some(s.as_str()) == addr || s.contains(&p.serial)))
}

/// The paired phones (connecting the ones in reach), and other devices adb sees (a USB cable, an emulator).
#[tauri::command(async)]
pub(crate) fn phone_list(st: St) -> R<Value> {
    let Some(a) = adb() else { return Ok(json!({"adb": false})) };
    let mut devs = devices();
    // a phone connected over Wi-Fi's secure channel is paired with this computer (by Pubbi, or by hand or an AI before): kept as one of ours
    let found: Vec<Phone> = devs.iter().filter_map(|(s, st, m)| { let g = s.split("._adb-tls-connect").next().filter(|_| st == "device" && s.contains("._adb-tls-connect"))?;
        Some(Phone { serial: serial_of(g), name: if m.is_empty() { "Android phone".into() } else { m.clone() }, guid: g.to_string() }) }).collect();
    let saved = { let mut cfg = st.cfg.lock().unwrap(); let n = cfg.phones.len();
        for f in found { if !f.serial.is_empty() && !cfg.phones.iter().any(|p| p.serial == f.serial) { cfg.phones.push(f); } }
        if cfg.phones.len() != n { store::save(&cfg); } cfg.phones.clone() };
    let ms = if saved.is_empty() { vec![] } else { mdns() };
    let mut joined = false;
    for p in &saved { if let Some(ad) = addr_of(p, &ms) { if !on(p, &devs, Some(&ad)) { adbx(&["connect", &ad]); joined = true; } } }
    if joined { devs = devices(); }
    let phones: Vec<Value> = saved.iter().map(|p| { let ad = addr_of(p, &ms); json!({"serial": p.serial, "name": p.name, "on": on(p, &devs, ad.as_deref()), "near": ad.is_some()}) }).collect();
    let others: Vec<Value> = devs.iter().filter(|(s, st, _)| st == "device" && !saved.iter().any(|p| s.contains(&p.serial) || addr_of(p, &ms).as_deref() == Some(s.as_str())))
        .map(|(s, _, m)| json!({"serial": s, "name": if s.starts_with("emulator-") { "Android emulator".to_string() } else if m.is_empty() { s.clone() } else { m.clone() }, "kind": if s.starts_with("emulator-") { "emulator" } else if s.contains(':') || s.contains("._adb") { "wifi" } else { "usb" }})).collect();
    Ok(json!({"adb": true, "path": a.to_string_lossy(), "phones": phones, "others": others}))
}

/// One pairing at a time: the QR's name and password, and a number that ends an older wait.
static PAIR: Mutex<(String, String, u64)> = Mutex::new((String::new(), String::new(), 0));
/// Projects whose AI showed the phone step: told when a phone is connected.
static WANT: Mutex<Vec<String>> = Mutex::new(vec![]);
pub(crate) fn wanted(pid: &str) { let mut w = WANT.lock().unwrap(); if !w.iter().any(|x| x == pid) { w.push(pid.to_string()); } }

fn rnd(n: usize) -> String { let mut b = vec![0u8; n]; let _ = getrandom::getrandom(&mut b);
    b.iter().map(|x| b"abcdefghijkmnpqrstuvwxyz23456789"[(*x as usize) % 32] as char).collect() }

/// A new QR to scan (Wireless debugging › Pair device with QR code); Pubbi waits up to 3 minutes for the phone.
#[tauri::command(async)]
pub(crate) fn phone_qr(app: AppHandle) -> R<Value> {
    if adb().is_none() { return Err("adb is not on this computer yet".into()) }
    adbx(&["start-server"]);
    let (name, pass) = (format!("pubbi-{}", rnd(6)), rnd(12));
    let g = { let mut p = PAIR.lock().unwrap(); p.2 += 1; *p = (name.clone(), pass.clone(), p.2); p.2 };
    let text = format!("WIFI:T:ADB;S:{name};P:{pass};;");
    let svg = crate::projects::qr(text)?;
    std::thread::spawn(move || {
        let t0 = std::time::Instant::now();
        while t0.elapsed().as_secs() < 180 && PAIR.lock().unwrap().2 == g {
            if let Some(m) = mdns().into_iter().find(|(n, t, _)| n == &name && t == "_adb-tls-pairing._tcp") {
                let r = finish(&app, &m.2, &pass);
                if PAIR.lock().unwrap().2 == g { done(&app, r); }
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(1200));
        }
        if PAIR.lock().unwrap().2 == g { crate::claude::emit(&app, "phones", json!({"err": "The phone didn't show up in 3 minutes. Make a new code and scan it with the phone on the same Wi-Fi as this computer."})); }
    });
    Ok(json!({"svg": svg}))
}
/// The other way: the six-digit code and the address:port the phone shows under it.
#[tauri::command(async)]
pub(crate) fn phone_code(app: AppHandle, addr: String, code: String) -> R<()> {
    let addr = addr.trim().to_string(); let code: String = code.chars().filter(|c| c.is_ascii_digit()).collect();
    if code.len() != 6 { return Err("The code has 6 digits.".into()) }
    if !addr.contains(':') || !addr.chars().all(|c| c.is_ascii_alphanumeric() || ".:-[]".contains(c)) { return Err("The address looks like 192.168.1.20:37000.".into()) }
    PAIR.lock().unwrap().2 += 1; // a QR wait ends
    let r = finish(&app, &addr, &code); let e = r.as_ref().err().cloned(); done(&app, r);
    e.map_or(Ok(()), Err)
}
/// Pair, connect, name it, save it.
fn finish(app: &AppHandle, at: &str, pass: &str) -> R<Phone> {
    let (_, out) = adbx(&["pair", at, pass]);
    if !out.contains("Successfully paired") { return Err(format!("The phone refused the pairing: {}", out.lines().last().unwrap_or("").trim())) }
    let guid = out.split("guid=").nth(1).map(|s| s.split(']').next().unwrap_or("").trim().to_string()).unwrap_or_default();
    let mut p = Phone { serial: serial_of(&guid), name: String::new(), guid };
    let t0 = std::time::Instant::now(); let mut ad = None;
    while ad.is_none() && t0.elapsed().as_secs() < 20 { ad = addr_of(&p, &mdns()); if ad.is_none() { std::thread::sleep(std::time::Duration::from_secs(1)); } }
    let s = match &ad { Some(a) => { adbx(&["connect", a]); a.clone() } None => p.serial.clone() };
    let get = |k: &str| adbx(&["-s", &s, "shell", "getprop", k]).1.trim().to_string();
    let (mk, md) = (get("ro.product.manufacturer"), get("ro.product.model"));
    p.name = if md.is_empty() || md.contains("error") { "Android phone".into() } else if md.to_lowercase().starts_with(&mk.to_lowercase()) || mk.is_empty() { md } else { format!("{} {md}", cap(&mk)) };
    let st = app.state::<std::sync::Arc<crate::State>>();
    let mut cfg = st.cfg.lock().unwrap();
    cfg.phones.retain(|x| x.serial != p.serial || p.serial.is_empty());
    cfg.phones.push(p.clone());
    store::save(&cfg);
    Ok(p)
}
fn cap(s: &str) -> String { let mut c = s.chars(); c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default() }
fn done(app: &AppHandle, r: R<Phone>) {
    match r {
        Ok(p) => {
            crate::claude::emit(app, "phones", json!({"ok": p.name}));
            let st = app.state::<std::sync::Arc<crate::State>>();
            for pid in std::mem::take(&mut *WANT.lock().unwrap()) {
                crate::claude::session(app, &st, &pid).inbox.push(crate::claude::Input::Msg(format!("(Pubbi, not the user) The phone {} is paired and connected: adb devices lists it. Carry on with what needed it.", p.name)));
            }
        }
        Err(e) => crate::claude::emit(app, "phones", json!({"err": e})),
    }
}

/// Forget a phone here (it can also be removed on the phone, under Wireless debugging › Paired devices).
#[tauri::command(async)]
pub(crate) fn phone_forget(st: St, serial: String) -> R<()> {
    let p = { let mut cfg = st.cfg.lock().unwrap(); let p = cfg.phones.iter().find(|p| p.serial == serial).cloned(); cfg.phones.retain(|p| p.serial != serial); store::save(&cfg); p };
    if let Some(ad) = p.and_then(|p| addr_of(&p, &mdns())) { adbx(&["disconnect", &ad]); }
    Ok(())
}

/// Google's platform tools (adb) when no Android SDK is here.
#[tauri::command(async)]
pub(crate) fn phone_adb_install() -> R<()> {
    let o = if cfg!(windows) { store::run("winget", &["install", "-e", "--id", "Google.PlatformTools", "--accept-package-agreements", "--accept-source-agreements"], None, &[]) }
        else if cfg!(target_os = "macos") { store::run("brew", &["install", "android-platform-tools"], None, &[]) }
        else { return Err("Install adb with your package manager (android-tools-adb or android-platform-tools).".into()) };
    if o.ok || adb().is_some() { Ok(()) } else { Err(format!("{}{}", o.stderr.trim(), o.stdout.lines().last().unwrap_or_default())) }
}
