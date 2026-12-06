//! Keep-alive for sign-ins in the shared browser: a site where the user signed in is remembered, and one not opened for a
//! while is opened again in a hidden view, so its session cookie renews before it runs out. A visit that lands on a sign-in
//! page marks the site "signed out", and the page offers to sign in again. Kept in ~/.clauracle/browser/keepalive.json.
use super::*;
use std::time::{SystemTime, UNIX_EPOCH};

const LABEL: &str = "web-keepalive";
/// A site not seen for this long is visited (most sessions slide on activity; the shortest common ones last a day or two).
const STALE: u64 = 12 * 3600;
const EVERY: u64 = 30 * 60;

#[derive(serde::Serialize, serde::Deserialize, Clone, Default)]
pub(crate) struct Site {
    /// the page to open: origin of the last signed-in page seen there
    url: String,
    /// last time a signed-in page of the site loaded (the user's or a keep-alive visit)
    seen: u64,
    /// false = the last visit landed on a sign-in page
    ok: bool,
    /// the user switched keep-alive off for this site
    #[serde(default)]
    off: bool,
}
type Sites = std::collections::BTreeMap<String, Site>;

static LIST: Mutex<Option<Sites>> = Mutex::new(None);
static BUSY: Mutex<bool> = Mutex::new(false);

fn now() -> u64 { SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0) }
fn file() -> std::path::PathBuf { dirs::home_dir().unwrap_or_default().join(".clauracle/browser/keepalive.json") }
fn with<T>(f: impl FnOnce(&mut Sites) -> T) -> T {
    let mut l = lock(&LIST);
    let s = l.get_or_insert_with(|| std::fs::read_to_string(file()).ok().and_then(|t| serde_json::from_str(t.trim_start_matches('\u{feff}')).ok()).unwrap_or_default());
    f(s)
}
fn save(s: &Sites) { if let Ok(t) = serde_json::to_string_pretty(s) { let f = file(); if let Some(d) = f.parent() { let _ = std::fs::create_dir_all(d); } let _ = std::fs::write(f, t); } }
/// Sites whose sign-in page showed: listed only once a signed-in page follows (a sign-in page alone is no sign-in).
static PENDING: Mutex<Option<HashSet<String>>> = Mutex::new(None);

/// The site a host belongs to: its last two labels (accounts.google.com and myaccount.google.com are one sign-in).
/// ponytail: no public-suffix list, so example.co.uk counts as "co.uk"; sites like that only share an entry.
fn site(host: &str) -> String {
    let h = host.trim_end_matches('.').to_ascii_lowercase();
    let p: Vec<&str> = h.split('.').collect();
    if p.len() <= 2 || h.parse::<std::net::IpAddr>().is_ok() { h } else { p[p.len() - 2..].join(".") }
}

/// In the page: does it ask for a sign-in? (a password field shows, or the address is a sign-in page)
const LOGIN: &str = "(() => { const pw = [...document.querySelectorAll('input[type=password]')].some(e => { const r = e.getBoundingClientRect(); return r.width > 0 && r.height > 0; }); \
  return pw || /log-?in|sign-?in|logg-?inn|\\/auth\\b|\\/sso\\b|signin|oauth/i.test(location.pathname + location.hostname.split('.')[0].replace(/^(accounts|auth|login|id|sso)$/, '/auth')); })()";

/// A page finished loading in any project's view: learn the site. A sign-in page starts an entry (or marks it signed out);
/// a normal page of a known site renews it. Sites never signed in to stay unknown.
pub(super) fn loaded(v: &Webview) {
    let Ok(u) = v.url() else { return };
    if !matches!(u.scheme(), "http" | "https") || local(&u) { return }
    let Some(host) = u.host_str().map(str::to_string) else { return };
    let v = v.clone();
    tauri::async_runtime::spawn(async move {
        let login = eval(&v, LOGIN).await.ok().and_then(|x| x.as_bool()).unwrap_or(false);
        let key = site(&host);
        let k2 = key.clone();
        with(move |s| { let key = k2;
            match (s.get_mut(&key), login) {
                (None, true) => { lock(&PENDING).get_or_insert_default().insert(key); return }
                (None, false) => { if !lock(&PENDING).get_or_insert_default().remove(&key) { return }
                    s.insert(key, Site { url: format!("{}://{host}/", u.scheme()), seen: now(), ok: true, off: false }); }
                (Some(e), true) => e.ok = e.ok && e.seen + 60 > now(), // a sign-in page right after a good one = a new step, not signed out
                (Some(e), false) => { e.ok = true; e.seen = now(); e.url = format!("{}://{host}/", u.scheme()); }
            }
            save(s);
        });
        // a signed-in page of a known site: its sign-in must outlive Pubbi
        let known = with(|s| s.get(&key).is_some_and(|e| e.ok && !e.off));
        if known && !login { keep_cookies(&v, &key).await; }
    });
}

/// How long a kept sign-in lasts without a visit (every visit, also keep-alive's, renews it).
const KEEP_DAYS: u64 = 30;

