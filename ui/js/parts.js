// Parts = the app's own controls inside the chat log (entry {kind: 'part', part, text}; the AI's `show` tool asks for one by key).
// They are the project wizard's pages without their heading, so a control exists once. The keys are PARTS in control.rs too.
const PARTS = {ai: ['Which AI works on this project', () => PW_AI()], model: ['Main AI', () => PW_MAIN()], agents: ['Helper agents', () => PW_AGENTS()],
  build: ['Build and run', p => buildRows(p)], // ≠ PW_BUILD: that one asks the AI by itself each time it is drawn
  setup: ['What kind of project this is', () => PW_SETUP()],
  accounts: ['Your other accounts', () => `<div class="idcards">${otherCards()}<button class="btn" onclick="otherAdd(this)">${icon('plus')}GitHub, Google…</button></div>`],
  look: ['How Pubbi looks', () => lookPage()], notify: ['Notifications', () => notifyPage()], phone: ['Pair an Android phone', () => phonePage()],
  confirm: ['Press to confirm', null], connect: ['Connect an account', null], fill: ['Fill in a form', null], judge: ['Is this the right place?', null]}; // drawn by doHtml, conHtml, fillHtml, judgeHtml
// confirm buttons, a fixed list: action → (project, entry) → {ic, label, what: exactly what happens, why: can't be pressed, go: () => promise of the result line}
const stepDo = (k, ic, label, done) => p => { const c = p.build[k]; return {ic, label, cmd: c !== 'clauracle:site', unset: !c, what: c === 'clauracle:site' ? `uploads site/ to ${p.site?.domain || 'the server'}` : c, why: !c ? `No ${k} command is set` : bBusy(p.id) ? 'A build is running' : '',
  go: async () => { if (!await call('run_step', {pid: p.id, step: k})) throw 'failed, see the Build tab'; return done; }}; };
// a held message goes out after all: through send() as if typed, the box keeps what was typed meanwhile
function heldSend(pid, u, t) { if (pid !== cur || editing[cur]) throw 'open its project first'; if (u) unEntry(pid, u); const keep = [$('prompt').value, atts[cur]];
  $('prompt').value = t; atts[cur] = []; send(true); $('prompt').value = keep[0]; atts[cur] = keep[1] || []; grow(); drawAtts(); keepDraft(); }
