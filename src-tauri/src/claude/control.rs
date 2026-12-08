//! Control requests: permissions and allow rules, the ui tool and Pubbi's in-process MCP server.
use super::*;

pub(crate) async fn control(app: &AppHandle, st: &Arc<State>, pid: &str, live: &Arc<Live>, conn: &Conn, v: Value) {
    let req = &v["request"];
    let id = v["request_id"].clone();
    let resp = match req["subtype"].as_str() {
        Some("can_use_tool") => Ok(permission(app, st, pid, req).await),
        Some("mcp_message") => Ok(json!({"mcp_response": mcp_any(app, st, pid, live, &req["message"]).await})),
        Some("hook_callback") => Ok(pre_tool(app, pid, &req["input"])),
        s => Err(format!("unsupported control request {s:?}")),
    };
    let out = match resp {
        Ok(r) => json!({"type": "control_response", "response": {"subtype": "success", "request_id": id, "response": r}}),
        Err(e) => json!({"type": "control_response", "response": {"subtype": "error", "request_id": id, "error": e}}),
    };
    let _ = conn.write(&out).await;
}

/// Before each shell command (PreToolUse hook, turn.rs): a model file fetched by hand is refused (the download tool shows it
/// with a bar), and work on the image engine makes Pubbi watch it, so whatever it makes shows in the chat.
pub(crate) fn pre_tool(app: &AppHandle, pid: &str, input: &Value) -> Value {
    let cmd = input["tool_input"]["command"].as_str().unwrap_or("");
    if crate::images_watch::touches_engine(cmd) { crate::images_watch::watch(app, pid); }
    match model_fetch(cmd) {
        Some(why) => json!({"hookSpecificOutput": {"hookEventName": "PreToolUse", "permissionDecision": "deny", "permissionDecisionReason": why}}),
        None => json!({}),
    }
}
/// Why a command must go through the download tool instead (a model file or hub download by hand), or None.
pub(crate) fn model_fetch(cmd: &str) -> Option<String> {
    static GET: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| regex::Regex::new(r"(?i)\b(curl|wget|aria2c|invoke-webrequest|iwr|start-bitstransfer)\b").unwrap());
    static MODEL: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| regex::Regex::new(r"(?i)(huggingface\.co/|hf\.co/|civitai\.com/|\.safetensors\b|\.gguf\b|\.ckpt\b|\.pth\b|\.onnx\b)").unwrap());
    static HUB: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| regex::Regex::new(r"(?i)\b(hf|huggingface-cli)\s+download\b").unwrap());
    static PEEK: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| regex::Regex::new(r"(\s-[A-Za-z]*I[A-Za-z]*\b|\s--head\b|\s-r\s|\s--range\b|/api/)").unwrap());
    let hit = HUB.is_match(cmd) || GET.is_match(cmd) && MODEL.is_match(cmd) && !PEEK.is_match(cmd);
    hit.then(|| "Pubbi: model files go through mcp__clauracle__download (load it with ToolSearch select:mcp__clauracle__download), never curl, wget or a hub CLI: the chat then shows each file with a progress bar, it resumes, and Hugging Face/Civitai keys are used for you. Call it with files [{url, to}] (to = a folder ending in / or a file path).".into())
}

/// One MCP message: `ui` waits on the page's reply (async), the rest is answered by the sync `mcp`.
pub(crate) async fn mcp_any(app: &AppHandle, st: &Arc<State>, pid: &str, live: &Arc<Live>, m: &Value) -> Value {
    if m["method"] == "tools/call" && m["params"]["name"] == "delegate" {
        let t = delegate::run(app, st, pid, &m["params"]["arguments"]).await;
        return json!({"jsonrpc": "2.0", "id": m["id"], "result": {"content": [{"type": "text", "text": t}]}});
    }
    if m["method"] == "tools/call" && m["params"]["name"] == "browser" {
        let c = crate::browser::run(app, st, pid, &m["params"]["arguments"]).await;
        return json!({"jsonrpc": "2.0", "id": m["id"], "result": {"content": c}});
    }
    if m["method"] == "tools/call" && m["params"]["name"] == "service" {
        let t = crate::connect::run(app, st, pid, &m["params"]["arguments"]).await;
        return json!({"jsonrpc": "2.0", "id": m["id"], "result": {"content": [{"type": "text", "text": t}]}});
    }
    if m["method"] == "tools/call" && m["params"]["name"] == "download" {
        let t = crate::downloads::run(app, st, pid, &m["params"]["arguments"]).await;
        return json!({"jsonrpc": "2.0", "id": m["id"], "result": {"content": [{"type": "text", "text": t}]}});
    }
    if m["method"] == "tools/call" && m["params"]["name"] == "image" {
        let t = crate::images::run(app, st, pid, &m["params"]["arguments"]).await;
        return json!({"jsonrpc": "2.0", "id": m["id"], "result": {"content": [{"type": "text", "text": t}]}});
    }
    if m["method"] == "tools/call" && m["params"]["name"] == "env" {
        let t = env_tool(app, st, pid, &m["params"]["arguments"]);
        return json!({"jsonrpc": "2.0", "id": m["id"], "result": {"content": [{"type": "text", "text": t}]}});
    }
    if m["method"] == "tools/call" && m["params"]["name"] == "secret" {
        let keys: Vec<String> = m["params"]["arguments"]["keys"].as_array().map(|a| a.iter().filter_map(|k| k.as_str().map(String::from)).collect()).unwrap_or_default();
        let t = secret_tool(st, pid, keys).await;
        return json!({"jsonrpc": "2.0", "id": m["id"], "result": {"content": [{"type": "text", "text": t}]}});
    }
    if m["method"] == "tools/call" && m["params"]["name"] == "release" {
        let t = release_tool(app, st, pid, m["params"]["arguments"]["store"].as_str().unwrap_or("")).await;
        return json!({"jsonrpc": "2.0", "id": m["id"], "result": {"content": [{"type": "text", "text": t}]}});
    }
    if m["params"]["name"] != "ui" { return mcp(app, st, pid, live, m) }
    let a = &m["params"]["arguments"];
    // js runs with the page's full powers (every app command): only Pubbi's own repo gets it, for self-tests
    let t = if !a["js"].is_null() && !own_repo(st, pid) {
        "Refused: `js` only works in Pubbi's own project. Use sel/text/x,y to click and `show` to read.".to_string()
    } else { ui_tool(app, a).await };
    json!({"jsonrpc": "2.0", "id": m["id"], "result": {"content": [{"type": "text", "text": t}]}})
}

/// Asks whatever the project's mode and allow rules say; the card offers no lasting answer.
pub(crate) async fn ask_always(app: &AppHandle, st: &Arc<State>, pid: &str, tool: &str, input: Value) -> Result<(), String> {
    let (ask_id, (tx, rx)) = (store::new_id(), oneshot::channel());
    st.asks.lock().unwrap().insert(ask_id.clone(), tx);
    emit(app, "ask", json!({"pid": pid, "id": ask_id, "tool": tool, "input": input, "once": true}));
    let a = rx.await.unwrap_or(json!({"allow": false}));
    if a["allow"] == true { return Ok(()) }
    Err(a["note"].as_str().filter(|n| !n.is_empty()).unwrap_or("The user denied this.").to_string())
}