/// Sites like Apple sign in with session cookies (no end date) unless "Keep me signed in" is ticked, and the browser drops
/// those when it closes: every Pubbi restart signed the user out. For a site they signed in to, those cookies get an end date,
/// so the sign-in survives a restart like a ticked "Keep me signed in". Only that site's cookies; the values never leave the browser.
#[cfg(windows)]
async fn keep_cookies(v: &Webview, site: &str) {
    let Ok(all) = cdp(v, "Network.getAllCookies", json!({})).await else { return };
    let until = (now() + KEEP_DAYS * 86400) as f64;
    for c in all["cookies"].as_array().into_iter().flatten() {
        if c["session"] != true { continue }
        let domain = c["domain"].as_str().unwrap_or("");
        let bare = domain.trim_start_matches('.');
        if bare != site && !bare.ends_with(&format!(".{site}")) { continue }
        let mut kept = json!({"name": c["name"], "value": c["value"], "path": c["path"], "secure": c["secure"], "httpOnly": c["httpOnly"], "expires": until});
        if domain.starts_with('.') { kept["domain"] = json!(domain); } // a cookie for the whole site
        else { kept["url"] = json!(format!("https://{bare}{}", c["path"].as_str().unwrap_or("/"))); } // one host only: stays so
        if let Some(s) = c["sameSite"].as_str() { kept["sameSite"] = json!(s); }
        if let Some(s) = c["partitionKey"].as_object() { kept["partitionKey"] = json!(s); }
        let _ = cdp(v, "Network.setCookie", kept).await;
    }
}
#[cfg(not(windows))]
async fn keep_cookies(_v: &Webview, _site: &str) {}

/// The loop: a minute after start, then every half hour, visit what went stale.
pub(crate) fn start(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(Duration::from_secs(90)).await;
        loop { let _ = pass(&app, false).await; tokio::time::sleep(Duration::from_secs(EVERY)).await; }
    });
}

/// Visit every site that is on and stale (`all` = every site that is on). Returns how many are still signed in.
async fn pass(app: &AppHandle, all: bool) -> Result<usize, String> {
    { let mut b = lock(&BUSY); if *b { return Err("A keep-alive round is already running.".into()) } *b = true; }
    struct Done; impl Drop for Done { fn drop(&mut self) { *lock(&BUSY) = false; } }
    let _d = Done;
    let due: Vec<(String, String)> = with(|s| s.iter().filter(|(_, e)| !e.off && !e.url.is_empty() && (all || e.ok && e.seen + STALE < now()))
        .map(|(k, e)| (k.clone(), e.url.clone())).collect());
    if due.is_empty() { return Ok(with(|s| s.values().filter(|e| e.ok && !e.off).count())) }
    let v = view(app)?;
    for (key, url) in due {
        let Ok(u) = url.parse::<tauri::Url>() else { continue };
        if v.navigate(u).is_err() { continue }
        // until the page settles (redirects of a sign-in check), then look
        let mut login = None;
        for _ in 0..20 {
            tokio::time::sleep(Duration::from_millis(1500)).await;
            if eval(&v, "document.readyState").await.ok().and_then(|x| x.as_str().map(|s| s == "complete")) != Some(true) { continue }
            tokio::time::sleep(Duration::from_secs(2)).await; // a script redirect after load
            login = eval(&v, LOGIN).await.ok().and_then(|x| x.as_bool());
            break;
        }
        let Some(login) = login else { continue }; // didn't load (offline): try again next round
        if !login { keep_cookies(&v, &key).await; } // still signed in: the sign-in's end date moves on
        let gone = with(|s| { let Some(e) = s.get_mut(&key) else { return false };
            let was = e.ok; e.ok = !login; if !login { e.seen = now(); } save(s); was && login });
        if gone { emit(app, "keepalive", json!({"site": key, "ok": false})); }
    }
    let _ = v.navigate("about:blank".parse().unwrap());
    emit(app, "keepalive", json!({}));
    Ok(with(|s| s.values().filter(|e| e.ok && !e.off).count()))
}

/// The hidden view, made once, parked outside the window like the AI's own view (a hidden one doesn't load scripts reliably).
fn view(app: &AppHandle) -> Result<Webview, String> {
    if let Some(v) = app.get_webview(LABEL) { return Ok(v) }
    let b = tauri::webview::WebviewBuilder::new(LABEL, tauri::WebviewUrl::External("about:blank".parse().unwrap()))
        .data_directory(profile("")).data_store_identifier(*b"pubbi-browser-01").focused(false)
        .on_navigation(web_ok)
        .on_new_window(|_, _| tauri::webview::NewWindowResponse::Deny);
    app.get_window("main").ok_or("no main window")?.add_child(b, P::new(OFF, 0.0), Z::new(1000.0, 700.0)).map_err(|e| e.to_string())
}

#[derive(serde::Serialize)]
pub(crate) struct Row { site: String, url: String, seen: u64, ok: bool, on: bool }

/// Settings: the remembered sites, signed-out ones first.
#[tauri::command]
pub(crate) fn keepalive_list() -> Vec<Row> {
    let mut r: Vec<Row> = with(|s| s.iter().map(|(k, e)| Row { site: k.clone(), url: e.url.clone(), seen: e.seen, ok: e.ok, on: !e.off }).collect());
    r.sort_by_key(|x| (x.ok, x.site.clone()));
    r
}
/// on = keep it signed in; forget = drop it from the list.
#[tauri::command]
pub(crate) fn keepalive_set(site: String, on: Option<bool>, forget: Option<bool>) {
    with(|s| { if forget == Some(true) { s.remove(&site); } else if let (Some(e), Some(on)) = (s.get_mut(&site), on) { e.off = !on; } save(s); });
}
/// "Check now": visit every site that is on; the number still signed in.
#[tauri::command(async)]
pub(crate) async fn keepalive_now(app: AppHandle) -> Result<usize, String> { pass(&app, true).await }

#[cfg(test)]
mod tests {
    use super::site;
    #[test]
    fn sites() {
        assert_eq!(site("accounts.google.com"), "google.com");
        assert_eq!(site("github.com"), "github.com");
        assert_eq!(site("dash.cloudflare.com."), "cloudflare.com");
        assert_eq!(site("10.0.0.2"), "10.0.0.2");
    }
}