// rules first (task 5): a message that says the same as an open task is held, the user picks: add it there, or file it as new
const DSTOP = new Set('the a an and or but to of in on for with at by from is are be it this that these those my our your me we you i please can could would should will just also too some any all into out up so then than there here make let get have has do does did now new'.split(' '));
const dWords = t => new Set(t.toLowerCase().replace(/#\d+/g, '').split(/[^a-z0-9]+/).filter(w => w.length > 2 && !DSTOP.has(w)).map(w => w.replace(/(?:ing|ed|es|s)$/, '')).filter(w => w.length > 2));
// the open task it repeats: nearly all of the task's words in the message, and the message mostly those words; null = none
function dupOf(pid, t) { const m = dWords(t); if (m.size < 2) return null;
  const xs = [...issueOn(pid) ? teamTasks(pid).filter(x => x.number && !x.local).map(x => ({n: x.number, title: x.title})) : [], ...(S.queues?.[pid] || []).map(q => ({n: +(q.match(/^GitHub issue #(\d+):/)?.[1] || 0), title: q.replace(/^GitHub issue #\d+:\s*/, '').split('\n')[0]}))];
  let best = null; for (const x of xs) { const w = dWords(x.title); if (w.size < 2) continue; const k = [...w].filter(y => m.has(y)).length, s = Math.min(k / w.size, k / m.size * 1.6);
    if (k >= 2 && k / w.size >= .75 && k / m.size >= .5 && (!best || s > best.s)) best = {...x, s}; }
  return best; }
const DUPNOTE = (x) => `\n\n(Pubbi: the user says this is the same as the task "${x.title}"${x.n ? ` (#${x.n})` : ''}, not a new one: don't file it; add anything new in it to that task.)`;
function dupHold(pid, t, x) { const e = {kind: 'user', text: t, st: 'queue', held: 1}; addEntry(pid, e);
  addEntry(pid, {kind: 'part', part: 'confirm', action: 'dup', n: x.n, title: x.title, said: t, text: 'Is this the same task?'}); toEnd(true); }
const DOS = {dup: (p, e) => { const u = (logs[p.id] || []).findLast(y => y.held && y.text === e.said), name = e.n ? `#${e.n}` : 'that task';
    return {ic: 'check', label: `Add to ${name}`, what: `It sounds like ${name}: ${e.title}`, why: u ? '' : 'Gone',
      go: async () => { const m = {text: e.said + DUPNOTE(e), atts: []}; delete u.held; if (busy[p.id] || RESTARTING) { (queue[p.id] ||= []).push(m); QB.set(m, u); if (p.id === cur) drawQueue(); } else sendNow(p.id, m, u); return `Added to ${name}`; },
      alt: {label: "It's new", go: async () => (heldSend(p.id, u, e.said), 'Sent as a new task')}}; },
  sense: (p, e) => { const u = (logs[p.id] || []).findLast(y => y.held && y.text === e.said), x = SENSE_T.find(y => y[0] === e.to);
    return {ic: 'sliders', label: 'Open it', what: x ? senseName(x) : '', why: u && x ? '' : 'Gone',
      go: async () => { delete u.held; u.st = 'read'; u.rule = true; saveLog(p.id); senseGo(x); return 'Opened'; },
      alt: {label: 'Send to the AI', go: async () => (heldSend(p.id, u, e.said), 'Sent to the AI')}}; },
  theme: (p, e) => { const d = e.theme === 'dark', now = LOOK.theme === e.theme || LOOK.theme === 'system' && matchMedia('(prefers-color-scheme: dark)').matches === d;
    return {ic: 'sliders', label: d ? 'Make it dark' : 'Make it light', what: `The whole app turns ${d ? 'dark' : 'light'}. You can change it back in Settings, under Appearance`, why: now ? `It is ${d ? 'dark' : 'light'} already` : '',
      go: async () => { LOOK.theme = e.theme; try { localStorage.look = JSON.stringify(LOOK); } catch {} applyLook(); bubsDraw(); return d ? 'Dark now' : 'Light now'; }}; },
  run: stepDo('run', 'play', 'Run', 'Started'), build: stepDo('build', 'hammer', 'Build', 'Built'), deploy: stepDo('deploy', 'up', 'Deploy', 'Deployed'),
  push: (p, e) => { const g = DOGIT.get(e); return {ic: 'up', label: 'Push', what: g?.[0] ? `${g[0]} to GitHub${p.gh ? ' as @' + p.gh : ''}${g[1]}` : '', why: !g ? 'Looking…' : !g[0] ? 'No branch to push' : g[2] ? `${g[0]} is already on GitHub` : '',
    go: async () => { const b = await call('git_do', {pid: p.id, action: 'list', arg: ''}); if (b.current !== g[0]) throw 'the branch changed, look again'; await call('git_do', {pid: p.id, action: 'push', arg: ''}); return 'Pushed ' + g[0]; }}; },
  service: (p, e) => { const s = Object.hasOwn(SERVICES, e.service) && SERVICES[e.service]; return {ic: 'plus', label: s ? 'Add ' + s.name : 'Add', what: s ? `${s.note || s.name} on this project, with its setup steps` : '', why: !s ? 'Pubbi has no such service' : svcOf(p).includes(e.service) ? s.name + ' is already on' : '',
    go: async () => { await call('update_project', {pid: p.id, changes: {services: [...new Set([...svcOf(P(p.id)), ...(e.service === 'firebase' ? ['google'] : []), e.service])]}}); await refresh(); if (p.id === cur) drawRight(); return 'Added ' + s.name; }}; }};
const doOf = (e, pid) => P(pid) && Object.hasOwn(DOS, e.action) ? DOS[e.action](P(pid), e) : null;
const DOGIT = new Map(), DOBUSY = new Set(); // entry → [branch, how much] for a push; entries being done now
// connecting a service's account (Rust connect.rs): pid → {kind, step, have} while it runs; account → {agent, live}
const CONNECTS = {stripe: {name: 'Stripe', keys: {STRIPE_PUBLISHABLE_KEY: 'Publishable key', STRIPE_SECRET_KEY: 'Secret key', STRIPE_AGENT_KEY: 'Agent key'}, agent: 'STRIPE_AGENT_KEY', can: 'make products, prices and links'},
  supabase: {name: 'Supabase', keys: {SUPABASE_API_KEY: 'Master API key'}, agent: 'SUPABASE_API_KEY', can: 'make the database and its tables'},
  vercel: {name: 'Vercel', keys: {VERCEL_TOKEN: 'Token'}, agent: 'VERCEL_TOKEN', can: 'put the site online'},
  cloudflare: {name: 'Cloudflare', keys: {CLOUDFLARE_API_TOKEN: 'API token'}, agent: 'CLOUDFLARE_API_TOKEN', can: 'set up DNS and hosting'},
  resend: {name: 'Resend', keys: {RESEND_AGENT_KEY: 'Key for Pubbi'}, agent: 'RESEND_AGENT_KEY', can: 'set up domains and emails'}};
const CON = {}; let CONI = {};
const conAcct = (kind, pid) => (S.devs || []).find(d => d.kind === kind && (P(pid)?.devs || []).includes(d.id));
// services whose own page lets the user approve Pubbi in their normal browser (Rust oauth.rs): no keys to copy for the AI's part
const CONWEB = new Set(['stripe', 'supabase', 'vercel', 'cloudflare']);
const conInfo = (id, c, kind) => { if (!CONI[id]) { CONI[id] = {}; Promise.all([call('svc_agent', {id, kind}), call('svc_live', {id})]).then(([agent, live]) => { CONI[id] = {agent, live}; partsDraw(); }, () => setTimeout(() => delete CONI[id], 5000)); } return CONI[id]; };
const chatConnect = kind => { const a = (P()?.apis || []).find(x => x.kind === kind); closeDlg(); addEntry(cur, {kind: 'part', part: 'connect', service: kind, text: `Connect ${(CONNECTS[kind] || DEVK[kind] || a)?.name || kind} to ${P().name}`, ...a && {name: a.name, keys: a.keys, url: a.url}}); toEnd(true); };
function conHtml(e, pid) { const c = Object.hasOwn(CONNECTS, e.service) && CONNECTS[e.service]; if (!c) return acctHtml(e, pid); if (!P(pid)) return '';
  if (e.did) return doHtml(e, pid);
  const run = CON[pid], btn = (what, ic, label, main) => `<button class="btn${main ? ' primary' : ''}" data-do="${esc(what)}">${icon(ic)}${esc(label)}</button>`;
  if (run) return run.kind !== e.service ? '<small class="dim">Another account is being connected in this project</small>'
    : run.web ? `<div class="row"><span class="spin"></span><b class="grow">${esc(run.step || 'Opening ' + c.name + ' in your browser…')}</b></div><small class="dim">Pubbi waits here until ${c.name} answers. Didn't a tab open? Look for it behind this window.</small><div class="btnrow">${btn('stop', 'x', 'Stop')}</div>`
    : `<div class="row"><span class="spin"></span><b class="grow">${esc(run.step || 'Opening ' + c.name + '…')}</b></div><div class="row" style="flex-wrap:wrap">${Object.entries(c.keys).map(([k, n]) => `<span class="pill dim">${(run.have || []).includes(k) ? icon('check') : ''}${n}</span>`).join('')}</div>
      <div class="btnrow">${Object.keys(c.keys).length > 1 && Object.keys(c.keys).every(k => k === c.agent || (run.have || []).includes(k)) ? btn('skip', 'go', 'Skip the agent key') : ''}${btn('stop', 'x', 'Stop')}</div>`;
  const d = e.other ? null : conAcct(e.service, pid), i = d && conInfo(d.id, c, e.service), all = (S.devs || []).filter(x => x.kind === e.service), web = CONWEB.has(e.service);
  // the browser way first: a yes here opens the service's own page in the user's browser, where they approve Pubbi themselves
  const webAsk = `<div class="btnrow">${btn('web', 'globe', `Yes, open ${c.name} in my browser`, true)}</div>
    <small class="dim">May I open ${c.name} in your browser? You're likely signed in there already: you approve Pubbi on ${c.name}'s own page, nothing is filled in for you. Then the AI can ${c.can}.</small>`;
  if (!d) return `${all.length ? `<div class="btnrow">${all.map((x, n) => btn('use:' + x.id, 'check', 'Use ' + x.name, !n && !web)).join('')}</div>` : ''}${web ? webAsk : ''}
    <div class="btnrow">${btn('in', 'key', web ? 'Use keys instead' : all.length ? `Another ${c.name} account` : `I have a ${c.name} account`, !all.length && !web)}${btn('up', 'plus', `Make a ${c.name} account`)}</div>
    <small class="dim">${web ? 'With keys, ' : ''}I open the page here and point at your steps. Email, password and terms are yours; I take the ${Object.keys(c.keys).length > 1 ? 'test keys' : 'key'} from there and no AI sees ${Object.keys(c.keys).length > 1 ? 'them' : 'it'}. Saved once, for every project.</small>`;
  if (i.agent == null) return skel(40, 'b100');
  if (!i.agent) return web ? webAsk + `<div class="btnrow">${btn('in', 'key', 'Use an agent key instead')}</div>`
    : `<div class="btnrow">${btn('in', 'key', `Let the AI work in ${d.name}`, true)}</div><small class="dim">${Object.keys(c.keys).length > 1 ? 'Its keys are saved. One more, a restricted agent key you make,' : 'A key you make there'} lets the AI ${c.can} by itself.</small>`;
  if (i.live && !(P(pid).live || []).includes(d.id)) return `<div class="btnrow">${btn('live:' + d.id, 'key', `Allow live ${c.name} here`)}</div><small class="dim">${esc(d.name)} has live keys: the AI could read real customers and, when you allow each one, change real things.</small>`;
  return `<div class="row">${icon('check')}<span class="grow">${esc(d.name)} is connected${i.live ? ', live' : ''}</span></div>`;
}
async function conPress(e, pid, what) { const c = CONNECTS[e.service]; if (!c) return acctPress(e, pid, what); if (!P(pid)) return; const [w, id] = what.split(/:(.*)/);
  if (w === 'stop' || w === 'skip') return call('svc_say', {pid, what: w});
  if (CON[pid] || e.did) return; let did;
  try {
    if (w === 'use') { if (!(S.devs || []).some(x => x.id === id && x.kind === e.service)) throw 'that account is gone'; await devUseIn(pid, id); did = {ok: true, text: `Using ${S.devs.find(x => x.id === id).name}`}; }
    else if (w === 'live') { await call('update_project', {pid, changes: {live: [...new Set([...(P(pid).live || []), id])]}}); did = {ok: true, text: 'Live is allowed here. Each change still asks you'}; }
    else if (w === 'web') { CON[pid] = {kind: e.service, have: [], web: true}; partsDraw(); const r = await call('svc_browser', {pid, kind: e.service, fresh: !!e.other});
      did = {text: `${r.name} is connected: you approved Pubbi in your browser${r.ready ? '. ' + r.ready : ''}${r.note ? '. ' + r.note : ''}${Object.keys(c.keys).length > 1 ? `. Your app's own test keys come from ${c.name}'s key page when it needs them` : ''}`, ok: !r.note}; }
    else if (w === 'in' || w === 'up') { CON[pid] = {kind: e.service, have: []}; partsDraw(); const r = await call('svc_connect', {pid, kind: e.service, signup: w === 'up'});
      did = {ok: !r.note, text: `${r.name} is connected${r.agent ? '' : ', without an agent key'}${r.ready ? '. ' + r.ready : ''}${r.note ? '. ' + r.note : ''}`}; }
    else return;
  } catch (x) { did = {ok: false, text: String(x?.message || x).slice(0, 300)}; }
  delete CON[pid]; CONI = {}; if (did.ok) delete YSTEP[pid]; await refresh(); e.did = {...did, at: Date.now()}; saveLog(pid); partsDraw();
  if (did.ok && e.ai) call('svc_tell', {pid, kind: e.service});
}
// the connect step for an account without a browser sign-in (Apple, Google Play, Steam, DirectAdmin, SSH): use a saved one, type its
// keys right here (none of them reach the AI), or the guided setup with Pubbi's helpers (signing request, gcloud, deploy key)
const ACCWAIT = {}; // pid → the chat's connect entry waiting on the guided setup (devSave reports back)
const ACCSIMPLE = new Set(['steam', 'directadmin']); // few plain keys: typed in the chat (and every API the AI found: accKind)
// the kind a connect entry is about: Pubbi's own, or an API the AI named in it (its name, key names and key page travel with the entry)
const accKind = e => e.keys ? {...DEVK[e.service], name: e.name || DEVK[e.service]?.name || e.service.slice(4), ic: 'key', svc: [], url: e.url || DEVK[e.service]?.url || '', keys: e.keys, api: 1} : DEVK[e.service];
const ACCV = new WeakMap(); // entry → what is typed in its fields (kept across redraws, never in the saved log)
function acctHtml(e, pid) { const k = accKind(e); if (!k || !P(pid)) return '';
  if (e.did) return doHtml(e, pid);
  const btn = (what, ic, label, main) => `<button class="btn${main ? ' primary' : ''}" data-do="${esc(what)}">${icon(ic)}${esc(label)}</button>`;
  const d = e.other ? null : (S.devs || []).find(x => x.kind === e.service && (P(pid).devs || []).includes(x.id));
  if (d) return `<div class="row">${icon('check')}<span class="grow">${esc(d.name)} is connected</span></div><div class="btnrow">${btn('guide:' + d.id, 'key', 'Check or add keys')}</div>`;
  const all = (S.devs || []).filter(x => x.kind === e.service), simple = ACCSIMPLE.has(e.service) || !!k.api;
  const g = DEVGUIDE[e.service] || [], tip = k => g.find(s => s.keys?.includes(k));
  const fields = simple ? `<div class="secf">${k.keys.map(x => `<label class="col"><small><span class="mono">${x}</span>${tip(x) ? infoI(tip(x).how) : ''}</small><input class="mono" data-k="${x}" type="${/_URL$|_USER$|_ORG$/.test(x) ? 'text' : 'password'}" autocomplete="off" spellcheck="false" value="${esc(ACCV.get(e)?.[x] || '')}"></label>`).join('')}</div>` : '';
  return `${all.length ? `<div class="btnrow">${all.map((x, n) => btn('use:' + x.id, 'check', 'Use ' + x.name, !n)).join('')}</div>` : ''}${fields}
    <div class="btnrow">${simple ? btn('save', 'key', 'Connect', !all.length) : ''}${k.api ? '' : btn('guide', simple ? 'list' : 'key', simple ? 'Step by step' : all.length ? `Another ${k.name} account` : `Set up ${k.name}`, !all.length && !simple)}${k.url ? `<button class="btn" data-url="${k.url}">${icon('globe')}Open ${k.name}</button>` : ''}</div>
    <small class="dim">${k.api ? 'Pubbi puts the key where the app reads it (.env, and its Supabase server functions when they use it); the AI never sees it. ' : simple ? 'The keys go straight into Pubbi on this computer: the AI never sees them. ' : 'Pubbi walks you through it and does the fiddly parts. '}Saved once, for every project.</small>`;
}
async function acctPress(e, pid, what) { const k = accKind(e); if (!k || !P(pid) || e.did) return; const [w, id] = what.split(/:(.*)/); let did;
  try {
    if (w === 'use') { if (!(S.devs || []).some(x => x.id === id)) throw 'that account is gone'; await devUseIn(pid, id); did = {ok: true, text: `Using ${S.devs.find(x => x.id === id).name}`}; }
    else if (w === 'guide') { ACCWAIT[pid] = e; return devDlg(e.service, id || '', pid); }
    else if (w === 'save') { const v = ACCV.get(e) || {}, keys = k.keys.map(x => [x, (v[x] || '').trim()]);
      if (!keys.some(([, v]) => v)) return toast('Fill in the keys first, then press Connect.', 'warn');
      await call('dev_check', {kind: e.service, keys}).catch(x => { if (/refused|wrong|denied|401|403/i.test(String(x))) throw x; });
      const n = (S.devs || []).filter(x => x.kind === e.service).length, a = await call('dev_save', {id: '', kind: e.service, name: n ? `${k.name} ${n + 1}` : k.name, keys});
      await refresh(); await devUseIn(pid, a.id); ACCV.delete(e); did = {ok: true, text: `${a.name} is connected`}; }
    else return;
  } catch (x) { did = {ok: false, text: String(x?.message || x).slice(0, 300)}; }
  acctDone(e, pid, did);
}
async function acctDone(e, pid, did) { await refresh(); e.did = {...did, at: Date.now()}; saveLog(pid); partsDraw(); if (did.ok && e.ai) call('svc_tell', {pid, kind: e.service}); }
// a form the AI wants filled (Rust browser.rs `fill`): each empty field with what Pubbi knows, editable; ticked ones are filled after Fill in.
// New answers can be remembered (details.rs). The ask lives in this app run only: after a restart the card is just its line.
const FILLS = new Set(), FROM = {saved: 'Saved', git: 'From git', project: 'From the project', ai: "The AI's answer"};
function fillHtml(e, pid) { const a = e.ask; if (!a) return '';
  if (e.did) return `<div class="row">${icon(e.did.ok ? 'check' : 'x')}<span class="grow">${esc(e.did.text)}</span></div>`;
  if (!FILLS.has(a.id)) return '<small class="dim">This ask ended (Pubbi was restarted). Ask the AI again if the form still needs it.</small>';
  // `how` (browser.rs): learned = the user confirmed it on this site before, sure = the fixed rules; guess (fuzzy) and ai
  // wait for a thumbs up (or a tick) before they're filled. Thumbs are remembered per site (details.rs form memory).
  const unsure = f => f.how === 'guess' || f.how === 'ai';
  e.v ||= Object.fromEntries(a.fields.map(f => [f.ref, f.value])); e.on ||= Object.fromEntries(a.fields.map(f => [f.ref, !!f.value && !unsure(f)])); e.keep ||= {}; e.ok ||= {};
  const rows = a.fields.map(f => { const v = e.v[f.ref] ?? '', mine = v !== f.value || f.from !== 'saved' && f.from !== 'git' && f.from !== 'project';
    const can = f.key && v.trim() && mine, list = f.options?.length ? ` list="fo${esc(a.id)}${f.ref}"` : '', ok = e.ok[f.ref], what = f.label || f.title || 'this field';
    const said = ok === false ? 'Not this one: remembered' : v !== f.value ? 'Yours' : f.how === 'guess' ? `Pubbi's guess: ${f.title}. Right?` : f.how === 'ai' ? "The AI's answer. Right?" : FROM[f.from] || (f.key ? 'New: type it once' : '');
    const thumbs = f.value && v === f.value || ok === false ? `<span class="fthumbs" role="group" aria-label="Is this the right answer for ${esc(what)}?">
      <button type="button" class="ib${ok === true ? ' on' : ''}" data-do="up" data-ref="${f.ref}" aria-pressed="${ok === true}" title="Yes, that's right">${icon('thumb')}</button>
      <button type="button" class="ib down${ok === false ? ' on' : ''}" data-do="down" data-ref="${f.ref}" aria-pressed="${ok === false}" title="No, that's not right here">${icon('thumb')}</button></span>` : '';
    return `<label class="fillrow${unsure(f) && ok == null && v === f.value ? ' unsure' : ''}"><input type="checkbox" data-fon="${f.ref}" ${e.on[f.ref] ? 'checked' : ''} aria-label="Fill in ${esc(what)}">
      <span class="fl"><span class="fln">${esc(f.label || f.title || 'Field')}</span><span class="fls">${esc(said)}</span></span>
      <input class="grow" data-fv="${f.ref}" value="${esc(v)}" placeholder="${esc(f.title || 'Type it here')}"${list}>${list ? `<datalist id="fo${esc(a.id)}${f.ref}">${f.options.map(o => `<option value="${esc(o)}">`).join('')}</datalist>` : ''}
      ${thumbs}${can ? `<span class="fkeep" data-tip="Remember it for the next form that asks"><input type="checkbox" data-fkeep="${f.ref}" ${e.keep[f.ref] !== false ? 'checked' : ''}>Remember</span>` : ''}</label>`; }).join('');
  const n = a.fields.filter(f => e.on[f.ref] && (e.v[f.ref] || '').trim()).length;
  return `<div class="fillrows">${rows}</div><div class="btnrow"><button class="btn primary" data-do="fill" ${n ? '' : 'disabled'}>${icon('check')}Fill in ${n} field${n === 1 ? '' : 's'}</button><button class="btn ghost" data-do="no">Not now</button></div>
    <small class="dim">Only the ticked fields, and nothing is sent: pressing the form's own button stays yours. Passwords, cards and codes are never part of this.</small>`; }
function fillInput(b, ev) { const e = b._e, t = ev.target, r = t.dataset.fv ?? t.dataset.fon ?? t.dataset.fkeep; if (!e?.ask || r == null) return;
  if (t.dataset.fv != null) { e.v[r] = t.value; if (t.value.trim()) e.on[r] = true; } else if (t.dataset.fon != null) e.on[r] = t.checked; else e.keep[r] = t.checked;
  const btn = b.querySelector('[data-do=fill]'), n = e.ask.fields.filter(f => e.on[f.ref] && (e.v[f.ref] || '').trim()).length;
  if (btn) { btn.disabled = !n; btn.innerHTML = `${icon('check')}Fill in ${n} field${n === 1 ? '' : 's'}`; }
  if (t.dataset.fv != null) { const on = b.querySelector(`[data-fon="${r}"]`); if (on) on.checked = !!e.on[r]; } }
async function fillPress(e, pid, what, ref) { const a = e.ask; if (!a || e.did || !FILLS.has(a.id)) return;
  if (what === 'up' || what === 'down') { const f = a.fields.find(x => String(x.ref) === ref); if (!f) return; const up = what === 'up';
    e.ok[f.ref] = e.ok[f.ref] === up ? undefined : up; // pressed again = take it back
    if (e.ok[f.ref] === true) { e.v[f.ref] = f.value; e.on[f.ref] = true; } else if (e.ok[f.ref] === false) { e.v[f.ref] = ''; e.on[f.ref] = false; } else e.v[f.ref] = f.value;
    return; }
  // what the user taught: a thumbs, or ticking a guess = yes; per field: the detail's key, or the AI's own answer
  const learn = a.fields.filter(f => f.value && (e.ok[f.ref] != null || (f.how === 'guess' || f.how === 'ai') && what === 'fill' && e.on[f.ref] && e.v[f.ref] === f.value))
    .map(f => ({sig: f.sig, what: f.how === 'ai' ? 'ai:' + f.value : f.key, ok: e.ok[f.ref] ?? true})).filter(l => l.what);
  const go = what === 'fill' ? a.fields.filter(f => e.on[f.ref] && (e.v[f.ref] || '').trim()).map(f => { const v = e.v[f.ref].trim(), mine = v !== f.value || !['saved', 'git', 'project'].includes(f.from);
    return {ref: f.ref, value: v, key: f.key, save: !!(f.key && mine && e.keep[f.ref] !== false)}; }) : [];
  await call('answer_ask', {id: a.id, answer: {fill: go, learn}}); FILLS.delete(a.id);
  delete e.v; delete e.on; delete e.keep; delete e.ok; e.ask = {id: a.id, site: a.site, fields: []}; // the chat keeps no copy of the answers
  const kept = go.filter(x => x.save).length;
  e.did = {ok: !!go.length, text: go.length ? `Filling in ${go.length} field${go.length === 1 ? '' : 's'} on ${a.site}${kept ? `, ${kept} remembered for next time` : ''}` : 'Not now: nothing was filled in'};
  if (kept) { DETS = null; toast(`Remembered ${kept} detail${kept === 1 ? '' : 's'}. Change or forget them in Settings › Your details.`, 'ok', ['Open', () => openSettings('details')]); }
  saveLog(pid); partsDraw(); }

// the place Pubbi points at on a site (browser.rs `point`), when he doesn't know it from before: the user's thumbs are
// remembered for that site and step; a thumbs down sends the AI looking for another place. Lives in this app run only.
const JUDGES = new Set();
function judgeHtml(e) { const a = e.ask; if (!a) return '';
  if (e.did) return `<div class="row">${icon(e.did.ok ? 'check' : 'x')}<span class="grow">${esc(e.did.text)}</span></div>`;
  if (!JUDGES.has(a.id)) return '<small class="dim">This question ended (Pubbi was restarted).</small>';
  return `<div class="judge"><button class="btn" data-do="up">${icon('thumb')}Yes, that's it</button><button class="btn down" data-do="down">${icon('thumb')}No, something else</button></div>`; }
async function judgePress(e, what) { const a = e.ask; if (!a || e.did || !JUDGES.has(a.id)) return; const ok = what === 'up';
  try { await call('point_judge', {id: a.id, ok}); } catch (x) { toast(String(x), 'err'); }
  JUDGES.delete(a.id);
  e.did = {ok, text: ok ? `Right place: Pubbi remembers it for ${a.label}.` : 'Not this one: Pubbi remembers it, and the AI looks for the right place.'};
  saveLog(cur); partsDraw(); }
function doHtml(e, pid) {
  if (e.did) return `<div class="row">${icon(e.did.ok ? 'check' : 'x')}<span class="grow" style="overflow-wrap:anywhere">${esc(e.did.text)}</span><small class="dim">${new Date(e.did.at).toTimeString().slice(0, 5)}</small>${e.did.ok ? '' : '<button class="btn sm" data-do="again">Try again</button>'}</div>`;
  if (e.action === 'push' && !DOGIT.has(e)) { DOGIT.set(e, null); Promise.all(['list', 'status'].map(x => call('git_do', {pid, action: x, arg: ''})))
    .then(([b, s]) => DOGIT.set(e, [b.current, s.upstream ? `, ${s.ahead} commit${s.ahead === 1 ? '' : 's'}` : ', a new branch there', s.upstream && !s.ahead])).catch(() => DOGIT.set(e, ['', ''])).then(partsDraw); }
  const a = doOf(e, pid), on = DOBUSY.has(e); if (!a) return '';
  return `<div class="row"><button class="btn primary" data-do="go" data-what="${esc(a.what || '')}" ${a.why || on ? 'disabled' : ''}>${on ? '<span class="spin"></span>' : icon(a.ic)}${esc(a.label)}</button>
    <small class="${a.cmd && a.what ? 'mono ' : ''}dim grow" style="overflow-wrap:anywhere">${esc(on ? a.what : a.why || a.what)}</small>${a.unset ? `<button class="btn sm" onclick="openManager('${pid}'); jumpTo('[data-f=p-build]')">Set it</button>` : ''}${a.alt && !on ? `<button class="btn" data-do="alt" data-what="${esc(a.what || '')}">${esc(a.alt.label)}</button>` : ''}</div>`;
}
// only for what the button said when it was pressed
async function doPress(e, pid, what, alt) {
  const a = doOf(e, pid); if (!a || a.why || DOBUSY.has(e) || e.did) return;
  if ((a.what || '') !== what) { partsDraw(); return toast('This changed meanwhile: look again before you press', 'info', null, false); }
  DOBUSY.add(e); partsDraw();
  let did; try { did = {ok: true, text: await (alt && a.alt ? a.alt.go : a.go)()}; } catch (x) { did = {ok: false, text: `${a.label}: ${String(x?.message || x).slice(0, 300)}`}; }
  DOBUSY.delete(e); DOGIT.delete(e); e.did = {...did, at: Date.now()}; saveLog(pid); partsDraw();
}
// a setting put into the chat by the user (composer's + menu)
const chatPart = k => { closeDlg(); addEntry(cur, {kind: 'part', part: k, text: PARTS[k][0]}); toEnd(true); };
// rules first (task 5): a short ask about the app itself Pubbi answers here, no AI. Changes are never made here: the setting is shown, the user presses it
let SIDX = null; // every settings label and its page, made once
function sIndex() { if (SIDX?.length) return SIDX; const seen = new Set();
  return SIDX = Object.entries(SPG).flatMap(([k, f]) => { const t = document.createElement('template'); try { t.innerHTML = f(); } catch { return []; }
    return [...t.content.querySelectorAll(SSEL)].map(sTxt).filter(x => x.length > 1 && x.length < 60 && !seen.has(k + x) && seen.add(k + x)).map(l => ({l, k})); }); }
const SWORD = {color: 'accent', colour: 'accent', colours: 'accent', colors: 'accent', size: 'scale', zoom: 'scale', bigger: 'scale', smaller: 'scale', typeface: 'font', mode: 'theme', dark: 'theme', light: 'theme', sounds: 'sound', alerts: 'notifications'};
const SSTOP = new Set(['the', 'a', 'an', 'my', 'your', 'setting', 'settings', 'option', 'options', 'to', 'for', 'of', 'in', 'app', 'pubbi']);
// best label for the words: all words in it (word starts), shortest wins; null = none
function sMatch(q) { const w = q.toLowerCase().split(/[^a-z0-9]+/).filter(x => x && !SSTOP.has(x)).map(x => SWORD[x] || x); if (!w.length) return null;
  const hit = sIndex().filter(({l}) => { const s = l.toLowerCase(); return w.every(x => new RegExp('\\b' + x.replace(/s$/, '')).test(s)); });
  return hit.sort((a, b) => a.l.length - b.l.length)[0] || null; }
const PAGEW = {accounts: 'ai', account: 'ai', projects: 'projects', project: 'projects', build: 'build', release: 'build', extensions: 'cx', connections: 'cx', skills: 'cx', agents: 'agents', appearance: 'look', look: 'look', notifications: 'notify'};
const RULES = [
  [/^(?:open |show |go to )?(?:the )?(?:settings|preferences)$/, () => (openSettings(), 'Here are the settings.')],
  [/^(?:open |show |go to )(?:the )?(accounts?|projects?|extensions|connections|skills|appearance|look|notifications)(?: settings| page| tab)?$/, m => (openSettings(PAGEW[m[1]]), 'Here you go.')],
  [/^(?:open |show |go to )?(?:the )?(build|release|agents)(?: (?:and|&) release)? settings$/, m => (openSettings(PAGEW[m[1]]), 'Here you go.')],
  [/^(?:(?:make it|switch to|turn on|use|go) )?(dark|light)(?: mode| theme)?$/, m => (addEntry(cur, {kind: 'part', part: 'confirm', action: 'theme', theme: m[1], text: `Want it ${m[1]}?`}), '')],
  [/^(?:connect|add|set up|link|sign (?:in|up) (?:to|for)|make an? (?:new )?)\s*(?:my |an? )?(stripe|supabase|vercel|cloudflare|resend)(?: account)?$/, m => cur ? (chatConnect(m[1]), '') : null],
  [/^(?:change|switch) (?:the )?(?:theme|look|colou?rs?)$/, () => (chatPart('look'), '')],
  [/^(?:change |set up |turn off |turn on )?(?:the )?notifications?$/, () => (chatPart('notify'), '')],
  [/^(?:where(?:'s| is| are| can i find| do i find)|find|how do i (?:change|set|turn (?:on|off)))\s+(.+)$/, m => { const h = sMatch(m[1]); if (!h) return null;
    // "find…" is often about the code: only with the word setting, or a setting's exact name
    if (/^find/.test(m[0]) && !/\b(?:setting|option)s?\b/.test(m[1]) && h.l.toLowerCase() !== m[1].replace(/^(?:the|my) /, '')) return null;
    setGo(h.k, h.l);
    return `Here it is: ${h.l}, under ${PAGES[h.k][1].replace('&amp;', '&')}.`; }, 'set'],
  // the header panels and side lists: opened, never toggled shut
  [/^(?:open |show |show me |go to |see )?(?:the |my )?(tasks?|task list|to-?dos?|builds?|build status|agents|helpers|github|repo(?:sitory)?|issues|pull requests|code|browser|preview|files|notes)(?: list| panel| tab)?$/, m => {
    const w = m[1], r = /^(?:tasks?|task list|to-?dos?)$/.test(w) ? 'gh' : /^build/.test(w) ? 'build' : /^(?:agents|helpers)$/.test(w) ? 'agents' : /^(?:github|repo|issues|pull)/.test(w) ? 'github' : /^(?:browser|preview)$/.test(w) ? 'web' : '';
    if (r) { if (r === 'web' ? !(webSimple() && webUp()) : RC() || tab !== r) barR(r); } else if (LC() || sideTab() !== w) barL(w);
    return ''; }]];
const rulesNorm = t => t.toLowerCase().replace(/^(?:hey |hi )?(?:pubbi[,!]?\s*)?(?:(?:can|could|would) you |please )?/, '').replace(/\s*(?:please|for me|thanks)?\s*[?.!]*\s*$/, '').trim();
// true = handled here: the words go in the chat as said, Pubbi's line after, nothing goes to the AI
function rulesDo(t) { if (t.length > 70 || t.includes('\n')) return false; const n = rulesNorm(t);
  for (const [re, go] of RULES) { const m = n.match(re); if (!m) continue;
    if (RULES.find(r => r[0] === re)[2] === 'set' && !SET) return false; // the index needs the settings once; the AI answers until then
    const pid = cur, e = {kind: 'user', text: t, st: 'read', rule: true}; addEntry(pid, e);
    const say = go(m); if (say === null) { unEntry(pid, e); return false; }
    if (say) addEntry(pid, {kind: 'claude', text: say, rule: true}); drawLog(); return true; }
  return false; }
// !command (as in Claude Code): run once in the project folder; the output shows here and goes to the AI with the next message
const BANGS = {}, FENCE = '```';
async function bangDo(pid, cmd) {
  addEntry(pid, {kind: 'user', text: '!' + cmd, st: 'read', rule: true});
  const e = {kind: 'claude', text: 'Running `' + cmd.replace(/`/g, "'") + '`…', rule: true}; addEntry(pid, e); drawLog();
  let r; try { r = await call('bang', {pid, cmd}); } catch (x) { r = {out: String(x), code: -1}; }
  const out = (r.out || '').replaceAll(FENCE, "'''"), shown = out.length > 4000 ? '…\n' + out.slice(-4000) : out;
  e.text = (r.late ? 'Stopped after 2 minutes (for a server, use a run step: it keeps going).' : r.code ? `That ended with an error (code ${r.code}).` : 'Done.')
    + (shown ? `\n${FENCE}\n${shown}\n${FENCE}` : ' It printed nothing.');
  (BANGS[pid] ||= []).push(`$ ${cmd}\n${out.slice(-6000)}${r.code ? `\n(exit code ${r.code})` : ''}`); saveLog(pid); if (pid === cur) drawLog(); }
// what the user ran since the last message, for the AI (then cleared)
const bangTxt = pid => { const b = BANGS[pid]; if (!b?.length) return ''; delete BANGS[pid];
  return `\n\n(The user ran these commands in the project folder before this message; the output is below.)\n${FENCE}\n${b.join('\n\n')}\n${FENCE}`; };
// Settings opened at one setting (its label as the page shows it)
const setGo = (k, l) => openSettings(k).then(() => l && jumpTo(() => [...$('dlg').querySelectorAll('.prefs .body ' + SSEL.split(', ').join(', .prefs .body '))].find(e => sTxt(e) === l)));
// understanding (task 5, after the rules): a small model in the page (multilingual-e5-small through Transformers.js, as in HMS) says
// which setting or panel a short ask is about. It never acts: Pubbi asks "did you mean…?", the user opens it or sends it to the AI.
// Tuned offline on 45 everyday asks and 30 project asks (hit 28, wrong 0, held project asks 0): SENSE_TH, SENSE_GAP. In the app: hit 27, 12 ms an ask; first load downloads 118 MB.
// The "ai:" targets stand for project work: when one of them is nearest, the message goes to the AI.
const TF_URL = 'https://cdn.jsdelivr.net/npm/@huggingface/transformers@3.5.1/dist/transformers.min.js', SENSE_TH = .84, SENSE_GAP = .02;
const SGUARD = /\b(?:page|site|website|header|footer|hero|modal|landing|button|bug|error|fix|function|component|css|html|test|mobile|code|readme|feature|section|screen|slow|broken|crash|crashes|freezes|why|nettside|siden|forsiden|knapp|knappen|feil|fiks|koden|hvorfor|tester)s?\b/i;
const SENSE_T = [ // [id, what it means in plain words, where: 'page|Label' or 'panel:x']
  ['theme', "dark mode or light mode, the app's colours, night theme", 'look|Theme'], ['font', "the app's font, typeface and letters, serif or monospace", 'look|Font'],
  ['accent', "the app's main highlight colour, pink or blue accent colour", 'look|Accent'], ['scale', "make the app's text and everything bigger or smaller, zoom, text size", 'look|UI scale'],
  ['corners', "rounded or square corners on the app's buttons and boxes", 'look|Corners'], ['anim', "turn the app's animations and motion on or off", 'look|Animations'],
  ['glass', "blur and see-through glass behind the app's menus", 'look|Frosted glass'], ['bot', 'show or hide Pubbi, the little character in the chat', 'look|Show in the chat'],
  ['projfolder', 'the folder on my computer where Pubbi keeps my projects', 'projects|Projects folder'], ['perm', 'what the AI may do without asking me first, permissions and approvals', 'projects|Permissions'],
  ['push', 'push to GitHub automatically after each reply', 'projects|Push after each reply'], ['env', 'keep my secret keys and .env file away from the AI', 'projects|Keep .env away from Pubbi'],
  ['credit', 'credit line for Claude in git commits, co-author', 'projects|Credit Claude in commits'], ['buildcmd', 'the command Pubbi uses to build my project', 'projects|Build'],
  ['runcmd', 'the command Pubbi uses to run or start my project', 'projects|Run'], ['deploy', 'how my project is deployed, published or uploaded to a server', 'projects|Deploy'],
  ['macsign', 'signing Mac apps with an Apple Developer ID', 'build|Mac signing (Apple Developer ID)'], ['cloudbuild', 'build my project in the cloud for other systems', 'build|Cloud building'],
  ['conns', "the AI's connections, MCP servers, tools and integrations", 'cx|Connections'], ['skills', "the AI's skills, turn skills on or off", 'cx|Skills'],
  ['install', 'find and install new connections or skills for the AI', 'cx|Find & install'], ['agents', "Pubbi's helper agents that work alongside the main AI", 'agents|Pubbi agents'],
  ['customagents', 'my own custom agents', 'agents|Custom agents'], ['aiacct', 'add or change an AI account, sign in to Claude, an API key or subscription', 'ai|AI providers'],
  ['limits', 'AI usage limits, how much I can use per day or week', 'ai|Limits'], ['models', 'the folder where downloaded local AI models are stored', 'ai|Models folder'],
  ['nick', 'the name Pubbi calls me, my nickname', 'details|Nickname'], ['notify', 'notifications, sounds and alerts, notifications on my phone', 'notify|'],
  ['p:tasks', 'show my task list, my to-do list, what is left to do', 'panel:gh'], ['p:build', "show the build progress and the build's output", 'panel:build'],
  ['p:github', 'show the GitHub repository, issues and pull requests', 'panel:github'], ['p:web', 'show the browser with a preview of my site', 'panel:web'],
  ['p:files', "show the project's files", 'side:files'], ['p:notes', 'show my notes and notepad', 'side:notes'], ['p:code', 'show the code editor', 'panel:code'],
  ...['change the design of my website or app, its pages, buttons and text', 'fix a bug or an error in my code', 'add a new feature to my project', 'explain or review my code',
    'build, deploy or push my project now', 'write or change files in my project', 'answer a general question', 'yes, no, thanks, a short reply in the conversation'].map((d, i) => ['ai:' + i, d, ''])];
// the same targets in Norwegian: extra rows, same place (tuned together: hit 34/55, wrong 0, held project asks 0/38)
for (const [id, d] of Object.entries({theme: 'mørk eller lys modus, mørkt eller lyst tema, nattmodus', font: 'skrifttypen i appen, bokstavene', accent: 'hovedfargen i appen, rosa eller blå',
  scale: 'større eller mindre tekst i appen, zoom, tekststørrelse', corners: 'runde eller firkantede hjørner i appen', anim: 'skru animasjoner og bevegelse i appen av eller på',
  bot: 'vis eller skjul Pubbi, den lille figuren i chatten', projfolder: 'mappen på datamaskinen der Pubbi lagrer prosjektene mine', perm: 'hva AI-en får gjøre uten å spørre meg, tillatelser',
  env: 'hold de hemmelige nøklene og .env-filen unna AI-en', aiacct: 'legg til eller endre en AI-konto, logg inn på Claude, API-nøkkel', limits: 'hvor mye AI jeg kan bruke, grenser per dag eller uke',
  nick: 'navnet Pubbi kaller meg', notify: 'lyd og lyder, skru av lyden, varsler på mobilen', 'p:tasks': 'vis oppgavelisten min, hva som gjenstår', 'p:build': 'vis hvordan byggingen går',
  'p:files': 'vis filene i prosjektet', 'p:notes': 'vis notatene mine'})) SENSE_T.push([id, d, SENSE_T.find(x => x[0] === id)[2]]);
['endre designet på nettsiden eller appen min', 'fiks en feil i koden min', 'legg til en ny funksjon i prosjektet', 'ja, nei, takk, et kort svar'].forEach((d, i) => SENSE_T.push(['ai:no' + i, d, '']));
const PANELN = {gh: 'your task list', build: 'the build', github: 'GitHub', web: 'the browser', code: 'the code', files: 'your files', notes: 'your notes'};
const senseName = x => { const [w, v] = x[2].split(/[|:]/); return x[2].includes('|') ? (v ? `${v}, under ${PAGES[w][1].replace('&amp;', '&')}` : PAGES[w][1]) : PANELN[v]; };
function senseGo(x) { const [w, v] = x[2].split(/[|:]/); if (x[2].includes('|')) return setGo(w, v);
  if (w === 'side') { if (LC() || sideTab() !== v) barL(v); } else if (v === 'web' ? !(webSimple() && webUp()) : RC() || tab !== v) barR(v); }
const SENSE = {st: 'off'}; // off | loading | ready | failed; pipe, tv = the targets' vectors
async function senseLoad() { if (SENSE.st !== 'off') return SENSE.ready; SENSE.st = 'loading';
  return SENSE.ready = (async () => { try { const T = await import(TF_URL); T.env.allowLocalModels = false;
    SENSE.pipe = await T.pipeline('feature-extraction', 'Xenova/multilingual-e5-small', {dtype: 'q8'});
    SENSE.tv = await senseVec(SENSE_T.map(x => x[1])); SENSE.st = 'ready'; return true; }
  catch (e) { SENSE.st = 'failed'; console.warn('understanding model:', e); return false; } })(); }
const senseVec = async xs => (await SENSE.pipe(xs.map(x => 'query: ' + x), {pooling: 'mean', normalize: true})).tolist();
// the target a short ask means, or null (unsure, project work, not loaded)
async function senseOf(t) { if (SENSE.st !== 'ready' || SGUARD.test(t)) return null; const [v] = await senseVec([t]);
  const r = SENSE.tv.map((w, i) => [w.reduce((s, x, j) => s + x * v[j], 0), i]).sort((a, b) => b[0] - a[0]);
  const x = SENSE_T[r[0][1]]; return !x[0].startsWith('ai:') && r[0][0] >= SENSE_TH && r[0][0] - r[1][0] >= SENSE_GAP ? x : null; }
// send(): a short ask while the model is ready. Held a moment; a match becomes the card, anything else is sent as typed
async function senseAsk(pid, t) { let x = null; try { x = await senseOf(t); } catch {}
  if (!x) return heldSend(pid, null, t);
  addEntry(pid, {kind: 'user', text: t, st: 'queue', held: 1}); addEntry(pid, {kind: 'part', part: 'confirm', action: 'sense', to: x[0], said: t, text: 'Did you mean this?'}); toEnd(true); }
setTimeout(() => { if (!S.check) (window.requestIdleCallback || (f => f()))(() => senseLoad()); }, 20000); // first run downloads it (118 MB), then it is cached
// page function's HTML → {t: heading, p: the line under it, rest}
function pageSplit(html) { const t = document.createElement('template'); t.innerHTML = html;
  const h = t.content.querySelector('h1'), p = h?.nextElementSibling?.matches('p.dim') ? h.nextElementSibling : null, r = {t: h?.innerHTML || '', p: p?.innerHTML || ''};
  h?.remove(); p?.remove(); t.content.querySelector('.ologo')?.remove(); r.rest = t.innerHTML.trim(); return r; }
function partHtml(k, pid) { const p = P(pid), f = PARTS[k]?.[1]; if (!p || !f) return '';
  if (k === 'accounts' && !SET) { partHtml.s ||= call('settings').then(x => { SET ||= x; ghUsers = SET.gh_users; partHtml.s = null; }); return skel(60, 'b100'); }
  const w = WIZP, m = mp; WIZP = mp = pid; try { return pageSplit(f(p)).rest; } finally { WIZP = w; mp = m; } }
// a live part in the chat and no settings window: a change made there redraws it instead of opening Settings
const inPart = () => !$('onb') && !$('dlg').open && !!$('log').querySelector('.part .pbody');
/* The AI's `download` tool (downloads.rs): one card per call, a row per file with its name, a live bar, how far, the speed and
   time left; Stop while it runs. The rows are kept in the log entry (saved on each state change, not each tick). DLSEEN = ids this
   page heard from Rust (events, or dl_list at load): a row still "running" that Rust doesn't know stopped when Pubbi closed. */
const DLSEEN = new Set(), IMGSEEN = new Set(), IMGPV = {};
/* after a page reload: Rust's rows replace the saved ones (saved only on state changes, so their numbers are old) and the cards redraw;
   a stuck download sends no events, so without this it read "Pubbi was closed" until it moved again */
const dlSync = () => call('dl_list').then(l => { l.forEach(x => { DLSEEN.add(x.id); const e = (logs[x.pid] || []).findLast(y => y.part === 'dl' && y.batch === x.batch), i = e ? e.dl.findIndex(r => r.id === x.id) : -1;
  if (i >= 0) e.dl[i] = {id: x.id, name: x.name, path: x.path, got: x.got, total: x.total, bps: x.bps, state: x.state, err: x.err}; });
  document.querySelectorAll('.dlp[data-batch]').forEach(c => { const e = (logs[cur] || []).findLast(y => y.part === 'dl' && y.batch === c.dataset.batch); if (e) c.innerHTML = dlHtml(e); }); }).catch(() => {});
dlSync(); setTimeout(dlSync, 1500); /* again once the chat is drawn */
const dlSize = b => b >= 1073741824 ? (b / 1073741824).toFixed(2) + ' GB' : (b / 1048576).toFixed(1) + ' MB';
const dlLeft = s => s < 60 ? 'under a minute left' : s < 3600 ? `about ${Math.round(s / 60)} min left` : `about ${(s / 3600).toFixed(1)} h left`;
function dlRow(x) {
  const live = /^(run|wait)$/.test(x.state), gone = live && !DLSEEN.has(x.id), pct = x.total ? Math.min(100, x.got / x.total * 100) : 0;
  const ic = x.state === 'done' ? 'check' : x.state === 'err' ? 'warn' : x.state === 'stop' || gone ? 'minus' : x.state === 'wait' ? 'clock' : 'down';
  const info = x.state === 'done' ? `Done, ${dlSize(x.got)}` : x.state === 'err' ? esc(x.err) : x.state === 'stop' ? `Stopped at ${dlSize(x.got)}. Ask again to go on from there.`
    : gone ? 'Paused: Pubbi was closed. Ask the AI to download it again to go on from here.' : x.state === 'wait' ? 'Waiting: three go at a time'
    : `${dlSize(x.got)}${x.total ? ` of ${dlSize(x.total)}, ${Math.floor(pct)}%` : ''}${x.bps ? `, ${dlSize(x.bps)}/s` + (x.total ? `, ${dlLeft((x.total - x.got) / x.bps)}` : '') : x.got ? '' : 'Connecting…'}`;
  const btn = live && !gone ? `<button class="ib" data-tip="Stop this download" onclick="call('dl_stop', {id: '${x.id}'})">${icon('stop')}</button>`
    : x.state === 'done' ? `<button class="ib" data-tip="Show in folder" onclick="T.opener.revealItemInDir(${esc(JSON.stringify(x.path))}).catch(e => toast(String(e), 'err'))">${icon('folder')}</button>` : '';
  return `<div class="dlrow ${gone ? 'stop' : x.state}" data-dl="${x.id}"><div class="row">${icon(ic)}<b class="grow" data-tip="${esc(x.path)}">${esc(x.name)}</b>${btn}</div>`
    + `<div class="dbar${x.state === 'wait' || live && !x.total && !gone ? ' ind' : ''}"><i style="width:${x.state === 'done' ? 100 : pct.toFixed(1)}%"></i></div><small class="dim">${info}</small></div>`;
}
const dlHtml = e => e.dl.map(dlRow).join('');
function dlEv(d) { DLSEEN.add(d.id);
  const row = {id: d.id, name: d.name, path: d.path, got: d.got, total: d.total, bps: d.bps, state: d.state, err: d.err}, e = (logs[d.pid] || []).findLast(x => x.part === 'dl' && x.batch === d.batch);
  if (!e) { addEntry(d.pid, {kind: 'part', part: 'dl', batch: d.batch, dl: [row]}); return; }
  const i = e.dl.findIndex(x => x.id === d.id), was = e.dl[i]?.state; if (i < 0) e.dl.push(row); else e.dl[i] = row;
  if (was !== d.state) saveLog(d.pid);
  if (d.pid !== cur) return;
  const card = document.querySelector(`.dlp[data-batch="${d.batch}"]`), r = card?.querySelector(`[data-dl="${d.id}"]`);
  if (r) r.outerHTML = dlRow(row); else if (card) card.innerHTML = dlHtml(e); }

/* The AI's `image` tool (images.rs): the prompt, the reference pictures, a live bar with the engine's preview while it is made, then
   the pictures (click = the viewer). Previews stay in memory (IMGPV), never in the saved log. */
function imgEv(d) { IMGSEEN.add(d.id);
  const e = (logs[d.pid] || []).findLast(x => x.part === 'img' && x.id === d.id);
  if (!e) { if (d.state === 'start') addEntry(d.pid, {kind: 'part', part: 'img', id: d.id, text: d.prompt, refs: d.refs || [], count: d.count, state: 'start', files: []}); return; }
  for (const k of ['state', 'pct', 'note', 'engine', 'err', 'files']) if (d[k] !== undefined) e[k] = d[k];
  if (d.preview !== undefined) IMGPV[d.id] = d.preview;
  if (d.files || /^(done|err|stop)$/.test(d.state)) saveLog(d.pid);
  if (d.pid === cur) { const c = document.querySelector(`.imgp[data-id="${d.id}"]`); if (c) imgDraw(c, e); } }
const imgOpen = (files, k) => Promise.all(files.map(shotUrl)).then(u => openViewer(u.map((url, i) => ({url, name: files[i].split(/[\\/]/).pop(), path: files[i]})), k, null)).catch(e => toast(String(e), 'err'));
function imgDraw(c, e) {
  const busyNow = /^(start|run)$/.test(e.state), live = busyNow && IMGSEEN.has(e.id), gone = busyNow && !live, files = e.files || [];
  const stat = live ? `<div class="dbar${e.pct ? '' : ' ind'}"><i style="width:${e.pct || 0}%"></i></div><small class="dim">${esc(e.note || (e.pct ? `${e.engine || 'The engine'}: ${e.pct}%` : `Waiting for ${e.engine || 'the image engine'}…`))}${files.length ? `, ${files.length} of ${e.count || 1} done` : ''}</small>`
    : e.state === 'err' ? `<div class="row ierr">${icon('warn')}<span class="grow">${esc(e.err)}</span></div>`
    : e.state === 'stop' || gone ? `<div class="row dim">${icon('minus')}<span class="grow">${gone ? 'Stopped: Pubbi was closed while it was being made.' : 'Stopped.'}</span></div>` : '';
  const head = `<div class="row ihead">${icon('image')}<span class="grow ptext">${esc(e.text)}</span>${live ? `<button class="ib" data-tip="Stop making it" onclick="call('img_stop', {id: '${e.id}'})">${icon('stop')}</button>` : ''}</div>`
    + (e.refs?.length ? `<div class="irefs"><small class="dim">From</small>${e.refs.map((f, k) => `<img data-k="${k}" data-tip="${esc(f)}">`).join('')}</div>` : '');
  if (c._h !== head) { c.querySelectorAll('.ihead, .irefs').forEach(x => x.remove()); c.insertAdjacentHTML('afterbegin', head); c._h = head;
    c.querySelectorAll('.irefs img').forEach(im => { const f = e.refs[+im.dataset.k]; shotUrl(f).then(u => im.src = u).catch(() => im.remove()); im.onclick = () => imgOpen(e.refs, +im.dataset.k); }); }
  let st = c.querySelector('.istat'); if (!st) { st = Object.assign(document.createElement('div'), {className: 'istat'}); c.append(st); } if (st._h !== stat) st.innerHTML = st._h = stat;
  let g = c.querySelector('.igrid'); if (!g) { g = Object.assign(document.createElement('div'), {className: 'igrid'}); c.append(g); }
  const have = [...g.querySelectorAll('img[data-f]')].map(x => x.dataset.f);
  files.forEach(f => { if (have.includes(f)) return; const im = Object.assign(document.createElement('img'), {alt: ''}); im.dataset.f = f; im.dataset.tip = f.split(/[\\/]/).pop();
    shotUrl(f).then(u => im.src = u).catch(() => im.replaceWith(Object.assign(document.createElement('small'), {className: 'dim', textContent: 'Moved or deleted: ' + f})));
    im.onclick = () => imgOpen(files, files.indexOf(f)); const pv0 = g.querySelector('.ipv'); if (pv0) pv0.before(im); else g.append(im); });
  let pv = g.querySelector('.ipv'); const p = live && IMGPV[e.id];
  if (p) { if (!pv) { pv = Object.assign(document.createElement('img'), {className: 'ipv', alt: ''}); g.append(pv); } if (pv.src !== p) pv.src = p; } else pv?.remove(); }
function partRow(e) {
  if (e.part === 'dl') { const d = document.createElement('div'); d.className = 'msg claude part dlp'; d.dataset.batch = e.batch; d.innerHTML = dlHtml(e); return chatRow('claude', d, e.ts); }
  if (e.part === 'img') { const d = document.createElement('div'); d.className = 'msg claude part imgp'; d.dataset.id = e.id; imgDraw(d, e); return chatRow('claude', d, e.ts); }
  if (e.part === 'secret') { const d = document.createElement('div'); d.className = 'msg claude part secp'; d.innerHTML = secHtml(e); d._e = e; d.dataset.pid = cur;
    d.onclick = ev => { if (ev.isTrusted && ev.target.closest('[data-do=save]')) secSave(d); }; d.onkeydown = ev => { if (ev.key === 'Enter' && ev.target.matches('input')) secSave(d); }; return chatRow('claude', d, e.ts); }
  if (e.part === 'next') { const d = document.createElement('div'); d.className = 'msg claude part nextp' + (nextOpen(e) ? ' open' : ''); d.innerHTML = nextHtml(e); d._e = e; d.dataset.pid = cur; d.onclick = ev => nextPress(d, ev); return chatRow('claude', d, e.ts); }
  if (e.part === 'preview') { const d = document.createElement('div'); d.className = 'msg claude part pv';
    if (webSimple()) { if (PVSIDE) d.innerHTML = `<div class="ptext">The preview is open beside the chat.</div><button class="btn sm" onclick="prevSideSet(false)">${icon('wrest')}Put it back here</button>`; else if (PVFLOAT) d.innerHTML = `<div class="ptext">The preview floats over the app.</div><button class="btn sm" onclick="prevFloat(false)">${icon('wrest')}Put it back here</button>`; else d.append(PVBOX); if (PVBOX.dataset.pid !== cur) { PVBOX.dataset.pid = cur; PVBOX.replaceChildren(); requestAnimationFrame(drawWeb); } } // one box, moved along
    else d.innerHTML = `<div class="ptext">${esc(e.text)}</div><button class="btn sm" onclick="webShow()">${icon('globe')}Open</button>`;
    return chatRow('claude', d, e.ts); }
  const d = document.createElement('div'); d.className = 'msg claude part';
  d.innerHTML = `<div class="ptext">${esc(e.text || PARTS[e.part]?.[0] || 'Settings')}</div>`;
  if (e.old && e.did) d.insertAdjacentHTML('beforeend', `<small class="dim">${esc(e.did.text)}</small>`);
  if (!e.old && PARTS[e.part]) { // an earlier session's part is only its line
    const b = document.createElement('div'); b.className = 'pbody'; b.dataset.part = e.part; b.dataset.pid = cur; d.append(b);
    if (e.part === 'confirm' || e.part === 'connect' || e.part === 'fill' || e.part === 'judge') { b._e = e; b.addEventListener('click', ev => { const x = ev.target.closest('[data-do]'); if (!x || !ev.isTrusted) return; // a real press: a script's click is not trusted
      if (x.dataset.do === 'again') { delete e.did; partsDraw(); } else (e.part === 'connect' ? conPress(e, b.dataset.pid, x.dataset.do) : e.part === 'fill' ? fillPress(e, b.dataset.pid, x.dataset.do, x.dataset.ref) : e.part === 'judge' ? judgePress(e, x.dataset.do) : doPress(e, b.dataset.pid, x.dataset.what, x.dataset.do === 'alt')).finally(() => partFill(b)); });
      if (e.part === 'connect') b.addEventListener('input', ev => { const k = ev.target.dataset.k; if (k) { if (!ACCV.has(e)) ACCV.set(e, {}); ACCV.get(e)[k] = ev.target.value; } });
      if (e.part === 'fill') { b.addEventListener('input', ev => fillInput(b, ev)); b.addEventListener('change', ev => fillInput(b, ev)); } }
    // the controls act on `mp` (the project Settings shows): make it this part's project before any of them runs
    for (const ev of ['pointerdown', 'click', 'change', 'focusin']) b.addEventListener(ev, () => mp = b.dataset.pid, true);
    if (Date.now() - Date.parse(e.ts) < 1000) { d.classList.add('typing'); d.insertAdjacentHTML('afterbegin', botDots); setTimeout(() => { const end = BOTEND; d.classList.remove('typing'); if (!end) return; toEnd(true); if (d.offsetHeight > $('log').clientHeight * .7) { FOL.on = false; d.scrollIntoView({block: 'start', behavior: 'smooth'}); } /* a tall one: from its top */ }, 300); }
    partFill(b); }
  return chatRow('claude', d, e.ts);
}
// the AI's `next`: its open steps as buttons, each started now or put on the task list in one press
// the AI's `env` ask: a field right in the chat; the value goes from here to Rust (secret_put), never into the chat log or to the AI
const secHtml = e => `<div class="ptext">${esc(e.text || 'Paste ' + e.key)}</div>` + (e.did ? `<div class="row">${icon('check')}<span class="grow">${esc(e.did)}</span></div>`
  : e.old ? '<small class="dim">This ask ended. Ask the AI again if it still needs the value.</small>'
  : `<label class="dim mono" style="font-size:var(--fs-sm)">${esc(e.key)}</label><div class="row"><input type="password" class="grow mono" autocomplete="off" spellcheck="false" placeholder="Paste it here"><button class="btn primary" data-do="save">${icon('key')}Save</button></div><small class="dim">Pubbi keeps it; the AI never sees it.</small>`);
async function secSave(d) { const e = d._e, i = d.querySelector('input'), b = d.querySelector('[data-do=save]'); if (!i?.value.trim() || b.disabled) return;
  b.disabled = true; b.innerHTML = '<span class="spin"></span>Saving…';
  try { e.did = await call('secret_put', {pid: d.dataset.pid, file: e.file || '.env', key: e.key, value: i.value}); i.value = ''; saveLog(d.dataset.pid); d.innerHTML = secHtml(e); await refresh(); toast(e.did + '.', 'ok'); }
  catch (er) { b.disabled = false; b.innerHTML = icon('key') + 'Save'; toast(String(er), 'err'); } }
// the AI's suggested next steps as pills: click the ones you want in the order to do them (each gets its number), then Confirm:
// the first starts now (or queues behind a running reply), the rest wait in the queue in that order; the ones not picked are let go.
// e.pick = the picked steps in order (kept in the entry, so a redraw keeps it); e.got[k] = what became of step k.
// While any is open the card stays bright, says so once the AI has carried on without it (.later, set in boot.js).
const nextOpen = e => (e.steps || []).some((x, k) => !e.got?.[k]);
const nextHtml = e => { const open = nextOpen(e), pick = e.pick || [], busyNow = busy[cur] || RESTARTING;
  const done = (e.steps || []).map((x, k) => e.got?.[k] ? `<div class="ndone">${icon(/^Not now/.test(e.got[k]) ? 'minus' : 'check')}<b>${esc(x.label)}</b><small class="dim">${esc(e.got[k])}</small></div>` : '').join('');
  const pills = (e.steps || []).map((x, k) => { if (e.got?.[k]) return ''; const i = pick.indexOf(k);
    return `<button class="btn nstep${i >= 0 ? ' on' : ''}" data-k="${k}" data-do="pick" aria-pressed="${i >= 0}" data-tip="${esc(x.task.slice(0, 300))}"><span class="nnum">${i >= 0 ? i + 1 : ''}</span>${esc(x.label)}</button>`; }).join('');
  return `<div class="ptext">Next steps</div>${open ? `<small class="nlater">${icon('info')}Pubbi carried on with other work. These still wait for you.</small>` : ''}${done ? `<div class="ndones">${done}</div>` : ''}`
    + (open ? `<small class="dim nhint">${pick.length ? (busyNow ? `They wait in the queue in this order and start after the current reply.` : pick.length > 1 ? `Number 1 starts now, the rest wait in the queue in this order.` : `It starts now.`) : 'Click the ones you want, in the order to do them.'}</small><div class="nsteps">${pills}</div>`
      + `<div class="btnrow nend"><button class="btn ghost" data-do="skip" data-tip="Let these go">${icon('x')}Not now</button><button class="btn primary" data-do="go"${pick.length ? '' : ' disabled'}>${icon('check')}Confirm${pick.length > 1 ? ` ${pick.length}` : ''}</button></div>` : ''); };
async function nextPress(d, ev) { const b = ev.target.closest('[data-do]'), e = d._e, pid = d.dataset.pid; if (!b || !ev.isTrusted || !e || b.disabled) return;
  const redraw = () => { saveLog(pid); d.innerHTML = nextHtml(e); d.classList.toggle('open', nextOpen(e)); };
  if (b.dataset.do === 'pick') { const k = +b.dataset.k, p = e.pick ||= [], i = p.indexOf(k); if (i >= 0) p.splice(i, 1); else p.push(k); return redraw(); }
  if (b.dataset.do === 'skip') { e.steps.forEach((x, k) => { if (!e.got?.[k]) (e.got ||= {})[k] = 'Not now.'; }); delete e.pick; return redraw(); }
  if (b.dataset.do !== 'go') return;
  const p = (e.pick || []).filter(k => e.steps[k] && !e.got?.[k]); if (!p.length) return;
  let started = false;
  p.forEach((k, i) => { const x = e.steps[k]; const text = x.task.toLowerCase().includes(x.label.toLowerCase()) ? x.task : `${x.label}: ${x.task}`; /* the bubble starts with the name you clicked, not only the AI's wording of it */
    if (!i && !busy[pid] && !RESTARTING) { sendNow(pid, {text, atts: []}); started = true; (e.got ||= {})[k] = 'Started.'; }
    else { (queue[pid] ||= []).push({text, atts: []}); (e.got ||= {})[k] = `In the queue as number ${started ? i : i + 1}.`; } });
  e.steps.forEach((x, k) => { if (!e.got?.[k]) e.got[k] = 'Not now.'; });
  delete e.pick; if (pid === cur) drawQueue(); keepDraft(pid, true); redraw();
  toast(started ? (p.length > 1 ? `Started: ${e.steps[p[0]].label}. ${p.length - 1} more wait in the queue.` : `Started: ${e.steps[p[0]].label}.`) : `${p.length} in the queue: ${p.length > 1 ? 'they start' : 'it starts'} after the current reply.`, 'ok'); }
function partFill(b) { const h = b._e ? (b._e.part === 'connect' ? conHtml : b._e.part === 'fill' ? fillHtml : b._e.part === 'judge' ? judgeHtml : doHtml)(b._e, b.dataset.pid) : partHtml(b.dataset.part, b.dataset.pid); if (b._h === h || b._h && b.matches(':focus-within') && /^(INPUT|SELECT|TEXTAREA)$/.test(document.activeElement.tagName)) return; b._h = h; b.innerHTML = h; }
const partsDraw = () => { if (cur && !document.hidden) [...$('log').querySelectorAll('.part .pbody')].filter((b, i, l) => i >= l.length - 4 || b._e && !b._e.did).forEach(partFill); };
setInterval(partsDraw, 1000);
