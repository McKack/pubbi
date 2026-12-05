//! Connecting a service through the user's own browser: the service's MCP server offers OAuth (2.1, PKCE, dynamic client
//! registration, as MCP's authorization spec has it). Pubbi registers itself as "Pubbi", opens the service's approval page in the
//! user's normal browser, where they are usually signed in already, and waits on this PC for the answer. No cookies are copied and
//! no page is driven: the user approves Pubbi themselves. The token stays in the keychain and is renewed by itself.
use crate::claude::emit;
use crate::*;
use std::io::{Read, Write};
use std::time::{Duration, Instant};

/// What is kept in the keychain for an account connected this way.
#[derive(serde::Serialize, serde::Deserialize, Clone, Default)]
pub(crate) struct Tok { access: String, #[serde(default)] refresh: String, #[serde(default)] exp: u64, client: String, #[serde(default)] secret: String, token_url: String, resource: String }

fn slot(id: &str) -> String { format!("dev:{id}:oauth") }
fn load(id: &str) -> Option<Tok> { serde_json::from_str(&store::get_token(&slot(id))?).ok().filter(|t: &Tok| !t.access.is_empty()) }
fn keep(id: &str, t: &Tok) { store::set_token(&slot(id), &serde_json::to_string(t).unwrap_or_default()); }
/// Connected through the browser.
pub(crate) fn has(id: &str) -> bool { load(id).is_some() }
pub(crate) fn drop(id: &str) { store::drop_token(&slot(id)); }

/// A working access token: renewed a minute before it runs out (or when the service has no expiry, used as is).
pub(crate) fn token(id: &str) -> Option<String> {
    let mut t = load(id)?;
    if t.exp == 0 || t.exp > store::now() as u64 + 60 || t.refresh.is_empty() { return Some(t.access) }
    let v = form(&t.token_url, &[("grant_type", "refresh_token"), ("refresh_token", &t.refresh), ("client_id", &t.client), ("client_secret", &t.secret), ("resource", &t.resource)]).ok()?;
    fill(&mut t, &v)?;
    keep(id, &t);
    Some(t.access)
}
fn fill(t: &mut Tok, v: &Value) -> Option<()> {
    t.access = v["access_token"].as_str().filter(|x| !x.is_empty())?.into();
    if let Some(r) = v["refresh_token"].as_str() { t.refresh = r.into(); }
    t.exp = v["expires_in"].as_u64().map(|s| store::now() as u64 + s).unwrap_or(0);
    Some(())
}

fn agent() -> ureq::Agent { ureq::AgentBuilder::new().redirects(0).timeout(Duration::from_secs(20)).user_agent(concat!("Pubbi/", env!("CARGO_PKG_VERSION"))).build() }
fn read(r: Result<ureq::Response, ureq::Error>) -> R<Value> {
    let t = match r { Ok(r) => r.into_string().map_err(|e| e.to_string())?, Err(ureq::Error::Status(c, r)) => {
        let b: Value = serde_json::from_str(&r.into_string().unwrap_or_default()).unwrap_or_default();
        return Err(format!("the service answered {c}{}", b["error_description"].as_str().or(b["error"].as_str()).or(b["message"].as_str()).map(|e| format!(": {}", e.chars().take(200).collect::<String>())).unwrap_or_default())) }
        Err(_) => return Err("the service couldn't be reached".into()) };
    serde_json::from_str(&t).map_err(|_| "the service sent something else than expected".into())
}
fn get(url: &str) -> R<Value> { read(agent().get(url).set("Accept", "application/json").call()) }
fn form(url: &str, kv: &[(&str, &str)]) -> R<Value> { read(agent().post(url).set("Accept", "application/json").send_form(&kv.iter().filter(|x| !x.1.is_empty()).copied().collect::<Vec<_>>())) }
fn post(url: &str, body: &Value) -> R<Value> { read(agent().post(url).set("Accept", "application/json").set("Content-Type", "application/json").send_string(&body.to_string())) }

fn rand(n: usize) -> R<String> { let mut b = vec![0u8; n]; getrandom::getrandom(&mut b).map_err(|e| e.to_string())?; Ok(setup::b64url(&b)) }
fn challenge(verifier: &str) -> String { use sha2::Digest; setup::b64url(&sha2::Sha256::digest(verifier.as_bytes())) }
/// "https://host/path" → ("https://host", "/path" without a trailing slash, "" for the root)
fn split(u: &str) -> R<(String, String)> {
    let x: tauri::Url = u.parse().map_err(|_| "bad address")?;
    if x.scheme() != "https" { return Err("https only".into()) }
    Ok((format!("https://{}", x.host_str().unwrap_or("")), x.path().trim_end_matches('/').to_string()))
}

struct Meta { auth: String, token: String, reg: String, scope: String, resource: String }
/// The resource's metadata names its authorization server; that one's metadata names the endpoints.
fn discover(mcp: &str) -> R<Meta> {
    let (o, p) = split(mcp)?;
    let pr = get(&format!("{o}/.well-known/oauth-protected-resource{p}")).or_else(|_| get(&format!("{o}/.well-known/oauth-protected-resource"))).unwrap_or_default();
    let a = pr["authorization_servers"][0].as_str().unwrap_or(&o).trim_end_matches('/').to_string();
    let (ao, ap) = split(&a)?;
    let m = get(&format!("{ao}/.well-known/oauth-authorization-server{ap}")).or_else(|_| get(&format!("{a}/.well-known/oauth-authorization-server")))
        .or_else(|_| get(&format!("{a}/.well-known/openid-configuration")))?;
    let s = |k: &str| m[k].as_str().unwrap_or("").to_string();
    let same = |u: &str| split(u).is_ok_and(|(h, _)| h.starts_with("https://")); // endpoints over https only
    let (auth, token, reg) = (s("authorization_endpoint"), s("token_endpoint"), s("registration_endpoint"));
    if !same(&auth) || !same(&token) { return Err("the service doesn't offer a browser sign-in for apps".into()) }
    if reg.is_empty() { return Err("the service doesn't let apps register themselves".into()) }
    // every right the server lists but reading stored secrets: those stay out of the AI's reach
    let scope = pr["scopes_supported"].as_array().into_iter().flatten().filter_map(|x| x.as_str()).filter(|x| !x.contains("secret")).collect::<Vec<_>>().join(" ");
    Ok(Meta { auth, token, reg, scope, resource: pr["resource"].as_str().unwrap_or(mcp).to_string() })
}

/// The page the browser shows when it comes back to Pubbi.
fn reply(c: &mut std::net::TcpStream, ok: bool, text: &str) {
    let body = format!("<!doctype html><meta charset=utf-8><title>Pubbi</title><body style=\"font:18px/1.5 system-ui,sans-serif;background:#1c1920;color:#faf2e5;display:grid;place-items:center;height:100vh;margin:0\"><div style=\"max-width:520px;padding:32px;border-radius:24px;background:#26222b;text-align:center\"><div style=\"font-size:44px\">{}</div><h2 style=\"margin:8px 0\">{}</h2><p style=\"color:#b5aba2\">{}</p></div>",
        if ok { "&#10003;" } else { "&#10007;" }, if ok { "Pubbi is connected" } else { "Not connected" }, text.replace('<', "&lt;"));
    let _ = write!(c, "HTTP/1.1 {}\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", if ok { "200 OK" } else { "400 Bad Request" }, body.len());
}
fn query(line: &str) -> Option<(String, Vec<(String, String)>)> {
    let u: tauri::Url = format!("http://127.0.0.1{}", line.split(' ').nth(1)?).parse().ok()?;
    Some((u.path().to_string(), u.query_pairs().map(|(k, v)| (k.into(), v.into())).collect()))
}

/// Pressed by the user (a yes for this one service): register, open the approval page in their browser, wait for the answer.
/// `alive` says whether this run still counts (the card's Stop, or a newer run).
pub(crate) fn connect(app: &AppHandle, pid: &str, kind: &str, name: &str, mcp: &str, alive: &dyn Fn() -> bool) -> R<Tok> {
    let step = |t: String| emit(app, "svccon", json!({"pid": pid, "kind": kind, "step": t, "have": []}));
    step(format!("Getting {name}'s sign-in page ready"));
    let m = discover(mcp)?;
    let l = std::net::TcpListener::bind("127.0.0.1:0").map_err(|e| e.to_string())?;
    l.set_nonblocking(true).map_err(|e| e.to_string())?;
    let back = format!("http://127.0.0.1:{}/callback", l.local_addr().map_err(|e| e.to_string())?.port());
    let reg = post(&m.reg, &json!({"client_name": "Pubbi", "redirect_uris": [back], "grant_types": ["authorization_code", "refresh_token"], "response_types": ["code"], "token_endpoint_auth_method": "none"}))?;
    let client = reg["client_id"].as_str().ok_or("the service didn't register Pubbi")?.to_string();
    let secret = reg["client_secret"].as_str().unwrap_or("").to_string(); // Supabase gives one and wants it back
    let (verifier, state) = (rand(48)?, rand(18)?);
    let mut u: tauri::Url = m.auth.parse().map_err(|_| "bad address")?;
    u.query_pairs_mut().append_pair("response_type", "code").append_pair("client_id", &client).append_pair("redirect_uri", &back)
        .append_pair("code_challenge", &challenge(&verifier)).append_pair("code_challenge_method", "S256").append_pair("state", &state).append_pair("resource", &m.resource);
    if !m.scope.is_empty() { u.query_pairs_mut().append_pair("scope", &m.scope); }
    tauri_plugin_opener::open_url(u.as_str(), None::<&str>).map_err(|e| format!("your browser didn't open: {e}"))?;
    step(format!("In your browser: sign in to {name} if it asks, then approve Pubbi"));
    let end = Instant::now() + Duration::from_secs(15 * 60);
    let code = loop {
        if Instant::now() > end { return Err(format!("{name} didn't answer within 15 minutes. Nothing was saved; start again when you are ready")) }
        if !alive() { return Err("stopped".into()) }
        let Ok((mut c, _)) = l.accept() else { std::thread::sleep(Duration::from_millis(250)); continue };
        let _ = c.set_nonblocking(false); let _ = c.set_read_timeout(Some(Duration::from_secs(5)));
        let mut buf = [0u8; 4096]; let n = c.read(&mut buf).unwrap_or(0);
        let Some((path, q)) = query(String::from_utf8_lossy(&buf[..n]).lines().next().unwrap_or("")) else { continue };
        let arg = |k: &str| q.iter().find(|x| x.0 == k).map(|x| x.1.clone()).unwrap_or_default();
        if path != "/callback" { let _ = write!(c, "HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"); continue }
        if arg("state") != state { reply(&mut c, false, "This answer wasn't for this sign-in. Go back to Pubbi and start again."); continue }
        if !arg("error").is_empty() {
            let why = if arg("error") == "access_denied" { "You said no, so nothing was connected.".to_string() } else { format!("{name} said: {}", arg("error_description").chars().take(200).collect::<String>()) };
            reply(&mut c, false, &why); return Err(why)
        }
        let code = arg("code");
        if code.is_empty() { reply(&mut c, false, "No answer came with it. Go back to Pubbi and start again."); continue }
        // the browser hears "connected" only once the token is in hand
        step(format!("Saving the connection to {name}"));
        let got = form(&m.token, &[("grant_type", "authorization_code"), ("code", &code), ("redirect_uri", &back), ("client_id", &client), ("client_secret", &secret), ("code_verifier", &verifier), ("resource", &m.resource)])
            .and_then(|v| { let mut t = Tok { client: client.clone(), secret: secret.clone(), token_url: m.token.clone(), resource: m.resource.clone(), ..Default::default() };
                fill(&mut t, &v).ok_or("the service sent no token".to_string())?; Ok(t) });
        match &got {
            Ok(_) => reply(&mut c, true, &format!("{name} is connected. You can close this tab and go back to Pubbi.")),
            Err(e) => reply(&mut c, false, &format!("{name} approved Pubbi, but Pubbi couldn't save it ({e}). Go back to Pubbi and press Try again.")),
        }
        break got;
    };
    code
}
/// Kept for this account (after `connect`).
pub(crate) fn save(id: &str, t: &Tok) { keep(id, t); }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pkce_and_callback() {
        // RFC 7636 appendix B
        assert_eq!(challenge("dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk"), "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM");
        assert_eq!(rand(48).unwrap().len(), 64);
        let (p, q) = query("GET /callback?code=a%2Fb&state=x HTTP/1.1").unwrap();
        assert_eq!(p, "/callback"); assert_eq!(q, vec![("code".into(), "a/b".into()), ("state".into(), "x".into())]);
        assert_eq!(split("https://access.stripe.com/mcp/").unwrap(), ("https://access.stripe.com".into(), "/mcp".into()));
        assert!(split("http://x.com").is_err());
    }
}
#[cfg(test)]
mod live {
    /// Reads only the services' public metadata: `cargo test discover_live -- --ignored`
    #[test]
    #[ignore]
    fn discover_live() {
        for s in crate::connect::SVCS.iter().filter(|s| !s.mcp.is_empty()) {
            let m = super::discover(s.mcp).unwrap_or_else(|e| panic!("{}: {e}", s.kind));
            println!("{}: {} | {} | scope '{}' | {}", s.kind, m.auth, m.reg, m.scope, m.resource);
        }
    }
}