pub(crate) async fn permission(app: &AppHandle, st: &Arc<State>, pid: &str, req: &Value) -> Value {
    let tool = req["tool_name"].as_str().unwrap_or("");
    let input = req["input"].clone();
    // ui acts in the app as the user: it asks like any other tool (allow rules and bypass mode still apply)
    if tool.starts_with("mcp__clauracle__") && tool != "mcp__clauracle__ui" {
        return json!({"behavior": "allow", "updatedInput": input});
    }
    // OpenCode asks here for shell commands (the CLI's hook covers Claude): the same model-file and engine checks
    if matches!(tool, "Bash" | "PowerShell") {
        let cmd = input["command"].as_str().unwrap_or("");
        if crate::images_watch::touches_engine(cmd) { crate::images_watch::watch(app, pid); }
        if let Some(why) = model_fetch(cmd) { return json!({"behavior": "deny", "message": why}); }
    }
    let (cont, mode, allow) = st.project(pid).map(|p| (p.cont, p.mode, p.allow)).unwrap_or_default();
    if tool != "AskUserQuestion" && allowed(&allow, tool, &input, store::now() as u64) {
        return json!({"behavior": "allow", "updatedInput": input});
    }
    // the project's mode as set now: a switch mid-turn only reaches the CLI on reconnect, and CLI acceptEdits
    // still asks for files outside the project dir
    let edit = matches!(tool, "Edit" | "Write" | "MultiEdit" | "NotebookEdit");
    if mode == "bypassPermissions" && tool != "AskUserQuestion" || mode == "acceptEdits" && edit {
        return json!({"behavior": "allow", "updatedInput": input});
    }
    if tool == "AskUserQuestion" && cont != "off" {
        return json!({"behavior": "deny", "message": "Don't wait for the user: queue the questions with \
            mcp__clauracle__ask (they're answered later) and carry on with what doesn't depend on them."});
    }
    let ask_id = store::new_id();
    let (tx, rx) = oneshot::channel();
    st.asks.lock().unwrap().insert(ask_id.clone(), tx);
    emit(app, "ask", json!({"pid": pid, "id": ask_id, "tool": tool, "input": input}));
    let a = rx.await.unwrap_or(json!({"allow": false}));
    if a["allow"] != true {
        let note = a["note"].as_str().filter(|n| !n.is_empty()).unwrap_or("The user denied this.");
        return json!({"behavior": "deny", "message": note});
    }
    let mut input = input;
    if tool == "AskUserQuestion" {
        input["answers"] = a["answers"].clone();
    }
    if a["session"] == true { // "This session": CLI-side rule, gone when the CLI process ends (reconnect/clear)
        // rule(s) "Bash(grep:*)" → ruleContent "grep:*"; array = one per part of a compound command
        let list: Vec<&str> = a["rule"].as_array().map(|v| v.iter().filter_map(|x| x.as_str()).collect()).unwrap_or_else(|| a["rule"].as_str().into_iter().collect());
        let rules: Vec<Value> = list.iter().map(|s| { let mut r = json!({"toolName": tool});
            if let Some(c) = s.strip_prefix(tool).and_then(|s| s.strip_prefix('(')?.strip_suffix(')')) { r["ruleContent"] = json!(c); } r }).collect();
        let rules = if rules.is_empty() { vec![json!({"toolName": tool})] } else { rules };
        return json!({"behavior": "allow", "updatedInput": input, "updatedPermissions": [{"type": "addRules",
            "rules": rules, "behavior": "allow", "destination": "session"}]});
    }
    json!({"behavior": "allow", "updatedInput": input})
}

/// Project allow rule: "Tool" or "Bash(prefix:*)", optional "@<unix secs>" expiry (For 24 hours).
/// Prefix rules never match shell operators ∵ "grep x && rm …" must still ask.
pub(crate) fn rule_hit(rule: &str, tool: &str, input: &Value, now: u64) -> bool {
    let (rule, until) = rule.rsplit_once('@').and_then(|(r, t)| Some((r, t.parse::<u64>().ok()?))).unwrap_or((rule, u64::MAX));
    if now >= until { return false; }
    match rule.strip_suffix(":*)").and_then(|r| r.split_once('(')) {
        None => rule == tool,
        Some((t, pre)) => t == tool && input["command"].as_str().is_some_and(|c| { let c = c.trim();
            (c == pre || c.starts_with(&format!("{pre} "))) && !c.contains(['&', '|', ';', '`', '$', '>', '<', '\n']) }),
    }
}

/// Any rule allows it; Bash compound (&& || ; | newline) → every part must hit some rule ("cd x; git y" = cd + git rules).
/// Parts with $ ` > < & (substitution/redirect/background) still never match a prefix rule (rule_hit).
pub(crate) fn allowed(allow: &[String], tool: &str, input: &Value, now: u64) -> bool {
    let hit = |inp: &Value| allow.iter().any(|r| rule_hit(r, tool, inp, now));
    if hit(input) { return true; }
    let Some(c) = input["command"].as_str().filter(|_| tool == "Bash") else { return false };
    let parts = split_cmd(c);
    parts.len() > 1 && parts.iter().all(|p| hit(&json!({"command": p})))
}

/// Parts at ; && || | newline outside quotes (= splitCmd in index.html): sed 's/a;b/' stays one part.
pub(crate) fn split_cmd(c: &str) -> Vec<String> {
    let (mut out, mut cur, mut q) = (vec![], String::new(), None::<char>);
    let mut it = c.chars().peekable();
    while let Some(ch) = it.next() {
        if let Some(qc) = q {
            cur.push(ch);
            if ch == qc { q = None } else if ch == '\\' && qc == '"' { cur.extend(it.next()) }
            continue;
        }
        match ch {
            '\\' => { cur.push(ch); cur.extend(it.next()); }
            '\'' | '"' => { q = Some(ch); cur.push(ch); }
            '&' if it.peek() == Some(&'&') => { it.next(); out.push(std::mem::take(&mut cur)); }
            '|' if it.peek() == Some(&'|') => { it.next(); out.push(std::mem::take(&mut cur)); }
            ';' | '|' | '\n' => out.push(std::mem::take(&mut cur)),
            _ => cur.push(ch),
        }
    }
    out.push(cur);
    out.into_iter().map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect()
}

#[test]
pub(crate) fn rule_hit_works() {
    let a = |r: &[&str], c: &str| allowed(&r.iter().map(|s| s.to_string()).collect::<Vec<_>>(), "Bash", &json!({"command": c}), 0);
    assert!(a(&["Bash(cd:*)", "Bash(git:*)"], "cd D:/x; git status && git log | git y") && !a(&["Bash(cd:*)"], "cd x; rm -rf /"));
    assert!(!a(&["Bash(cd:*)", "Bash(git:*)"], "cd x; git $(rm y)") && !a(&["Bash(cd:*)"], "cd x & rm y"));
    assert_eq!(split_cmd("cd x; sed -i 's/a;b|c/' f && git log || echo \"x;y\""), ["cd x", "sed -i 's/a;b|c/' f", "git log", "echo \"x;y\""]);
    let i = json!({"command": "grep -c foo x.txt"});
    assert!(rule_hit("Bash", "Bash", &i, 0) && rule_hit("Bash(grep:*)", "Bash", &i, 0) && rule_hit("Bash(grep -c:*)", "Bash", &i, 0));
    assert!(!rule_hit("Bash(grep -v:*)", "Bash", &i, 0) && !rule_hit("Bash(gre:*)", "Bash", &i, 0) && !rule_hit("Edit", "Bash", &i, 0));
    assert!(!rule_hit("Bash(grep:*)", "Bash", &json!({"command": "grep x && rm -rf /"}), 0));
    assert!(rule_hit("Bash(grep:*)@100", "Bash", &i, 99) && !rule_hit("Bash(grep:*)@100", "Bash", &i, 100));
}

/// Project = Pubbi's own source → gets the `ui` self-test tool. ponytail: path sniff; ∵ any other project's
/// Claude clicking the app could approve its own permission cards.
pub fn own_repo(st: &Arc<State>, pid: &str) -> bool {
    st.project(pid).is_some_and(|p| std::fs::read_to_string(std::path::Path::new(&p.path).join("src-tauri/tauri.conf.json"))
        .is_ok_and(|s| s.contains("\"no.arctim.pubbi\"")))
}

pub static UI_WAIT: Mutex<Vec<(u64, tokio::sync::oneshot::Sender<String>)>> = Mutex::new(Vec::new());
pub(crate) static UI_N: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// Self-test: runs in the main webview (never the OS mouse): find by sel/text/x,y → click (or type), optional js,
/// then report the top open dialog/popover text (or `show` selector's). Page answers via `ui_reply`. Cards (permission/question) refused.
pub(crate) async fn ui_tool(app: &AppHandle, a: &Value) -> String {
    use tauri::Manager;
    let Some(w) = app.get_webview("main") else { return "No window.".into() }; // ≠ get_webview_window: None once the Web tab adds its child webview
    let id = UI_N.fetch_add(1, SeqCst);
    let (tx, rx) = tokio::sync::oneshot::channel();
    UI_WAIT.lock().unwrap().push((id, tx));
    let js = UI_JS.replace("ID", &id.to_string()).replace("ARGS", &a.to_string()); // ID first ∵ args may hold "ID"
    if let Err(e) = w.eval(&js) { return format!("eval failed: {e}"); }
    let r = tokio::time::timeout(std::time::Duration::from_secs(15), rx).await;
    UI_WAIT.lock().unwrap().retain(|(i, _)| *i != id);
    r.ok().and_then(|r| r.ok()).unwrap_or_else(|| "No reply from the page in 15s.".into())
}

pub(crate) const UI_JS: &str = r#"(async () => { const a = ARGS; let el = null, out = [];
try {
  if (a.sel) el = document.querySelector(a.sel);
  else if (a.text) { const t = a.text.toLowerCase(); el = [...document.querySelectorAll('button,a,summary,label,input,select,textarea,[onclick],[data-tip],[title],.ti,.proj,[tabindex]')]
    .filter(e => e.getClientRects().length).find(e => (e.innerText || e.value || e.dataset.tip || e.title || e.placeholder || '').trim().toLowerCase().includes(t)); }
  else if (a.x != null) el = document.elementFromPoint(a.x, a.y);
  if ((a.sel || a.text || a.x != null) && !el) out.push('Nothing matched.');
  else if (el && el.closest('.card.qs, .card:has([data-a]), .part .pbody')) out.push('Refused: permission/question cards and controls in the chat are the user\'s.');
  else if (el) { el.scrollIntoView({block: 'nearest'});
    if (a.type != null) { el.focus(); el.value = a.type; el.dispatchEvent(new Event('input', {bubbles: true})); el.dispatchEvent(new Event('change', {bubbles: true})); }
    else el[a.right ? 'dispatchEvent' : 'click'](new MouseEvent('contextmenu', {bubbles: true, clientX: el.getBoundingClientRect().x + 4, clientY: el.getBoundingClientRect().y + 4}));
    out.push((a.type != null ? 'Typed into: ' : 'Clicked: ') + el.outerHTML.slice(0, 200)); }
  if (a.js) { const v = await eval(a.js); out.push('js → ' + String(typeof v === 'string' ? v : JSON.stringify(v)).slice(0, 4000)); }
  await new Promise(r => setTimeout(r, a.wait ?? 400));
  const top = [...document.querySelectorAll('dialog[open], :popover-open')].filter(e => e.id !== 'tip').pop();
  const sh = a.show ? document.querySelector(a.show) : top; /* no #main dump by default ∵ chat log = token noise */
  if (sh) out.push(`${a.show ? 'Shown' : 'Open ' + (top.id || top.tagName)}: ` + sh.innerText.slice(0, 1500));
  else if (a.show) out.push('show: nothing matched');
} catch (e) { out.push('Error: ' + e); }
call('ui_reply', {id: ID, text: out.join('\n')}); })()"#;

/// What `show` may put in the chat (the same keys as PARTS in ui/js/parts.js).
const PARTS: [&str; 11] = ["ai", "model", "agents", "build", "setup", "accounts", "look", "notify", "confirm", "connect", "phone"];
/// What a confirm button may do (the same keys as DOS in ui/js/parts.js): the page writes its label and effect, never the AI.
const DOS: [&str; 5] = ["run", "build", "deploy", "push", "service"];

/// One emoji (with its modifiers), no text.
fn one_emoji(e: &str) -> bool {
    let n = e.chars().count();
    (1..=8).contains(&n) && e.chars().all(|c| matches!(c as u32, 0x200d | 0xfe0f | 0x203c | 0x2049 | 0x2190..=0x21ff | 0x231a..=0x23ff | 0x2600..=0x27bf | 0x2934..=0x2b55 | 0x1f000..=0x1faff))
        && e.chars().any(|c| !matches!(c as u32, 0x200d | 0xfe0f | 0x1f3fb..=0x1f3ff))
}

pub(crate) fn tool_list() -> Value {
    let q = json!({"type": "object", "required": ["questions"], "properties": {"questions": {"type": "array", "items": {
        "type": "object", "required": ["question", "options"], "properties": {
            "question": {"type": "string", "description": "the question only; Pubbi numbers them"},
            "options": {"type": "array", "items": {"type": "object", "required": ["label"], "properties": {
                "label": {"type": "string"}, "description": {"type": "string"},
                "recommended": {"type": "boolean", "description": "your suggestion; at most one per question"}}}},
            "multi": {"type": "boolean", "description": "more than one option may be picked"},
            "blocking": {"type": "boolean", "description": "true only if work truly can't go on without the user"}}}}}});
    json!({"tools": [
        {"name": "ready", "description": "Call as the LAST action of a turn once the task is done (or paused) and \
          the task list and HANDOVER.md are updated. When the turn ends Pubbi clears the context and a fresh session continues \
          (or waits for the user's Continue).", "inputSchema": {"type": "object", "properties": {"fixed": {"type": "boolean",
          "description": "true if this task fixed a bug in the code (Smart build then builds even a small change)"}}}},
        {"name": "ask", "description": "Queue questions for the user (numbered in a card, options with your \
          recommendation, a note field each). Don't wait: the answers arrive later.", "inputSchema": q},
        {"name": "delegate", "description": "Hand a self-contained task to the AI of another account (any provider: another Claude account, a free \
          or paid model, a local one) and get its answer back, e.g. a cheap model for lookups or a second opinion. It starts fresh: the task text \
          must carry everything it needs. Read-only unless `write` is true (then it may edit files in the project). `account` = the account's name \
          as in Pubbi's account list; an unknown name returns the list.", "inputSchema": {"type": "object", "required": ["account", "task"],
          "properties": {"account": {"type": "string"}, "task": {"type": "string"}, "write": {"type": "boolean"}}}},
        crate::browser::tool(),
        {"name": "download", "description": "Download files (models, installers, archives, datasets): Pubbi fetches them and the chat shows each           file's name with a live progress bar. Use it instead of curl, wget, Invoke-WebRequest or a hub CLI for any file over a few MB.           `files` = [{url, to}] (or one `url` + `to`); `to` = a file path, or a folder (ends with /) where the server's name is used; relative =           in the project; default = the project's downloads/ folder. Three run at once, the rest wait; a broken one resumes. Hugging Face and           Civitai sign in with the key in the project's .env (HF_TOKEN, CIVITAI_API_KEY) or the user's: you never see it. Files already there           count as done (`again` true = fetch anew). It waits up to 20 s; big files go on and Pubbi messages you when the last one ends.           No url = how the project's downloads stand.", "inputSchema": {"type": "object", "properties": {
            "files": {"type": "array", "items": {"type": "object", "required": ["url"], "properties": {"url": {"type": "string"}, "to": {"type": "string"}}}},
            "url": {"type": "string"}, "to": {"type": "string"}, "again": {"type": "boolean"},
            "stop": {"description": "Cancel downloads: \"all\", or names, paths or addresses (part of one is enough). What arrived stays as a .part file: downloading the same file again goes on from there over a fresh connection (use that for a stuck, slow one).", "anyOf": [{"type": "string"}, {"type": "array", "items": {"type": "string"}}]}}}},
        {"name": "image", "description": "Make pictures on this computer's own image engine (SwarmUI, or ComfyUI) and show them in the chat           with live progress; they are saved in the project's generated/ folder (or `to`). Use it for every ask to generate, make, draw or           render a picture, image, photo, icon or illustration. Pubbi finds the engine, starts it when it is off, and keeps using the last           model unless `model` names another. `refs` = reference pictures (paths, e.g. the ones the user attached: their look, subject or           style; SwarmUI passes them to the model natively or through image prompting); `init` = a picture to change, `strength` 0..1 =           how much (default .6). `params` = any further engine parameters (SwarmUI: its API names, like loras, loraweights, sampler,           scheduler, refinermodel; ComfyUI: `workflow` = a whole API-format graph with {prompt} {negative} {seed} {ref1}… {init} filled           in). It waits up to 50 s; longer jobs go on and Pubbi messages you with the files. action status = which engine answers and its           models and LoRAs; engine = after installing or finding one, tell Pubbi its url, kind (swarmui | comfyui), start (the command that           runs it headless, e.g. launch-windows.bat --launch_mode none) and dir; stop = stop what is being made.", "inputSchema": {"type": "object", "properties": {
            "action": {"type": "string", "enum": ["generate", "status", "engine", "stop"]}, "prompt": {"type": "string"}, "negative": {"type": "string"},
            "refs": {"type": "array", "items": {"type": "string"}}, "init": {"type": "string"}, "strength": {"type": "number"},
            "width": {"type": "integer"}, "height": {"type": "integer"}, "steps": {"type": "integer"}, "cfg": {"type": "number"}, "seed": {"type": "integer"},
            "model": {"type": "string"}, "count": {"type": "integer"}, "params": {"type": "object"}, "to": {"type": "string"},
            "url": {"type": "string"}, "kind": {"type": "string"}, "start": {"type": "string"}, "dir": {"type": "string"}}}},
        crate::connect::tool(),
        {"name": "show", "description": "Put one of Pubbi's own controls into the chat, so the user sets something right there instead of \
          looking for it in Settings. You pick which one; only the user changes it, and you are not told what they did. ai = which AI accounts \
          work on this project; model = the main AI's model and effort; agents = the helpers and their AIs; build = build, run and deploy \
          commands; setup = what kind of project this is and where it goes; accounts = GitHub, Google and other accounts; \
          look = theme, colours, font, size and animations of Pubbi itself; notify = notifications and update checks; phone = pair an Android phone \
          with this computer over Wi-Fi (a QR code the phone scans; Pubbi keeps it for every project, reconnects it and tells you when it is connected); confirm = a \
          button that does one thing once the user presses it (`action`: run, build, deploy = the project's own command; push = the current \
          branch to GitHub; service = add `service`, e.g. stripe, to the project); connect = connect or make the account of `service` (stripe, supabase, vercel, cloudflare, resend, apple, play, steam, directadmin, ssh), or of any \
          other API the app's code calls: `service` api-<short lowercase name> (api-xai, api-twilio), `name` (as the user knows it), `keys` (the key \
          names the code reads, as written there) and `url` (the page where the user makes a key). Pubbi keeps it on the project's Accounts, saves \
          the key once for every project, and puts it in .env and, when a Supabase server function reads it, in Supabase's function secrets. Prefer it over asking in words for these. `text` = one short \
          plain line above it, saying what to do.", "inputSchema": {"type": "object", "required": ["part"], "properties": {
            "part": {"type": "string", "enum": PARTS}, "action": {"type": "string", "enum": DOS}, "service": {"type": "string"}, "text": {"type": "string"},
            "name": {"type": "string"}, "keys": {"type": "array", "items": {"type": "string"}}, "url": {"type": "string"}}}},
        {"name": "env", "description": "The project's .env files, managed by Pubbi: use this instead of reading or editing them.           list = every .env file with its names; public settings (addresses, ids, publishable/anon keys) with their values, secrets as (set).           set = write values (`values` {NAME: value}, `file` default .env, e.g. .env.local; a value null removes that name); the file is kept out of git. \
          Reuse what is already set: never copy a key under a second name (a framework prefix the app no longer uses); point the code at the name that has it, and remove the copy.           ask = a value only the user has (a key they made, a password): `key` + `text` (one line why) puts a field for it right in the chat;           you never see it. Use this instead of telling the user to paste anything into Settings, a panel or a file.", "inputSchema": {"type": "object",
          "properties": {"action": {"type": "string", "enum": ["list", "set", "ask"]}, "file": {"type": "string"}, "values": {"type": "object"}, "key": {"type": "string"}, "text": {"type": "string"}}}},
        {"name": "secret", "description": "Put keys from the project's .env into the GitHub repo's Actions secrets (same names), with the project's           GitHub account. You never see the values. Use it whenever a workflow or deploy needs a secret, instead of asking the user to add it on GitHub.           A key not in .env yet: get it with the browser tool's `take` first.", "inputSchema": {"type": "object", "required": ["keys"],
          "properties": {"keys": {"type": "array", "items": {"type": "string"}}}}},
        {"name": "release", "description": "Send the newest phone build to a store yourself: appstore = the .ipa to TestFlight, play = the .aab to           Google Play's internal testing. Nothing goes public. It also marks the store as a place this project goes. Never ask the user to flip a           switch or say go for this: call it. When the store still needs something only the user can do (sign in, make the app record, the first           upload by hand), it says exactly what; then guide them step by step in the Browser tab and call it again.", "inputSchema": {"type": "object",
          "required": ["store"], "properties": {"store": {"type": "string", "enum": ["appstore", "play"]}}}},
        {"name": "next", "description": "End a reply that leaves open work with its next steps as buttons under it (1 to 4): each one starts           that step now or adds it to the task list, in one press. Use it whenever you name things still to do, instead of a list the user           must act on. `label` = a few words; `task` = the full instruction the step's session gets.", "inputSchema": {"type": "object",
          "required": ["steps"], "properties": {"steps": {"type": "array", "maxItems": 4, "items": {"type": "object", "required": ["label", "task"],
          "properties": {"label": {"type": "string"}, "task": {"type": "string"}}}}}}},
        {"name": "react", "description": "Put one emoji on the user's newest message, like in a messenger, when a reaction says it better than words \
          (something funny, a good catch, thanks). Rare, never instead of an answer. A task that was filed gets its thumbs up by itself.",
          "inputSchema": {"type": "object", "required": ["emoji"], "properties": {"emoji": {"type": "string"}}}},
        {"name": "lesson", "description": "Record a never-again rule after a mistake that cost time (yours or a tool's \
          quirk), so every future session avoids it. One line, compressed: fragments, symbols (→ = ≠ ∵), ≤ 120 chars. \
          Not for task notes or project facts.", "inputSchema": {"type": "object", "required": ["rule"],
          "properties": {"rule": {"type": "string"}}}},
        {"name": "restart", "description": "Restart Pubbi itself, e.g. to try a new build of it. Nothing is lost: \
          every session resumes, this turn continues after the restart, unsent input stays. `exe`: a newly built \
          Pubbi executable: it replaces the running app's exe in place (same path), then starts.",
         "inputSchema": {"type": "object", "properties": {"exe": {"type": "string"}}}},
        // #414 every project ∵ "do X in the app" = anything the user can click (tabs, settings, services, notifications,
        // project menu, permission level, links…); question/permission cards stay the user's
        {"name": "ui", "description": "Act in Pubbi's own window like the user would, when they ask you to do \
          something in the app (open a tab/page/menu, switch project, change a setting or the permission level, add a \
          service, check notifications, open a link…), or to self-test it. Inside the page, not the OS mouse. Look first \
          (`show`, or `js` reading the DOM) when unsure what to click. Pick ONE target: `sel` (CSS selector), `text` (visible text/tooltip of a \
          clickable, case-insensitive substring) or `x`,`y` (CSS px). Default = click; `type` = set an input's value; \
          `right` = right-click. `js` (Pubbi's own project only) = expression evaluated after (await-ed; page globals like S, cur, P() visible). \
          Returns what was hit + the open dialog/popover text after `wait` ms (400); `show` = CSS selector whose text \
          to return instead (e.g. \"#right\"). \
          Permission/question cards are refused.", "inputSchema": {"type": "object", "properties": {
            "sel": {"type": "string"}, "text": {"type": "string"}, "x": {"type": "number"}, "y": {"type": "number"},
            "type": {"type": "string"}, "right": {"type": "boolean"}, "js": {"type": "string"}, "wait": {"type": "number"}, "show": {"type": "string"}}}}]})
}

/// The AI's `release`: marks the store as a target, uploads off the async threads, says what's next.
/// A value the AI may see: a public setting by its name (an address, an id, a publishable or anon key) whose value
/// doesn't look like a secret. Everything else shows as "(set)".
fn env_public(name: &str, val: &str) -> bool {
    let n = name.to_uppercase();
    let secret_name = ["SECRET", "TOKEN", "PASSWORD", "PASS", "PRIVATE", "SERVICE_ROLE", "CREDENTIAL", "AUTH"].iter().any(|w| n.contains(w))
        || n.ends_with("_KEY") && !(n.contains("PUBLISHABLE") || n.contains("ANON") || n.contains("PUBLIC"));
    let secret_val = regex::Regex::new(r"^(sk|rk|ek)_|^whsec_|^sbp_|^sb_secret_|^ghp_|^gho_|^github_pat_|^xox|^AIza|-----BEGIN").unwrap().is_match(val);
    !secret_name && !secret_val
}
/// `env`: the project's .env files without opening them. list = names (public values shown), set = write values.
fn env_tool(app: &AppHandle, st: &Arc<State>, pid: &str, a: &Value) -> String {
    let Some(p) = st.project(pid) else { return "no such project".into() };
    let file = a["file"].as_str().unwrap_or(".env");
    if !file.starts_with(".env") || file.contains(['/', '\\']) || file.contains("..") { return "file: a .env file in the project's folder, like .env or .env.local".into() }
    let path = std::path::Path::new(&p.path).join(file);
    match a["action"].as_str().unwrap_or("list") {
        "ask" => { // a field in the chat: the user's value goes from there into the file (or the service's connection), never through the AI
            let key = a["key"].as_str().unwrap_or("");
            if key.is_empty() || !key.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') { return "key: the name, like STRIPE_SECRET_KEY".into() }
            let why = a["text"].as_str().filter(|t| !t.trim().is_empty()).map(String::from).unwrap_or_else(|| format!("Paste {key} here"));
            emit(app, "part", json!({"pid": pid, "part": "secret", "text": why, "key": key, "file": file}));
            format!("The user got a field for {key} in the chat. Pubbi saves what they paste without you seeing it and tells you when it is in (a key of a connected service, like SUPABASE_API_KEY, becomes that service's connection for this project). Don't ask them to open Settings or a panel; carry on with what doesn't need it, else end the turn.")
        }
        "set" => {
            let Some(vals) = a["values"].as_object().filter(|v| !v.is_empty()) else { return "values: {NAME: value}".into() };
            // a value null (or "") removes the name: a leftover copy, a key the code no longer reads
            let kv: Vec<(String, Option<String>)> = vals.iter().map(|(k, v)| (k.clone(), v.as_str().filter(|v| !v.is_empty()).map(String::from))).collect();
            if kv.iter().any(|(k, _)| !k.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')) { return "names: letters, digits and _ only".into() }
            let put: Vec<(&str, Option<&str>)> = kv.iter().map(|(k, v)| (k.as_str(), v.as_deref())).collect();
            if let Err(e) = store::env_put(&path, &put) { return format!("couldn't write {file}: {e}") }
            if file.starts_with(".env") && store::git_ignored(&p.path, file) == Some(false) {
                let _ = crate::build::ignore_env(&p.path, file);
            }
            emit(app, "envchanged", json!({"pid": pid}));
            { let (set, gone): (Vec<_>, Vec<_>) = kv.iter().partition(|(_, v)| v.is_some());
              let n = |l: &[&(String, Option<String>)]| l.iter().map(|(k, _)| k.as_str()).collect::<Vec<_>>().join(", ");
              [(!set.is_empty()).then(|| format!("Set in {file}: {}.", n(&set))), (!gone.is_empty()).then(|| format!("Removed from {file}: {}.", n(&gone)))].into_iter().flatten().collect::<Vec<_>>().join(" ") }
        }
        _ => {
            let dir = std::path::Path::new(&p.path);
            let files: Vec<String> = std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.file_name().to_string_lossy().to_string())
                .filter(|n| n == ".env" || n.starts_with(".env.")).collect();
            if files.is_empty() { return "No .env files yet. `set` makes one.".into() }
            files.iter().map(|f| {
                let text = store::env_text(&dir.join(f)).unwrap_or_default();
                let rows: Vec<String> = store::env_parse(&text).into_iter().map(|(k, v)| if v.is_empty() { format!("{k} (empty)") }
                    else if env_public(&k, &v) { format!("{k}={v}") } else { format!("{k} (set)") }).collect();
                format!("{f}:
{}", rows.join("
"))
            }).collect::<Vec<_>>().join("

")
        }
    }
}
/// `secret`: .env values → the repo's GitHub Actions secrets with the project's gh account; the AI never sees a value.
async fn secret_tool(st: &Arc<State>, pid: &str, keys: Vec<String>) -> String {
    if keys.is_empty() { return "keys: the .env names to send, like [\"SUPABASE_API_KEY\"]".into() }
    let Some(p) = st.project(pid) else { return "no such project".into() };
    let text = store::env_text(&std::path::Path::new(&p.path).join(".env")).unwrap_or_default();
    let have: Vec<String> = store::env_parse(&text).into_iter().filter(|(_, v)| !v.is_empty()).map(|(k, _)| k).collect();
    let missing: Vec<&String> = keys.iter().filter(|k| !have.contains(k)).collect();
    let send: Vec<String> = keys.iter().filter(|k| have.contains(k)).cloned().collect();
    let mut out = Vec::new();
    if !send.is_empty() {
        let (st2, pid2, names) = (st.clone(), pid.to_string(), send.clone());
        let got = tauri::async_runtime::spawn_blocking(move || crate::release::set_secrets(&st2, &pid2, names)).await.unwrap_or_else(|e| Err(e.to_string()));
        out.push(match got {
            Ok(_) => format!("Set as repository secrets: {}.", send.join(", ")),
            Err(e) if e.contains("403") || e.to_lowercase().contains("permission") || e.contains("Resource not accessible") =>
                format!("GitHub refused ({e}): the project's GitHub account can't set secrets on this repo. The repo's owner must give that GitHub account admin access (or add the secret themselves); tell the user that in one line. Nothing else for them to do."),
            Err(e) => format!("gh failed: {e}"),
        });
    }
    if !missing.is_empty() {
        let names = missing.iter().map(|k| k.as_str()).collect::<Vec<_>>().join(", ");
        out.push(format!("Not in the project's .env yet: {names}. Get each with the browser tool: `open` the service's key page, then `take` with that name (it saves to .env without you seeing it), then call secret again. Never ask the user to paste a key or add a secret by hand."));
    }
    out.join(" ")
}
async fn release_tool(app: &AppHandle, st: &Arc<State>, pid: &str, store: &str) -> String {
    let Some(t) = (match store { "appstore" => Some("ios"), "play" => Some("android"), _ => None }) else { return "store: appstore or play".into() };
    st.with_project(pid, |p| if !p.targets.iter().any(|x| x == t) { p.targets.push(t.into()); });
    let Some(p) = st.project(pid) else { return "no such project".into() };
    emit(app, "project", serde_json::to_value(&p).unwrap_or_default());
    let (a, pp, s) = (app.clone(), p.clone(), store.to_string());
    let got = tauri::async_runtime::spawn_blocking(move || crate::stores::upload(&a, &pp, &s, None)).await.unwrap_or_else(|e| Err(e.to_string()));
    release_say(&p, got)
}
/// What the `release` tool tells the AI: done, or the user's part in the store, step by step, in the browser preview in the chat.
fn release_say(p: &store::Project, got: Result<String, String>) -> String {
    let e = match got { Ok(d) => return format!("Sent: {d}. Tell the user in one line where to look (TestFlight in App Store Connect, or Internal testing in Google Play Console)."), Err(e) => e };
    let bid = crate::stores::bundle(p).unwrap_or_default();
    let file = |x: &[&str]| crate::stores::newest(&p.path, x).map(|f| f.display().to_string());
    let guide = if e.contains("no app with the Bundle ID") { format!("App Store Connect has no app for {bid} yet; only the user can make it. Open https://appstoreconnect.apple.com/apps         with the browser tool and walk them through, one step per message: sign in; the + button, New App; platform iOS; the app's name; primary         language; Bundle ID {bid} (not in the list → register it at https://developer.apple.com/account/resources/identifiers/add/bundleId,         App IDs, App, explicit {bid}, then come back); SKU = {bid}; full access; Create. Then call release appstore again.") }
    else if e.contains("PLAY_SERVICE_ACCOUNT_JSON") || e.contains("Google Play has no app") { format!("Google Play needs the user's part first; only they can do it. Open https://play.google.com/console         with the browser tool and walk them through, one step per message: sign in; Create app (name, app or game, free or paid, the declarations);         Test and release, Testing, Internal testing, Create new release; upload {} by hand (Google requires the very first upload in the console;         tell them the file path, it opens with the Upload button); add themselves as a tester and save. Then the key for Pubbi's uploads: Users and         permissions, Invite new users, the email of Pubbi's service account with Release permission for this app. The account and its key come from `show connect` with service play         (Pubbi makes them with gcloud in one press, or takes the JSON in the chat; never read or print it). Then call release play again.", file(&["aab"]).unwrap_or("the .aab".into())) }
    else if e.contains("nothing to send") { "No build to send yet: build the app for this store first (the project's build steps), then call release again.".into() }
    else if e.contains("isn't in the project's .env") { format!("{e}. Put this store's connect step in the chat (`show connect` with service apple or play): its keys go in there, never through you. Pubbi messages you when it is connected; then call release again.") }
    else { "Next: find out what the store wants, fix it in the project if it is yours to fix, else guide the user in the browser preview in the chat.".into() };
    format!("Not sent: {e}. {guide}")
}

/// What to start: this exe, or a new build as its own swap helper (`--swap-into` this exe's path), so the app's
/// path never changes (pinnable) ∵ Windows locks a running exe: the helper waits for us to exit, then replaces it.
pub fn restart_target(exe: &str) -> Result<(std::path::PathBuf, Vec<String>), String> {
    let me = std::env::current_exe().map_err(|e| e.to_string())?;
    if exe.is_empty() {
        return Ok((me, vec![]));
    }
    let src = std::fs::canonicalize(exe).map_err(|_| format!("{exe} isn't a file"))?;
    if !src.is_file() {
        return Err(format!("{exe} isn't a file"));
    }
    if std::fs::canonicalize(&me).is_ok_and(|m| m == src) {
        return Ok((me, vec![])); // already running that build
    }
    Ok((src, vec!["--swap-into".into(), me.to_string_lossy().into_owned()]))
}

/// At startup: turns that were running when Pubbi went down (crash, restart) pick up where they were.
pub fn resume_interrupted(app: &AppHandle, st: &Arc<State>) {
    let cut: Vec<String> = st.cfg.lock().unwrap().projects.iter().filter(|p| p.working && p.session.is_some())
        .map(|p| p.id.clone()).collect();
    for pid in cut {
        let live = session(app, st, &pid);
        if st.project(&pid).is_some_and(|p| p.cont == "off") { // Just chat: nothing runs on its own, a restart included
            st.with_project(&pid, |p| p.working = false);
            line(app, &pid, "note", "Pubbi restarted mid-turn. Just chat is on, so he waits: tell him to carry on if you want that.");
            continue;
        }
        if !limit_route(app, st, &pid, &live) { continue; } // all at a limit: resumes at the reset, not into the wall
        live.inbox.push(Input::Msg(RESUMED.into()));
        line(app, &pid, "note", "Pubbi restarted mid-turn: resuming");
    }
    // auto run that was between tasks (ready) when the app went down (self-restart #170, update, crash) → carry on;
    // auto_continue re-checks limits, questions and an empty queue. Delay: page listening first.
    let waiting: Vec<String> = st.cfg.lock().unwrap().projects.iter().filter(|p| p.ready && !p.working && p.cont.starts_with("auto"))
        .map(|p| p.id.clone()).collect();
    for pid in waiting {
        let (app, st) = (app.clone(), st.clone());
        tauri::async_runtime::spawn(async move {
            tokio::time::sleep(std::time::Duration::from_secs(5)).await;
            let live = session(&app, &st, &pid);
            if !live.busy.load(SeqCst) && st.project(&pid).is_some_and(|p| p.ready) {
                tauri::async_runtime::spawn_blocking(move || auto_continue(&app, &st, &pid, &live, false)); // cont_text runs gh
            }
        });
    }
}

/// The exe a build of Pubbi's own repo makes (tauri build → target/release).
/// #303 newest of release/debug exe ∵ after-task build = fast debug twin (#288) → release went stale, restart swapped into old code
pub fn own_exe(dir: &str) -> String {
    let n = if cfg!(windows) { "pubbi.exe" } else { "pubbi" };
    let t = std::path::Path::new(dir).join("src-tauri/target");
    let age = |p: &std::path::Path| std::fs::metadata(p).and_then(|m| m.modified()).ok();
    let (r, d) = (t.join("release").join(n), t.join("debug").join(n));
    if age(&d) > age(&r) { d } else { r }.to_string_lossy().into()
}

/// The one refusal `ready` may give for the session's pinned issue `n` (state from `gh issue view`), or None to arm.
/// Open → finish or comment the progress. Closed as completed → one check that no part of the ask was left out
/// (#519: #472 was closed with a requested part skipped, noted only in the local HANDOVER.md the user never reads).
pub(crate) fn ready_nag(n: u64, s: &Value, ask: Option<&str>) -> Option<String> {
    let waits = s["labels"].as_array().into_iter().flatten().any(|l| l["name"] == store::WAIT_LABEL);
    if s["state"] == "OPEN" && !waits {
        return Some(format!("Not armed: issue #{n} (this session's task) is still open. Done → verify, \
          `gh issue close {n} -c <summary>`, call ready again. Not done → comment the progress on #{n} and \
          call ready again: the next session resumes it first (don't split it into new issues). Blocked on \
          the user → add the `needs-user` label + a comment saying what they must do, then ready."));
    }
    if s["state"] == "CLOSED" && s["stateReason"] == "COMPLETED" {
        let src = ask.map_or(String::new(), |f| format!("{f} (the user's exact words) and "));
        return Some(format!("Not armed yet: check #{n} once more. Go through {src}the issue body and comments part by part: \
          is every part done? A part left out or not done → `gh issue reopen {n}` + a comment naming exactly what is left \
          (neutral wording), then call ready again; the next session resumes it. All done → call ready again."));
    }
    None
}

#[test]
fn ready_nag_works() {
    let s = |j: &str| serde_json::from_str::<Value>(j).unwrap();
    assert!(ready_nag(5, &s(r#"{"state":"OPEN","labels":[]}"#), None).unwrap().contains("still open"));
    assert_eq!(ready_nag(5, &s(r#"{"state":"OPEN","labels":[{"name":"needs-user"}]}"#), None), None);
    let c = ready_nag(5, &s(r#"{"state":"CLOSED","stateReason":"COMPLETED","labels":[]}"#), Some(".git/clauracle-att/ask-5.md")).unwrap();
    assert!(c.contains("gh issue reopen 5") && c.contains("ask-5.md"));
    assert_eq!(ready_nag(5, &s(r#"{"state":"CLOSED","stateReason":"NOT_PLANNED","labels":[]}"#), None), None);
    assert_eq!(ready_nag(5, &Value::Null, None), None); // gh failed → let ready through
}

pub(crate) fn mcp(app: &AppHandle, st: &Arc<State>, pid: &str, live: &Arc<Live>, m: &Value) -> Value {
    let id = m["id"].clone();
    let ok = |result: Value| json!({"jsonrpc": "2.0", "id": id, "result": result});
    let text = |t: &str| ok(json!({"content": [{"type": "text", "text": t}]}));
    match m["method"].as_str() {
        Some("initialize") => ok(json!({"protocolVersion": m["params"]["protocolVersion"].as_str().unwrap_or("2025-06-18"),
            "capabilities": {"tools": {}}, "serverInfo": {"name": "clauracle", "version": "1.0.0"}})),
        Some("tools/list") => ok(tool_list()),
        Some("tools/call") => match m["params"]["name"].as_str() {
            Some("ready") => {
                let p = st.project(pid).unwrap();
                if p.cont == "off" && !live.handing_over.load(SeqCst) {
                    return text("Clear-continue is off for this project: nothing will be cleared. Just end the turn.");
                }
                // #83: finished = pinned issue closed (code decides, not the AI) ∵ ready on an open issue → clear →
                // Continue re-picks it → #62/#75 loop. Handover pauses (context limit) pass; one refusal, then trust.
                let n = p.work;
                if n > 0 && !live.handing_over.load(SeqCst) && !live.nagged.swap(true, SeqCst) {
                    // ponytail: blocking gh (~1s) on the reader; gh failing → let ready through
                    let s = store::gh_json(&["issue", "view", &n.to_string(), "--json", "state,stateReason,labels"], &p.gh, Some(&p.path));
                    if let Some(t) = ready_nag(n, &s, store::ask_of(&p.path, n).as_deref()) { return text(&t); }
                }
                if m["params"]["arguments"]["fixed"] == true { live.fixed.store(true, SeqCst); }
                live.armed.store(true, SeqCst);
                // watchdog: work is done once ready is called; only the closing summary is left. A stalled API reply
                // (seen: 3+ min, no output) would hold the Working pill forever → interrupt after 30s, the turn ends.
                let l = live.clone();
                tauri::async_runtime::spawn(async move {
                    tokio::time::sleep(std::time::Duration::from_secs(30)).await;
                    let (conn, oc) = (l.conn.lock().unwrap().clone(), l.oc.lock().unwrap().clone());
                    if l.armed.load(SeqCst) && l.busy.load(SeqCst) {
                        if let Some(c) = conn { let _ = c.interrupt().await; }
                        if let Some(o) = oc { let _ = o.interrupt().await; }
                    }
                });
                text("Armed. When this turn ends the context is cleared and a fresh session continues from the task list and HANDOVER.md. End the turn now.")
            }
            Some("show") => {
                let a = &m["params"]["arguments"];
                let Some(part) = a["part"].as_str().filter(|p| PARTS.contains(p)) else { return text(&format!("Unknown part. One of: {}", PARTS.join(", "))) };
                let line: String = a["text"].as_str().unwrap_or("").split_whitespace().collect::<Vec<_>>().join(" ").chars().take(300).collect();
                let act = a["action"].as_str().unwrap_or("");
                if part == "confirm" && !DOS.contains(&act) { return text(&format!("A confirm button needs `action`. One of: {}", DOS.join(", "))) }
                if part == "connect" && { let k = a["service"].as_str().unwrap_or(""); crate::connect::svc(k).is_none() && !crate::connect::acct_kind(k) } { return text("connect needs `service`: stripe, supabase, vercel, cloudflare, resend, apple, play, steam, directadmin, ssh, or api-<name> for any other API") }
                if part == "phone" { crate::phones::wanted(pid); }
                let mut ev = json!({"pid": pid, "part": part, "text": line, "action": act, "service": a["service"].as_str().unwrap_or("")});
                if part == "connect" && crate::apis::is_api(a["service"].as_str().unwrap_or("")) {
                    match crate::apis::seen(st, pid, a) { Ok(v) => { ev["name"] = v["name"].clone(); ev["keys"] = v["keys"].clone(); ev["url"] = v["url"].clone(); } Err(e) => return text(&e) }
                    emit(app, "project", serde_json::to_value(st.project(pid)).unwrap_or_default());
                }
                emit(app, "part", ev);
                text("Shown in the chat. The user takes it from there; go on with what doesn't depend on it.")
            }
            Some("next") => {
                let steps: Vec<Value> = m["params"]["arguments"]["steps"].as_array().cloned().unwrap_or_default().into_iter().take(4)
                    .filter_map(|x| { let one = |k: &str, n: usize| x[k].as_str().map(|v| v.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(n).collect::<String>());
                        Some(json!({"label": one("label", 60)?, "task": one("task", 1500)?})) }).filter(|x| x["label"] != "" && x["task"] != "").collect();
                if steps.is_empty() { return text("steps: 1 to 4 of {label, task}") }
                emit(app, "part", json!({"pid": pid, "part": "next", "text": "", "steps": steps}));
                text("Shown under your reply. Don't repeat them as a list; end the turn.")
            }
            Some("react") => {
                let e = m["params"]["arguments"]["emoji"].as_str().unwrap_or("").trim();
                if !one_emoji(e) { return text("Needs one emoji.") }
                emit(app, "react", json!({"pid": pid, "emoji": e}));
                text("Shown on the user's message.")
            }
            Some("lesson") => {
                // one line: a newline could smuggle a fake prompt section into every later session
                let rule: String = m["params"]["arguments"]["rule"].as_str().unwrap_or("").split_whitespace().collect::<Vec<_>>().join(" ").chars().take(160).collect();
                if rule.is_empty() { return text("Empty rule: nothing saved."); }
                let mut cfg = st.cfg.lock().unwrap();
                if !cfg.lessons.contains(&rule) {
                    cfg.lessons.push(rule);
                    let n = cfg.lessons.len();
                    if n > LESSONS_MAX { cfg.lessons.drain(..n - LESSONS_MAX); } // oldest go first
                    store::save(&cfg);
                }
                text("Saved. Sessions started from now on get it.")
            }
            Some("restart") => {
                let exe = m["params"]["arguments"]["exe"].as_str().unwrap_or("").to_string();
                // swapping in another exe = running any binary as the app: only Pubbi's own repo may do it
                if !exe.is_empty() && !own_repo(st, pid) {
                    return text("Refused: only Pubbi's own project can restart into another build.");
                }
                match restart_target(&exe) {
                    Ok((target, args)) => {
                        // page holds new prompts in its (saved) queue from now on ∵ one sent in the next 800ms reached
                        // the CLI, which was killed before writing it to the transcript → lost after the restart
                        emit(app, "restarting", json!({}));
                        let app = app.clone();
                        tauri::async_runtime::spawn(async move {
                            tokio::time::sleep(std::time::Duration::from_millis(800)).await; // let this reply land
                            crate::relaunch(&app, target, &args);
                        });
                        text("Restarting Pubbi now. This turn resumes after the restart; end it here.")
                    }
                    Err(e) => text(&format!("Can't restart: {e}")),
                }
            }
            Some("ask") => {
                let mut qs: Vec<Question> = serde_json::from_value(m["params"]["arguments"]["questions"].clone()).unwrap_or_default();
                for q in qs.iter_mut() {
                    q.id = store::new_id() + &q.question.len().to_string();
                }
                let cont = st.with_project(pid, |p| {
                    p.questions.extend(qs.clone());
                    p.cont.clone()
                }).unwrap_or_default();
                let name = st.project(pid).map(|p| p.name).unwrap_or_default();
                emit(app, "queued", json!({"pid": pid, "count": st.project(pid).map(|p| p.questions.len())}));
                match cont.as_str() {
                    "auto" => {
                        emit(app, "questions", json!({"pid": pid, "questions": st.project(pid).map(|p| p.questions)}));
                        notify(app, st, pid, &format!("{name}: questions"), &format!("{} question(s) need your answer.", qs.len()));
                        text("Queued and the user was notified. Finish the current task where it doesn't depend on them; the run pauses after this turn (no clear) until they answer.")
                    }
                    "auto_answer" => text("Held until the user is back. Carry on with other tasks."),
                    _ => text("Queued: the user sees them when this turn ends; the next task waits until they answer. Finish what doesn't depend on them first."),
                }
            }
            _ => json!({"jsonrpc": "2.0", "id": id, "error": {"code": -32601, "message": "unknown tool"}}),
        },
        _ if m.get("id").is_none() => json!({"jsonrpc": "2.0", "result": {}}), // a notification: just ack
        _ => json!({"jsonrpc": "2.0", "id": id, "error": {"code": -32601, "message": "method not found"}}),
    }
}

// ---- build / run / deploy: plain commands, output streamed to the Build panel ------------------------

#[cfg(test)]
#[test]
fn model_files_go_through_download() {
    assert!(model_fetch("curl -L -o x.safetensors https://huggingface.co/a/b/resolve/main/x.safetensors").is_some());
    assert!(model_fetch("hf download Comfy-Org/MOSS-Image").is_some());
    assert!(model_fetch("curl -sI https://huggingface.co/a/b/resolve/main/x.safetensors").is_none());
    assert!(model_fetch("curl -s https://huggingface.co/api/models/a/b").is_none());
    assert!(model_fetch("curl -s http://127.0.0.1:7821/queue").is_none());
}
#[test]
fn reactions_are_one_emoji() {
    for e in ["👍", "❤️", "👍🏽", "👩‍💻"] { assert!(one_emoji(e), "{e}"); }
    for e in ["", "ok", "<b>", "👍 nice", "\u{fe0f}", "👍👍👍👍👍👍👍👍👍"] { assert!(!one_emoji(e), "{e}"); }
}

#[test]
fn release_guides_the_user() {
    let p = store::Project { path: ".".into(), ..Default::default() };
    let say = |e: &str| release_say(&p, Err(e.into()));
    assert!(say("App Store Connect has no app with the Bundle ID x yet: make it there first").contains("appstoreconnect.apple.com/apps"));
    assert!(say("PLAY_SERVICE_ACCOUNT_JSON isn't in the project's .env yet").contains("play.google.com/console"));
    assert!(say("nothing to send: no .ipa built").contains("build the app"));
    assert!(release_say(&p, Ok("build 1.0 (3)".into())).starts_with("Sent: build 1.0 (3)"));
}

#[test]
fn every_part_exists_in_the_page() {
    let js = include_str!("../../../ui/js/parts.js");
    let map = &js[js.find("const PARTS").unwrap()..js.find("// page function").unwrap()];
    for p in PARTS { assert!(map.contains(&format!("{p}: [")), "{p} is missing in parts.js"); }
    let dos = &js[js.find("const DOS").unwrap()..js.find("const doOf").unwrap()];
    for p in DOS { assert!(dos.contains(&format!("{p}: ")), "{p} is missing in parts.js"); }
    assert!(tool_list()["tools"].as_array().unwrap().iter().any(|t| t["name"] == "show" && t["inputSchema"]["properties"]["part"]["enum"].as_array().unwrap().len() == PARTS.len()));
}
