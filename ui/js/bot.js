// Pubbi: stands at the end of the chat, shows what is going on (mood) and gives the notifications in his bubble.
// Editor and Terminal view, an open dialog or a scrolled-up chat: the normal toasts and the bell card do it instead.
const botSin = Math.sin, PAUSED = {}, BOTN = []; // pid → limit ends (unix s); notifications in the bubble now
let BOTM = 'Idle', BOTP = null, BOTLOOK = [0, 0], BOTBLINK = 0, BOTPOKE = 0, BOTLIST = false, BOTEND = true, BOTERR = 0, BOTDONE = 0, BOTYOURS = 0, BOTTALK = [0, 0], BOTKEY = 0, BOTSEEN = Date.now(), BOTHTML = null, BOTWAS = '', BOTTOLD = 0, BOTHOV = false;
const botOn = () => LOOK.bot !== false && typeof cur !== 'undefined' && !!cur;
const botEl = () => $('onbbot') || $('botsvg'); // onboarding: he stands there
const botVisible = () => { if (!botOn() || $('onb') || $('botrow').hidden || document.querySelector('dialog[open]')) return false;
  const l = $('log').getBoundingClientRect(), r = $('botsvg').getBoundingClientRect(); return r.height > 0 && r.top + r.height / 2 < l.bottom && r.bottom > l.top; };
// h = which hands he uses now (left, right): the others are not shown; hands = [x, y]; eye = open | up | focus | wide | happy | worry | closed; t in seconds
const botPen = t => { const q = (t * .6) % 4.6, n = Math.floor(q), f = q % 1; return n > 3 ? [150, 138] : [106 + 40 * f + botSin(t * 23) * 2, 140 + n * 2 + botSin(t * 29) * 2.5]; };
const BOTMOOD = {
  Idle: {eye: 'open', f: t => [botSin(t * 2) * 2.4, -3, [40, 154 + botSin(t * 2 + 1) * 5], [230, 122 + botSin(t * 2 + 2) * 5]]},
  Listening: {eye: 'open', f: t => [botSin(t * 2) * 1.2, 5, [42, 154], [222, 66 + botSin(t * 3) * 3]]},
  Thinking: {h: [0, 1], eye: 'up', f: t => [botSin(t * 1.6) * 2, -5 + botSin(t * 1.6) * 2, [42, 154], [152 + botSin(t * 5) * 3, 162 + botSin(t * 5) * 3]]},
  Speaking: {eye: 'open', talk: 1, f: t => [botSin(t * 2.4) * 2.4, -2, [36, 148], [230, 112 + botSin(t * 4) * 8]]},
  Noting: {h: [1, 1], eye: 'open', pad: 1, f: t => [-9 + botSin(t * 2), 2, [80, 186], botPen(t)]},
  Working: {h: [.72, .72], eye: 'focus', keys: 1, f: t => { const l = botType(t, 0), r = botType(t, 1); return [-10 + (l[2] >= 0 || r[2] >= 0 ? 2 : 0), botSin(t * 2.2) * 1.5, l.slice(0, 2), r.slice(0, 2)]; }},
  Asking: {h: [0, 1], eye: 'open', f: t => [botSin(t * 2.4) * 2.4, -2, [36, 148], [230, 112 + botSin(t * 4) * 8]]},
  Yours: {h: [0, 1], eye: 'wide', point: 1, f: t => [botSin(t * 3) * 2, 3, [40, 152], [234 + botSin(t * 6) * 6, 92]]},
  Done: {h: [1, 1], eye: 'happy', stars: 1, f: t => [-Math.abs(botSin(t * 5)) * 11, botSin(t * 5) * 3.6, [32, 40 + botSin(t * 10) * 9], [220, 36 - botSin(t * 10) * 9]]},
  Nervous: {h: [.8, .8], eye: 'worry', sweat: 1, f: t => [2 + botSin(t * 31) * 1.1, botSin(t * 27) * 1.3, [104 + botSin(t * 24) * 3, 146 + botSin(t * 19) * 3], [150 - botSin(t * 22) * 3, 146 - botSin(t * 17) * 3]]},
  Asleep: {eye: 'closed', zz: 1, f: t => [6 + botSin(t * 1.2) * 2.4, -7, [54, 174], [196, 172]]},
  News: {h: [0, 1], eye: 'happy', f: t => [botSin(t * 2.4) * 2.4, 2, [40, 152], [230, 78 + botSin(t * 8) * 12]]},
  // in the page, at a control: his right hand up with a stick that pokes it (the stick is drawn toward the top right: mirrored in the page, toward the control)
  Poking: {h: [.8, .9], eye: 'focus', stick: 1, f: t => [botSin(t * 2) * 1.5, 3, [44, 158], [222, 122]]},
  // in the page, taking a picture of all of it: both hands on a camera in front of him; it flashes for each picture
  Camera: {h: [.9, .9], eye: 'focus', cam: 1, f: t => [botSin(t * 1.4) * 1.2, 0, [84, 144], [168, 144]]},
  // reading files: a blank file held low in his left hand, under the magnifying glass in his right over his open eye, the other eye shut; news waits (no raised hand, no count)
  Reading: {h: [1, 1], eye: 'peek', lens: 1, f: t => [botSin(t * 1.5) * 1.5, -3, [140, 188 + botSin(t * 1.5) * 3], [214, 150]]},
  // in the page, working the browser: his right hand on a mouse that glides about and clicks now and then
  Browsing: {h: [.8, .8], eye: 'focus', mouse: 1, f: t => [botSin(t * 2) * 1.5, 2, [44, 158], [214 + botSin(t * 1.7) * 9, 168 + botSin(t * 2.3) * 4 + (t * .45 % 1 > .9 ? 3 : 0)]]}};
// round, about 164 units wide; w = how much the outline wobbles: almost not at rest, an uneven blob while he works
const botBlob = (t, w) => { const N = 14, a = .012 * w, p = Array.from({length: N}, (_, i) => { const q = i / N * 2 * Math.PI, r = 84 * (1 + a * (.55 * botSin(2 * q + t * 1.3) + .3 * botSin(3 * q - t * 1.7 + 1) + .25 * botSin(5 * q + t * 2.3 + 2)));
    return [126 + Math.cos(q) * r, 98 + Math.sin(q) * r]; }), g = i => p[(i + N) % N], f = n => n.toFixed(1);
  return 'M' + f(p[0][0]) + ' ' + f(p[0][1]) + p.map((_, i) => { const [a0, b0] = g(i - 1), [a1, b1] = g(i), [a2, b2] = g(i + 1), [a3, b3] = g(i + 2);
    return `C${f(a1 + (a2 - a0) / 6)} ${f(b1 + (b2 - b0) / 6)} ${f(a2 - (a3 - a1) / 6)} ${f(b2 - (b3 - b1) / 6)} ${f(a2)} ${f(b2)}`; }).join('') + 'Z'; };
// Pubbi is the app icon (assets/icon.svg): a round body and two tall rounded eyes. Drawn as a ball: the eyes sit on its front at ±28°
// and he turns (yaw) and nods (pitch), so an eye near the edge narrows and slides out of sight behind him. Rest = the icon's pose (yaw 22).
const BOTR = 84, BOTYAW0 = 22, rad = d => d * Math.PI / 180;
// where a point on him (lon, lat in degrees) lands now → [x, y, how wide it looks 0..1, how tall it looks, in front]
const botAt = (lon, lat, yaw, pitch) => { const a = rad(lon + yaw), b = rad(lat), p = rad(pitch), x = Math.cos(b) * Math.sin(a), y0 = Math.sin(b), z0 = Math.cos(b) * Math.cos(a),
  y = y0 * Math.cos(p) - z0 * Math.sin(p), z = y0 * Math.sin(p) + z0 * Math.cos(p), c = Math.cos(a);
  return [126 + BOTR * x, 98 + BOTR * y, c > 0 ? c ** .6 : 0, Math.max(.3, Math.sqrt(Math.max(0, 1 - y * y))) ** .5, z > .02]; };
// the eyes say everything by height, tilt and shape; open = the icon's own (25 × 39, corners 6)
const botEyes = (k, yaw, pitch) => [-28, 28].map(lon => { const s = lon > 0 ? 1 : -1, [x, y, fx, fy, front] = botAt(lon, k === 'up' ? -24 : -14, yaw, pitch);
  if (!front || fx < .04) return '';
  const at = (r = 0) => `transform="translate(${x.toFixed(1)} ${y.toFixed(1)}) rotate(${r}) scale(${fx.toFixed(3)} ${fy.toFixed(3)})"`, box = (w, h, r = 0, c = 6.4) => `<rect x="${-w / 2}" y="${-h / 2}" width="${w}" height="${h}" rx="${Math.min(c, w / 2, h / 2)}" class="be" ${at(r)}/>`;
  return k === 'happy' ? `<path d="M-14 7q14 -22 28 0" class="bl" ${at()}/>` : k === 'closed' || k === 'peek' && s < 0 ? box(30, 7) : k === 'peek' ? box(32, 50, 0, 9) : k === 'focus' ? box(24, 30, s * 6) : k === 'worry' ? box(22, 34, -s * 14, 11) : k === 'wide' ? box(29, 47, 0, 10) : box(25.5, 38.6, k === 'up' ? -4 : 0); }).join('');
// how he moves: springs, so a turn overshoots and settles; a fast turn makes him dip and squash, a new mood makes him hop; now and then a full turn
const BOTS = {yaw: BOTYAW0, vy: 0, pitch: 0, vp: 0, dip: 0, vd: 0, spin: 0, t: 0, next: 0, mood: '', gl: [0, 0], glNext: 0, shake: 0};
// clicked: squished, then he shakes his head (no, no, no) for a second
const botShake = t => { const q = BOTS.shake - t; return q > 0 && q < 1.1 ? botSin(q * 19) * 34 * Math.min(1, q * 2.5) : 0; };
const botSpin = (n = 1) => { BOTS.spin += 360 * n * (Math.random() < .5 ? 1 : -1); BOTS.vd -= 60; };
function botMove(t, yawGoal, pitchGoal, still) { const S = BOTS, dt = Math.min(.05, Math.max(0, t - S.t)); S.t = t;
  if (still) { Object.assign(S, {yaw: yawGoal, pitch: pitchGoal, vy: 0, vp: 0, dip: 0, vd: 0, spin: 0}); return S; }
  if (S.mood !== BOTM) { if (S.mood) S.vd -= 110; S.mood = BOTM; } // a little hop into the new mood
  if (/Idle|Listening/.test(BOTM) && t > S.next) { if (S.next) botSpin(); S.next = t + 18 + Math.random() * 24; }
  // nobody pointing for a while: he looks around by himself, now here, now there
  const idle = /Idle|Listening|Asking|News/.test(BOTM) && Date.now() - BOTSEEN > 4000;
  if (!idle) S.gl = [0, 0]; else if (t > S.glNext) { S.gl = Math.random() < .3 ? [0, 0] : [(Math.random() * 2 - 1) * 70, (Math.random() * 2 - 1) * 12]; S.glNext = t + 2.2 + Math.random() * 3.5; }
  pitchGoal += S.gl[1];
  const goal = yawGoal + S.gl[0] + S.spin, spring = (x, v, g, k, c) => v + (k * (g - x) - c * v) * dt;
  S.vy = spring(S.yaw, S.vy, goal, 38, 7.5); S.yaw += S.vy * dt;
  S.vp = spring(S.pitch, S.vp, pitchGoal, 60, 9); S.pitch += S.vp * dt;
  S.vd = spring(S.dip, S.vd, Math.min(12, Math.abs(S.vy) * .025), 110, 9); S.dip += S.vd * dt;
  if (S.spin && Math.abs(S.yaw - goal) < 2 && Math.abs(S.vy) < 20) { S.yaw -= S.spin; S.spin = 0; } // the turn is over: back to the same angle, unwound
  return S; }
// talking = separate shapes that cut from one to the next, 9 a second
const BOTSAID = ['', [22, 20], [30, 9], [13, 13], '', [20, 12], [22, 20], '', [13, 13], [30, 9], [22, 20], '', '', [20, 12], [13, 13], [22, 20], ''];
const botMouth = (t, yaw, pitch) => { const m = BOTSAID[Math.floor(t * 9) % BOTSAID.length], [x, y, fx, fy, front] = botAt(0, 24, yaw, pitch);
  return m && front && fx > .04 ? `<rect x="${-m[0] / 2}" y="${-m[1] / 2}" width="${m[0]}" height="${m[1]}" rx="${Math.min(...m) / 2}" class="be" transform="translate(${x.toFixed(1)} ${y.toFixed(1)}) scale(${fx.toFixed(3)} ${fy.toFixed(3)})"/>` : ''; };
const botPencil = (x, y) => `<g transform="translate(${x} ${y}) rotate(52) translate(0 10)"><rect x="-6" y="-50" width="12" height="46" fill="#ffb84d"/><rect x="1" y="-50" width="5" height="46" fill="#f09a2e"/><path d="M-6 -50v-5a6 6 0 0 1 12 0v5Z" fill="#ff8f9c"/><path d="M1 -50v-10.500a6 6 0 0 1 5 5.500v5Z" fill="#ec7585"/></g>`;
// the mouse under his hand in the page: body, the line between its buttons; the left one lights while he clicks
const botMouse = (x, y, t) => { const click = t * .45 % 1 > .9;
  return `<g transform="translate(${x.toFixed(1)} ${(y + 16).toFixed(1)})"><rect x="-18" y="-24" width="36" height="50" rx="18" fill="#cfd3e6"/><path d="M-18 -4h36M0 -24v20" stroke="#8d93b0" stroke-width="2.5"/>${click ? '<path d="M-16 -6v-4a16 16 0 0 1 14 -12v16Z" fill="#f66994"/>' : ''}</g>`; };
// the stick: from his hand up toward the control, thrust out and back about twice a second (the hand goes with it)
const BOTSTICK = [78, -90].map(v => v / Math.hypot(78, 90)), botThrust = t => Math.max(0, botSin(t * 13)) ** 2 * 16;
const botStick = (x, y, t) => { const [ux, uy] = BOTSTICK, k = botThrust(t), x0 = x + ux * k, y0 = y + uy * k, x1 = x0 + ux * 118, y1 = y0 + uy * 118;
  return `<path d="M${(x0 - ux * 14).toFixed(1)} ${(y0 - uy * 14).toFixed(1)}L${x1.toFixed(1)} ${y1.toFixed(1)}" stroke="#8a5a2b" stroke-width="8" stroke-linecap="round"/><path d="M${(x0 + ux * 50).toFixed(1)} ${(y0 + uy * 50).toFixed(1)}l7 -2" stroke="#8a5a2b" stroke-width="5" stroke-linecap="round"/><circle cx="${x1.toFixed(1)}" cy="${y1.toFixed(1)}" r="5" fill="#b07a45"/>`; };
// the camera in front of him: body, lens, the flash on top; f = 0..1 how bright the flash is now (a burst of rays, then gone)
const botCam = f => `<g><rect x="92" y="103" width="22" height="12" rx="3" fill="#3a3f5c"/><rect x="80" y="111" width="92" height="60" rx="12" fill="#4a5075"/><rect x="80" y="111" width="92" height="14" rx="7" fill="#5c6390"/>`
  + `<circle cx="132" cy="142" r="22" fill="#2a2e45"/><circle cx="132" cy="142" r="14" fill="#6b8fd6"/><circle cx="127" cy="137" r="4.5" fill="#fff" opacity=".7"/><rect x="94" y="105" width="18" height="8" rx="2" fill="${f > 0 ? '#fff' : '#c4caff'}"/>`
  + (f > 0 ? `<g opacity="${f.toFixed(2)}"><circle cx="103" cy="109" r="${(22 + 44 * (1 - f)).toFixed(1)}" fill="#fffbe0" opacity=".9"/>${[0, 45, 90, 135, 180, 225, 270, 315].map(a => `<path d="M0 -34V-74" stroke="#ffe066" stroke-width="8" stroke-linecap="round" transform="translate(103 109) rotate(${a}) scale(${(.6 + .6 * (1 - f)).toFixed(2)})"/>`).join('')}</g>` : '') + '</g>';
// what the AI does in the page now (events.js webdo): poke | shot, since when, and the last flash
let BOTWEB = {k: '', t: 0, flash: 0};
// the file he reads: a blank page with a folded corner, bottom left at his hand, tipped a little and swaying
const botDoc = (x, y, t) => `<g transform="translate(${x.toFixed(1)} ${y.toFixed(1)}) rotate(${(6 + botSin(t * 1.5) * 3).toFixed(1)}) scale(.8) translate(-8 -86)"><path d="M0 0h48l20 20v66H0Z" fill="#fdfcf8" stroke="#b9bccb" stroke-width="4" stroke-linejoin="round"/><path d="M48 0v20h20" fill="#e4e6ee" stroke="#b9bccb" stroke-width="4" stroke-linejoin="round"/></g>`;
// the magnifying glass over his open eye (x, y): a glinting lens, the handle down to his hand; returns [svg, where the hand goes]
const botLens = (x, y, t) => { const a = rad(52 + botSin(t * 1.2) * 4), r = 34, hx = x + Math.cos(a) * (r + 46), hy = y + Math.sin(a) * (r + 46);
  return [`<path d="M${(x + Math.cos(a) * r).toFixed(1)} ${(y + Math.sin(a) * r).toFixed(1)}L${hx.toFixed(1)} ${hy.toFixed(1)}" stroke="#8a5a2b" stroke-width="11" stroke-linecap="round"/>`
    + `<circle cx="${x.toFixed(1)}" cy="${y.toFixed(1)}" r="${r}" fill="#cfe6ff" fill-opacity=".22" stroke="#3a3f5c" stroke-width="8"/><path d="M${(x - 20).toFixed(1)} ${(y - 8).toFixed(1)}a21 21 0 0 1 14 -14" stroke="#fff" stroke-width="5" stroke-linecap="round" fill="none" opacity=".8"/>`, hx, hy]; };
const BOTPAD = '<g transform="rotate(-3 126 176)"><rect x="90" y="139" width="72" height="20" rx="4" fill="#fff"/><rect x="82" y="144" width="88" height="68" rx="10" fill="#d98e4a"/><path d="M82 188q50 14 88 -14v28a10 10 0 0 1 -10 10h-68a10 10 0 0 1 -10 -10Z" fill="#c67d3c"/><rect x="109" y="134" width="34" height="15" rx="6" fill="#5c6390"/><path d="M109 143h34a6 6 0 0 1 -6 6h-22a6 6 0 0 1 -6 -6Z" fill="#494f78"/></g>';
// the keyboard faces the bot: a few chunky keys, the big space bar on his side. [x, y, width], space first
const BOTKB = [[78, 176, 96], [49, 176, 24], [179, 176, 24], ...[0, 1, 2, 3, 4, 5].map(i => [49 + i * 26, 197, 24])], BOTSIDE = [[1, 3, 4, 5], [2, 6, 7, 8]]; // the keys each hand reaches, besides space
// every press its own key, by chance; space comes up most. A hand moves over, presses, lifts → [x, y, the key held down or -1]
const botRnd = n => { const v = botSin(n * 127.1 + 11.7) * 43758.5453; return v - Math.floor(v); };
const botType = (t, hand) => { const q = t * 3.6 + hand * .5, n = Math.floor(q), f = q % 1, c = botRnd(n * 2 + hand), k = c < .34 ? 0 : BOTSIDE[hand][Math.floor((c - .34) / .66 * 4)], [x, y, w] = BOTKB[k], rest = botRnd(n * 2 + hand + 500) < .14, dn = !rest && f > .45 && f < .85;
  return [k ? x + w / 2 : hand ? 150 : 102, y - (dn ? 5 : rest ? 14 : 20), dn ? k : -1]; };
const botKeys = held => '<rect x="38" y="168" width="176" height="54" rx="15" fill="#23263c"/><rect x="38" y="168" width="176" height="48" rx="15" fill="#363b5a"/>'
  + BOTKB.map(([x, y, w], i) => { const d = held.includes(i); return `<rect x="${x}" y="${y + 3}" width="${w}" height="14" rx="6" fill="#565d8c"/><rect x="${x}" y="${y + (d ? 3 : -1)}" width="${w}" height="14" rx="6" fill="${d ? '#c4caff' : '#8c94c4'}"/>`; }).join('');
function botDraw(t) {
  // in the page (pvPub) he works the browser or points, never shows news; the chat keeps a dashed outline of him meanwhile
  const pg = $('botrow').classList.contains('inpage'), now0 = Date.now(), mood = pg ? (BOTYOURS > now0 ? 'Yours' : now0 - BOTWEB.t < 2500 ? (BOTWEB.k === 'shot' ? 'Camera' : 'Poking') : 'Browsing') : BOTM; // pointing outranks news there; a stick or a camera for 2.5 s after each step
  const m = BOTMOOD[mood], [gy, gt, gl, gr] = m.f(t * .7), bell = !pg && NURG() > 0 && !BOTLIST, held = bell && !m.keys && !m.pad && !m.sweat && !m.lens, goal = [gy, gt, ...(held ? [36, 40 - Math.abs(botSin(t * 5)) * 7 * Math.max(0, botSin(t * 1.1))] : gl), ...gr, held ? 1 : m.h?.[0] || 0, m.h?.[1] || 0], still = !LOOK.motion || matchMedia('(prefers-reduced-motion: reduce)').matches;
  BOTP = BOTP && !still ? BOTP.map((v, i) => v + (goal[i] - v) * (m.keys ? .5 : .25)) : goal;
  const [y, tilt, lx, ly, rx, ry, hl, hr] = BOTP, poke = BOTPOKE > t, prop = m.keys || m.pad, dy = prop ? 0 : y, look = pg ? [6, m.mouse ? 2 : 0] /* toward the page he works on: it's on his right */ : m.lens ? [-2, 2] : m.zz ? [0, 2] : m.sweat ? [botSin(t * 2.3) > 0 ? 6 : -6, 1] : prop ? [BOTLOOK[0] * .25, 2] : BOTLOOK, sq = poke ? 1 - .22 * Math.cos((.9 - BOTPOKE + t) * 14) * Math.exp(-(.9 - BOTPOKE + t) * 4) : 1 /* clicked: flat at once, then wobbles back */;
  const hand = (x, yy, n, p) => n < .05 ? '' : `<g transform="translate(${x.toFixed(1)} ${yy.toFixed(1)}) scale(${n.toFixed(2)})" class="bh">${p === 'up' ? '<path d="M-1 -10V-27a8.5 8.5 0 0 1 17 0V-10Z" transform="rotate(14)"/>' : p ? '<path d="M0 -20h24a7 7 0 0 1 0 14H0Z"/>' : ''}<circle r="20"/></g>`;
  const eye = t < BOTBLINK && m.eye !== 'happy' ? 'closed' : m.eye, STAR = 'M0 -13Q2 -2 13 0Q2 2 0 13Q-2 2 -13 0Q-2 -2 0 -13Z';
  // news: his left hand up, finger raised for attention; red dots (the count) rise from the fingertip like bubbles and fade
  const num = (x, yy) => `<circle cx="${x}" cy="${yy}" r="26" fill="#e5484d"/><text x="${x}" y="${yy + 10}" text-anchor="middle" font-size="28" font-weight="800" fill="#fff">${NURG() > 9 ? '9+' : NURG()}</text>`;
  const bub = (x, yy) => { const q = still ? .3 : (t % 4.5) / 2.8; if (q > 1) return ''; const a = q < .12 ? q / .12 : 1 - ((q - .12) / .88) ** 1.6, r = 25 + q * 5, bx = x + botSin(q * 7) * 9 * q, by2 = yy - 24 - q * 56; // one dot at a time, every 4.5 s
    return `<g opacity="${a.toFixed(2)}"><circle cx="${bx.toFixed(1)}" cy="${by2.toFixed(1)}" r="${r.toFixed(1)}" fill="#e5484d"/><text x="${bx.toFixed(1)}" y="${(by2 + r * .38).toFixed(1)}" text-anchor="middle" font-size="${(r * 1.1).toFixed(1)}" font-weight="800" fill="#fff">${NURG() > 9 ? '9+' : NURG()}</text></g>`; };
  // he turns toward what he looks at (cursor: up to ±63°), nods with it; dips and leans into a fast turn, then springs back
  const lk = !pg && /^(Thinking|Working|Noting|Speaking|Listening)$/.test(mood) ? .3 : 1 /* busy: a glance at you, not a chase */, S = botMove(t, BOTYAW0 + look[0] * lk * (look[0] > 0 ? 4.5 : 9) /* he rests turned right: half as far that way */, -look[1] * lk * 3.5, still), by = y + S.dip, sy = sq * (1 - S.dip * .007), lean = tilt + Math.max(-7, Math.min(7, S.vy * .012));
  const el = botEl(), body = botBlob(poke ? t * 5 : t, poke ? 6 : m.keys || m.pad || m.sweat || mood === 'Thinking' ? 5 : 1), clip = 'bc-' + el.id;
  const art = `<ellipse cx="126" cy="206" rx="${(72 + by * .8 - S.dip).toFixed(1)}" ry="7" fill="currentColor" opacity=".13"/>
    <g transform="translate(0 ${by.toFixed(1)}) rotate(${lean.toFixed(1)} 126 100) translate(126 182) scale(${(2 - sy).toFixed(3)} ${sy.toFixed(3)}) translate(-126 -182)"><clipPath id="${clip}"><path d="${body}"/></clipPath><path d="${body}" class="bb"/><g clip-path="url(#${clip})">${botEyes(eye, S.yaw + botShake(t), S.pitch)}${m.talk && !still ? botMouth(t, S.yaw + botShake(t), S.pitch) : ''}</g></g>
    ${m.lens ? (() => { const e = botAt(28, -14, S.yaw + botShake(t), S.pitch), [g, hx, hy] = botLens(e[0], e[1] + by, t); return botDoc(lx, ly + dy, t) + hand(lx, ly + dy, hl) + g + hand(hx, hy, hr); })() : m.pad ? botPencil(rx, ry) + hand(rx, ry, hr) + BOTPAD + hand(lx, ly, hl) + (bell ? num(202, 4) : '') : (m.keys ? botKeys([0, 1].map(h => botType(t * .7, h)[2])) : '') + (m.cam ? botCam(Math.max(0, 1 - (now0 - BOTWEB.flash) / 450)) : '') + hand(lx, ly + dy, hl, held && 'up') + (held ? bub(lx + 16, ly + dy - 34) : bell ? num(202, 4) : '') + (m.mouse ? botMouse(rx, ry + dy, t) : '') + (m.stick ? botStick(rx, ry + dy, t) : '') + hand(rx + (m.stick ? BOTSTICK[0] * botThrust(t) : 0), ry + dy + (m.stick ? BOTSTICK[1] * botThrust(t) : 0), hr, m.point)}
    ${m.sweat && !still ? [[62, 28, 0], [196, 36, .5]].map(([x, yy, o]) => { const q = (t * .8 + o) % 1; return `<path d="M0 -11C6 -2 8 2 8 6a8 8 0 0 1 -16 0C-8 2 -6 -2 0 -11Z" fill="#7cc4ff" transform="translate(${x + (x < 126 ? -10 : 10) * q} ${yy + q * 46})" opacity="${1 - q * q}"/>`; }).join('') : ''}${m.stars ? [[40, -18, 1.1], [214, -24, .8], [126, -30, .7]].map(([x, yy, s], i) => `<path d="${STAR}" class="bs" transform="translate(${x} ${yy + botSin(t * 4 + i) * 6}) scale(${s + botSin(t * 6 + i) * .15})"/>`).join('') : ''}${m.zz && !still ? [0, 1].map(i => { const q = (t * .25 + i / 2) % 1; return `<text x="${196 + q * 30}" y="${52 - q * 50}" font-size="${40 + q * 22}" font-weight="800" class="bb" opacity="${1 - q}">z</text>`; }).join('') : ''}`;
  // in the page the drawing goes there (pvPub); the chat shows where he stood, dashed, until he is back
  PUBDRAW = art;
  const html = pg ? botGhost() : art;
  if (el._h !== html) el.innerHTML = el._h = html;
  pvPub();
}
// Over the preview he is drawn inside the page itself (like the browser cursor, browser.rs PUBO): a native view covers any HTML,
// and cut-outs can't be smoothed. The page gets his drawing, the colours and his bubble as plain text (never HTML), about 12 times a second.
// his outline, dashed, at rest: what the chat shows while he is in the page
let BOTGHOST = '', PUBDRAW = '';
const botGhost = () => BOTGHOST ||= `<path d="${botBlob(0, 1)}" fill="none" stroke="currentColor" stroke-width="5" stroke-dasharray="14 11" stroke-linecap="round" opacity=".4"/>`;
let PUBAT = 0, PUBSVG = '', PUBTXT = null, PUBCSS = '', PUBPID = '', PUBWORK = 0; // PUBWORK: the AI's last step in the browser (events.js webwork)
// a puff of smoke where he just vanished
function botPuff(el) { const r = el.getBoundingClientRect(); if (!r.width) return;
  const p = document.createElement('div'); p.className = 'puff'; p.style.left = r.left + r.width / 2 + 'px'; p.style.top = r.top + r.height * .55 + 'px';
  p.innerHTML = '<i></i>'.repeat(7); document.body.append(p); setTimeout(() => p.remove(), 900); }
function pvPub(force) {
  // one Pubbi: while a page shows in the preview he lives in it, and the chat one hides. Beside the chat (preview mode) he stays in the
  // chat, where he is smooth and can be pressed, and goes into the page only to point at something or while the AI works there
  const inPage = !PVSIDE || BOTYOURS > Date.now() || Date.now() - PUBWORK < 8000;
  const on = botOn() && inPage && !!$('web') && !$('web').classList.contains('away') && (PVFLOAT || webSeen()), now = performance.now();
  if (on && !$('botrow').classList.contains('inpage')) botPuff($('botsvg')); // off into the page: a puff where he stood
  $('botrow').classList.toggle('inpage', on);
  if (!on) { if (PUBPID) { call('web_pub', {pid: PUBPID, s: null}).catch(() => {}); PUBPID = ''; PUBSVG = PUBCSS = ''; PUBTXT = null; } return; }
  if (!force && now - PUBAT < 33) return; PUBAT = now;
  const cs = getComputedStyle($('botsvg')), v = n => cs.getPropertyValue(n).trim(), bb = $('botbub'); // his colours live on the chat, not the root
  const css = `.bb{fill:${v('--pbody')}}.bh{fill:color-mix(in srgb,${v('--pbody')} 84%,#000)}.bs{fill:${v('--pubbi')}}.be{fill:${v('--peye')}}.bl{fill:none;stroke:${v('--peye')};stroke-width:11;stroke-linecap:round}svg{color:${v('--text')}}text{font-family:"Nunito Sans","Segoe UI",system-ui,sans-serif}.bub{background:${v('--card')};color:${v('--text')};border-color:${v('--line')}}`;
  const svg = PUBDRAW, txt = bb.classList.contains('off') || BOTLIST || BOTN.length ? '' : /* news stays in the chat */ $('bottext').innerText.trim().slice(0, 400), s = {};
  if (svg !== PUBSVG || PUBPID !== cur) s.svg = PUBSVG = svg;
  if (txt !== PUBTXT || PUBPID !== cur) { s.text = PUBTXT = txt; s.cloud = bb.classList.contains('cloud'); }
  if (css !== PUBCSS || PUBPID !== cur) s.css = PUBCSS = css;
  if (PUBPID && PUBPID !== cur) call('web_pub', {pid: PUBPID, s: null}).catch(() => {});
  PUBPID = cur; if (Object.keys(s).length) call('web_pub', {pid: cur, s}).catch(() => {});
}
setInterval(() => { PUBSVG = PUBCSS = ''; PUBTXT = null; pvPub(true); }, 1500); // a page that loaded since lost him: sent whole again now and then
// an error of the app or of the whole turn (not of one step, the AI handles those) that nothing came after: he says so
const botTrouble = () => { const l = (logs[cur] || []).slice(-30), i = l.findLastIndex(e => e.kind === 'user' || e.kind === 'claude' || e.kind === 'err' && !e.result_of), e = l[i]; return e?.kind === 'err' && !e.old && !e.seen ? e : null; };
// a mood stays 3 s and a new one must last a moment itself: quick changes are skipped, the newest one follows.
// What the user asked for or must see (News, Asking, Yours) comes and goes at once
const BOTANIM = /^(Idle|Listening|Thinking|Speaking|Noting|Working|Done|Nervous|Asleep)$/; let BOTSINCE = 0, BOTWANT = ['', 0], BOTPID = '';
function botNext(now) { const w = botMood(); if (w !== BOTWANT[0]) BOTWANT = [w, now];
  if (w === BOTM) return; const soft = BOTANIM.test(w) && BOTANIM.test(BOTM) && BOTPID === cur;
  if (soft && (now - BOTSINCE < 3000 || BOTM !== 'Idle' && now - BOTWANT[1] < 500)) return;
  BOTM = w; BOTSINCE = now; BOTPID = cur; }
// what he shows now: the most important thing first
function botMood() {
  const now = Date.now(), p = P(), l = (logs[cur] || []).slice(-60);
  if (BOTLIST || BOTN.length) return 'News';
  if (BOTYOURS > now) return 'Yours';
  if (busy[cur] && l.some(e => e.kind === 'ask' && !e.done && !e.old && !e.denied) || p?.questions?.length && !busy[cur]) return 'Asking';
  if (!$('handpill').hidden) return 'Noting';
  if (BOTERR > now || !busy[cur] && botTrouble()) return 'Nervous';
  if (busy[cur]) { const n = (live[cur] || '').length; if (n !== BOTTALK[0]) BOTTALK = [n, n ? now : 0];
    return now - BOTTALK[1] < 900 ? 'Speaking' : /^Running: (?:↳ )?(Read|Grep|Glob|LS|NotebookRead)\b/.test(doing[cur]?.text || '') ? 'Reading' : /^Running/.test(doing[cur]?.text || '') ? 'Working' : 'Thinking'; }
  if (BOTDONE > now) return 'Done';
  if (RESTARTING || (PAUSED[cur] || 0) > now / 1e3) return 'Asleep';
  if (now - BOTKEY < 2500) return 'Listening';
  return now - BOTSEEN > 6e5 ? 'Asleep' : 'Idle';
}
// "Running: Edit src/app.js" → "Editing app.js": what it means, not the tool's name
const botDoing = s => { const [, tool, rest] = s.match(/^Running: (?:↳ )?(\S+)\s*(.*)$/) || [, '', s], file = rest.split(/[\\/]/).pop().trim(), w = {Read: ['Reading', file], Edit: ['Editing', file], MultiEdit: ['Editing', file], Write: ['Writing', file], NotebookEdit: ['Editing', file],
    Grep: ['Searching the code', ''], Glob: ['Looking through the files', ''], WebFetch: ['Reading a web page', ''], WebSearch: ['Searching the web', ''], Task: ['A helper is on it', ''], Agent: ['A helper is on it', ''], Bash: ['Running', rest], PowerShell: ['Running', rest], TodoWrite: ['Planning', ''], Skill: ['Using the skill', rest]}[tool]
    || (/browser/.test(tool) ? ['Using the Browser tab', ''] : /^mcp__/.test(tool) ? ['Using', tool.split('__')[1].replace(/_/g, ' ')] : ['Working', '']);
  return w[1] ? `${w[0]} ${w[1]}` : w[0]; };
// what he thinks while he works (simple view): never part of the log. Thinking uses its own, Working all of them
const THINKS = `Hmm...|Maybe...|What if I...|Let me think...|I wonder...|Wait a moment...|So if this is here...|Interesting...|Where was that again?|How about...|Or the other way around?|Let me see...|Now, why is that?|That could work...|There must be a nicer way...|One thing at a time...
Ah! Now I see!|Aha!|Oh, I have an idea!|But what about...|First this, then that...|What would be best here?|Let me look at it again...|Is it that simple?|Almost got it...|It is on the tip of my tongue...|Okay, think, think...|Something is missing...|What did I learn last time?|That reminds me of something...
If I turn it around...|Who put that there? Oh, me.|Big picture first...|Small steps...|Let me sleep on it. Just kidding!|Curious...|And then...|Right, right...|Which one is it?|Could it be...`.split(/[|\n]/);
const WORKS = [...THINKS, ...`This goes here...|Next I should...|Oh, that works!|This is clever...|A little more to the left...|Tap, tap, tap...|There we go!|Neat!|And one of these...|Just a bit more...|Looking good!|Let me tidy this up...|Better double-check that...|Nice and cozy...|Ooh, shiny!|So satisfying...
This bit is fun...|Piece by piece...|Now the tricky part...|Easy does it...|Carefully, carefully...|Where did I put that?|Found it!|That fits!|Snip, snip...|A dash of this...|A pinch of that...|Oh, I like that!|Getting somewhere!|Hold on tight...|Space bar, my favorite!|Let me try that...
Does it still work? Yes!|Much better...|I am on a roll!|Hum-de-dum...|Click, clack...|Almost there...|That will make them smile...|One more time...|Let me polish that...|Up it goes...|And now, the finishing touch...|Beep boop... kidding!|No peeking yet...|That was quick!|Not bad, not bad...|Keep going, little star...`.split(/[|\n]/)];
const WHOOPS = `Whoops, that didn't work!|Oh dear...|Uh-oh...|That was not supposed to happen...|Hmm, not like that...|Oopsie!|Okay, another way then...|Ouch!|Who tripped over that? Me...|Yikes!|Let me fix that...|Nobody saw that, right?|Back up a little...|Oh no, no, no...|Try again, try again...|Well, now I know how not to...|Eek!|That tickled... in a bad way.|Wrong button!|Don't panic, don't panic...`.split('|');
let BOTTH = {t: '', k: '', end: 0}; const BOTTHS = []; // the thought now; the last ones (not again so soon)
// what he is really doing, as thoughts between the others: names in this turn's edits, searches and reads, no AI and no tokens.
// A name new in an edit is "Adding", one already there "Tweaking"/"Modifying"; CSS selectors, searched words, files read.
const BOTIDS = /(?:\bfunction\*?\s+|\bfn\s+|\bdef\s+|\bclass\s+|\bstruct\s+|\benum\s+|\btrait\s+|\binterface\s+|\btype\s+|\bconst\s+|\blet\s+|\bvar\s+|\bstatic\s+)([A-Za-z_$][\w$]{2,40})|^\s*([.#][\w-]{2,30})[^{\n]*\{/gm;
const botIds = t => { const o = []; for (const m of String(t || '').matchAll(BOTIDS)) { const n = m[1] || m[2]; if (!o.includes(n) && !/^(mut|ref|self|this|true|false|null|None)$/.test(n)) o.push(n); } return o; };
const BOTPICK = a => a[Math.floor(Math.random() * a.length)];
let BOTFACT = {n: -1, l: []};
function botFacts() { const l = logs[cur] || []; if (BOTFACT.n === l.length && BOTFACT.pid === cur) return BOTFACT.l;
  const out = [], turn = l.findLastIndex(e => e.kind === 'user'), file = f => String(f || '').split(/[\\/]/).pop();
  for (const e of l.slice(turn + 1).filter(e => e.kind === 'tool' && e.detail).slice(-15)) { const d = e.detail, tool = e.text.replace(/^↳ /, '').split(' ')[0];
    const pairs = 'old_string' in d ? [[d.old_string, d.new_string]] : Array.isArray(d.edits) ? d.edits.map(x => [x.old_string, x.new_string]) : typeof d.content === 'string' ? [['', d.content]] : [];
    for (const [o, n] of pairs) { const was = botIds(o);
      for (const id of botIds(n).slice(0, 4)) out.push(was.includes(id) ? `${BOTPICK(['Tweaking', 'Modifying', 'Adjusting', 'Polishing', 'Reworking'])} ${id}...` : /^[.#]/.test(id) ? `Styling ${id}...` : `${BOTPICK(['Adding', 'Making', 'Writing'])} ${id}...`); }
    if (pairs.length && !out.length && d.file_path) out.push(`${BOTPICK(['Touching up', 'Working on', 'Changing'])} ${file(d.file_path)}...`);
    if (/^(Grep|grep|search)$/.test(tool) && d.pattern) out.push(`Where is "${String(d.pattern).slice(0, 24)}" used?`);
    if (/^(Read|read)$/.test(tool) && d.file_path) out.push(`${BOTPICK(['Reading up on', 'Looking at', 'Studying'])} ${file(d.file_path)}...`);
    if (/^(Bash|PowerShell|bash)$/.test(tool) && /\b(test|check|build|lint)\b/i.test(d.command || '')) out.push(BOTPICK(['Does it still pass?', 'Running the checks...', 'Fingers crossed for the tests...'])); }
  BOTFACT = {n: l.length, pid: cur, l: [...new Set(out)].slice(-12)}; return BOTFACT.l; }
function botThought(k) { const now = Date.now(), e = k === 'Nervous', id = e ? 'e' + BOTERR : '';
  if (BOTTH.k !== id || BOTTH.end < now && !e) { const facts = e ? [] : botFacts().filter(x => !BOTTHS.includes(x)), all = facts.length && Math.random() < .4 ? facts : (e ? WHOOPS : k === 'Working' ? WORKS : THINKS).filter(x => !BOTTHS.includes(x)); // 4 in 10: what he really does
    BOTTH = {t: all[Math.floor(Math.random() * all.length)], k: id, end: now + 3500 + Math.random() * 2500}; BOTTHS.push(BOTTH.t); if (BOTTHS.length > 12) BOTTHS.shift(); }
  return esc(BOTTH.t); }
// a thought = a cloud, with two little ones on the way to him
function cloudPath(w, h) { const p = document.createElementNS('http://www.w3.org/2000/svg', 'path'); p.setAttribute('d', bubPath(w, h, 0, 6)); const len = p.getTotalLength(), n = Math.max(8, Math.round(len / 23)), r = (len / n * .56).toFixed(1);
  const at = i => { const q = p.getPointAtLength(len * (i % n) / n); return `${q.x.toFixed(1)} ${q.y.toFixed(1)}`; }, dot = (x, y, s) => `M${x - s} ${y}a${s} ${s} 0 1 1 ${2 * s} 0a${s} ${s} 0 1 1 ${-2 * s} 0Z`;
  return 'M' + at(0) + Array.from({length: n}, (_, i) => `A${r} ${r} 0 0 1 ${at(i + 1)}`).join('') + 'Z' + dot(-12, h - 12, 5.5) + dot(-25, h - 5, 3.5); }
const botDots = '<span class="bdots" role="img" aria-label="Thinking"><i></i><i></i><i></i></span>';
// entries hold text only (esc); buttons are wired by index
// The one notification list: Pubbi's, opened by clicking him (or Notifications in the menu). The new ones first; the ones
// already seen and not cleared wait under "Older ones…", 10 at a time. While a message comes in (BOTN) he says the
// newest few, with a way into the list when there are more.
let BOTNEW = [], BOTOLD = 0, BOTCLR = '';
function botNotes() {
  const head = `<div class="row bnh"><b class="grow">Notifications</b><button class="ib${snoozed() ? ' on' : ''}" title="${snoozed() ? 'Snoozed: change or end it' : 'Snooze: no popups for a while'}" aria-label="Snooze" data-b="snz">${icon(snoozed() ? 'bell-off' : 'clock')}</button><button class="ib" title="Close" data-b="x">${icon('x')}</button></div>`
    + (snoozed() ? `<div class="row dim bsnz">${icon('bell-off')}<span class="grow">Snoozed${S.notify.snooze < 9e9 ? ' until ' + new Date(S.notify.snooze * 1000).toLocaleString([], {weekday: 'short', hour: '2-digit', minute: '2-digit'}) : ''}: they wait here, no popups.</span></div>` : '');
  const fresh = BOTLIST ? BOTNEW.filter(n => NOTES.includes(n)) : BOTN.slice(0, 3), old = BOTLIST ? NOTES.filter(n => urgent(n) && !fresh.includes(n)) : [], more = BOTLIST ? 0 : BOTN.length - fresh.length;
  const show = [...fresh, ...old.slice(0, BOTOLD)]; window.BOTSHOW = show;
  if (!BOTLIST && !fresh.length) return '<b>All caught up.</b> I tell you when something comes in.';
  const row = (n, i) => { const [ic, c] = TOASTK[n.kind] || TOASTK.info, go = n.act || n.go || n.pid && n.pid !== cur && P(n.pid);
    return `<div class="bn${fresh.includes(n) ? '' : ' seen'}"><span style="color:${c}">${icon(ic)}</span><span class="grow">${esc(n.text)}<small class="dim bts">${[n.pid && P(n.pid) && n.pid !== cur ? esc(P(n.pid).name) : '', botWhen(n.ts)].filter(Boolean).join(' | ')}</small></span>${go ? `<button class="btn sm" data-b="${i}">${n.act ? esc(n.act[0]) : 'Open'}</button>` : ''}${n.act ? `<button class="btn ghost sm" data-b="d${i}" data-tip="Already sorted: take it away">Dismiss</button>` : ''}</div>`; };
  const left = old.length - BOTOLD;
  return (BOTLIST ? head : '') + (BOTLIST && !fresh.length ? `<div class="bn dim"><span>${icon('check')}</span><span class="grow">${BOTCLR || 'Nothing new.'}</span></div>` : '') + `<div class="bnl">${fresh.map(row).join('')}${BOTOLD && old.length ? '<div class="bnold">Seen before</div>' + old.slice(0, BOTOLD).map((n, k) => row(n, fresh.length + k)).join('') : ''}</div>`
    + (() => { const opt = (left > 0 ? `<button class="btn ghost sm bnopt" data-b="old">Older ones… (${left})</button>` : '') + (more > 0 ? `<button class="btn ghost sm bnopt" data-b="list">${more} more…</button>` : '')
        + (BOTLIST ? `<button class="btn ghost sm bnopt" data-b="all">${icon('bell')}All notifications</button>` : '');
      return opt ? `<div class="bnfoot">${opt}</div>` : ''; })(); } // optional actions: one row, pushed right, faded accent
function botText() { const sim = document.body.classList.contains('simple');
  if (BOTM === 'News') return botNotes();
  if (BOTM === 'Yours') return '<b>This step is yours.</b> I point at it in the page and see when it is done.';
  if (BOTM === 'Asking') { const n = P()?.questions?.length; return n && !$('log').querySelector('.card.qpin') ? `<b>${n} question${n > 1 ? 's' : ''} for you.</b> <button class="btn sm" data-b="qs">Show</button>` : 'I need your answer above.'; }
  if (BOTM === 'Noting') return esc($('handpill').textContent);
  if (BOTM === 'Nervous') { const e = !busy[cur] && botTrouble(), f = e && fixOf(e.text); return e ? `<b>${esc(f?.text || 'Oh no, something went wrong.')}</b> <span class="row" style="gap:6px; margin-top:8px">${f?.url ? `<button class="btn sm primary" data-b="efix">${esc(f.label)}</button>` : ''}<button class="btn sm" data-b="eshow">What happened?</button><button class="btn ghost sm" data-b="eok">OK</button></span>` : sim && busy[cur] ? botThought(BOTM) : ''; }
  if (BOTM === 'Working') return sim ? botThought(BOTM) : esc(botDoing(doing[cur]?.text || ''));
  if (BOTM === 'Thinking') return sim ? botThought(BOTM) : botDots;
  if (BOTM === 'Done') return '<b class="ok">Done!</b>';
  if (RESTARTING && BOTM === 'Asleep') return 'Back in a moment.';
  if (BOTM === 'Asleep' && PAUSED[cur] > Date.now() / 1e3) return `Resting until ${new Date(PAUSED[cur] * 1e3).toLocaleTimeString([], {hour: '2-digit', minute: '2-digit'})}.${P()?.cont?.startsWith('auto') ? ' I carry on by myself then.' : ''}`;
  return '';
}
// one outline drawn to its size: corners and tail keep their shape, only the straight sides grow
function botOutline(b = $('botbub')) { const w = b.offsetWidth, h = b.offsetHeight; if (!w || !h) return;
  b.firstElementChild.firstElementChild.setAttribute('d', b.classList.contains('cloud') ? cloudPath(w, h) : bubPath(w, h, 1));
  if (BOTEND && b.id && !b.classList.contains('float')) toEnd(true); } // the clicked-open list floats: resizing it must not scroll the chat
// what the user could say next, as ready replies on their side of the chat (simple view; the other views keep the ribbon over the composer)
function botReplies(sim) { const q = $('qr'), next = nextUp(cur), say = (l, js) => `<button title="Pubbi suggests this: press to send it" onclick="${js}">${icon('sparkle')}${esc(l)}</button>`;
  const h = !sim || busy[cur] || pvLive(cur) || $('ready').hidden || $('prompt').value ? '' : contQ[cur] ? '' : next.length ? say(`Go on with “${next[0].length > 70 ? next[0].slice(0, 68) + '…' : next[0]}”`, 'contClick(cur)')
    : say(nextStep(P())[0], nextStep(P())[2]) + [['Give me ideas', 2], ['Look for problems', 0], ['Test it', 1]].map(([l, i]) => say(l, `askNext(${i})`)).join('');
  if (q._h === h) return; const end = atEnd(); q._h = q.innerHTML = h; q.hidden = !h; if (end) toEnd(true); }
function botTick() {
  document.documentElement.classList.toggle('nobot', LOOK.bot === false);
  if ($('onbbot')) { BOTM = Date.now() - BOTTOLD < 1400 ? 'Speaking' : ONB === OPG.length - 1 ? 'Done' : 'Listening'; return; }
  const on = botOn(); $('botrow').hidden = !on; document.documentElement.classList.toggle('hasbot', on);
  if (!on) return;
  const now = Date.now(); if (!BOTHOV) for (let i = BOTN.length; i--;) if (BOTN[i].end < now) BOTN.splice(i, 1);
  const b = busy[cur] ? cur : ''; if (BOTWAS && BOTWAS === cur && !b) { BOTDONE = now + 5000; BOTYOURS = 0; } BOTWAS = b; // a turn of this project just ended
  botNext(now); $('botsvg').setAttribute('aria-label', BOTM === 'Working' ? 'Pubbi: ' + botDoing(doing[cur]?.text || '') : 'Pubbi: ' + BOTM.toLowerCase()); const h = botText(), me = P()?.gh, av = me ? avGh(me) : `<span class="av" style="background:var(--you)">${icon('user')}</span>`, sim = document.body.classList.contains('simple');
  if ($('meav')._h !== av) $('meav').innerHTML = $('meav')._h = av;
  const spk = sim && !h && !!$('log').firstElementChild.lastElementChild?.matches('.crow.claude:not(:has(#pvbox))'); // nothing of his own to say: he stands beside his newest message (never beside the preview: it spans his place and hid him behind its address row)
  if ($('botrow').classList.contains('spk') !== spk) { const end = atEnd(); $('botrow').classList.toggle('spk', spk); if (end) toEnd(true); }
  // the preview is the newest thing: he hovers over its bottom left (with his bubble) instead of taking a row of his own under it; the native view gets holes for him (syncWeb)
  const opv = sim && !PVFLOAT && !!$('log').firstElementChild.lastElementChild?.matches('.crow.claude:has(#pvbox)'), br = $('botrow');
  if (opv) { const m = PVBOX.querySelector('.mon')?.getBoundingClientRect(), g = br.getBoundingClientRect(), sw = $('botsvg').getBoundingClientRect().width || 124; // half out of the screen to the left, the bubble clear of him
    const x = m ? Math.round(Math.max(-g.left + 4, m.left - g.left - sw * .45)) + 'px' : '0px', y = m ? Math.round(g.top - m.bottom + 14) + 'px' : '40px', bx = m ? Math.round(parseFloat(x) + sw * .92) + 'px' : '96px';
    if (br.style.getPropertyValue('--pvx') !== x || br.style.getPropertyValue('--pvy') !== y || br.style.getPropertyValue('--pvbx') !== bx) { br.style.setProperty('--pvx', x); br.style.setProperty('--pvy', y); br.style.setProperty('--pvbx', bx); requestAnimationFrame(syncWeb); } }
  if (br.classList.contains('onpv') !== opv) { const end = atEnd(); br.classList.toggle('onpv', opv); BOTHTML = null; pvPub(true); /* the bubble's shape follows (plain over the preview) */ if (end) toEnd(true); requestAnimationFrame(syncWeb); }
  botReplies(sim);
  if (h === BOTHTML) return;
  const th = h && sim && busy[cur] && /^(Working|Thinking|Nervous)$/.test(BOTM); $('bottext').setAttribute('aria-live', th ? 'off' : 'polite');
  BOTHTML = h; $('bottext').innerHTML = h; $('botbub').classList.toggle('off', !h); $('botbub').classList.toggle('cloud', !!th && !$('botrow').classList.contains('onpv')); // over the preview a plain bubble: its hole can match it exactly
  if ($('botrow').classList.contains('onpv')) requestAnimationFrame(syncWeb); // his bubble changed size over the preview: its hole follows
  // the clicked-open notifications list floats above Pubbi, detached from the chat flow, so opening it never pushes the chat
  // beside the preview (the narrow chat column) every bubble floats over the log: a notice never pushes the chat either
  const float = BOTLIST || PVSIDE && !!h, bb = $('botbub'); bb.classList.toggle('float', float);
  // position just past Pubbi (an SVG, so no offsetLeft/Width: measure with rects) and low, tail by his head, but out of the chat flow
  if (float) { const sr = $('botsvg').getBoundingClientRect(), rr = $('botrow').getBoundingClientRect(); const left = Math.round(sr.right - rr.left + (th ? 22 : 10)); /* a thought's little clouds start clear of his mouth */ bb.style.left = left + 'px'; bb.style.maxWidth = `min(560px, calc(100% - ${left + 12}px))`; /* never past the column's edge */ bb.style.bottom = $('botrow').classList.contains('onpv') ? 'calc(var(--pvy, 40px) + 16px)' : '24px'; }
  else { bb.style.left = bb.style.bottom = bb.style.maxWidth = ''; }
  botOutline();
}
// toast() hands its message over; false = he can't be seen, the toast shows as before
// when a notification came: the time today, else the day and time
const botWhen = (t = Date.now()) => { const d = new Date(t), today = d.toDateString() === new Date().toDateString();
  return d.toLocaleString('en-GB', today ? {hour: '2-digit', minute: '2-digit'} : {day: 'numeric', month: 'short', hour: '2-digit', minute: '2-digit'}); };
function botSay(n, ms) { botTick(); if (!botVisible()) return false;
  const o = BOTN.findIndex(x => x.text === n.text); if (o >= 0) BOTN.splice(o, 1);
  BOTN.unshift(Object.assign(n, {end: Date.now() + ms})); BOTN.length = Math.min(BOTN.length, 12); n.seen = 0; botTick(); return true; }
// his bell, or he himself while it lists: false = he can't be seen
function botBell() { if (!botVisible()) return false; BOTLIST = !BOTLIST; BOTOLD = 0; BOTCLR = ''; BOTNEW = BOTLIST ? NOTES.filter(n => !n.seen && urgent(n)) : []; BOTN.length = 0; if (BOTLIST) { BOTNEW.forEach(n => n.seen = 1); nRecount(); } botTick(); return true; }
$('botrow').addEventListener('click', e => { const b = e.target.closest('[data-b]')?.dataset.b;
  if (!b) { if (e.target.closest('#botsvg')) { if (!BOTLIST && P()?.questions?.length) { BOTN.length = 0; hiddenQs[cur] = false; qsOpen[cur] = true; drawLog(); requestAnimationFrame(() => seeEl($('log').querySelector('.card.qpin'))); return botTick(); }
    if (NURG() || BOTLIST) return botBell(); BOTPOKE = performance.now() / 1e3 + .9; BOTS.shake = BOTPOKE + .25; BOTSEEN = Date.now(); } return; }
  if (b[0] === 'e') { const e = botTrouble(); if (e) b === 'efix' ? fixGo(fixOf(e.text).url) : b === 'eshow' ? textView('What happened', e.text) : (e.seen = 1, BOTERR = 0, saveLog(cur)); return botTick(); }
  if (b === 'x') BOTLIST = false; else if (b === 'old') BOTOLD += 10; else if (b === 'list') return botBell(); else if (b === 'all') { BOTLIST = false; botTick(); return gCard($('gbell'), 'notes'); } else if (b === 'snz') return snoozeMenu(e.target.closest('[data-b]'));
  else if (b === 'clr') { const n = NOTES.length; NOTES = []; BOTN.length = 0; notesSave(); drawGbar(); BOTNEW = []; BOTOLD = 0; BOTCLR = `Cleared ${n} notification${n === 1 ? '' : 's'}.`; } // said in the list itself: a toast would be one more notification
  else if (b[0] === 'd') { const n = BOTSHOW[+b.slice(1)]; if (n) noteDrop(n); }
  else if (b === 'qs') { hiddenQs[cur] = false; qsOpen[cur] = true; drawLog(); requestAnimationFrame(() => seeEl($('log').querySelector('.card.qpin'))); }
  else { const n = BOTSHOW[+b], i = BOTN.indexOf(n); if (i >= 0) BOTN.splice(i, 1); BOTLIST = false; noteDone(n.text); n.act ? n.act[1]() : n.go ? n.go() : toProj(n.pid); }
  botTick(); });
// his list closes on any click outside it (and when the window loses focus: a click in the Browser tab's own view)
addEventListener('pointerdown', e => { if (BOTLIST && !e.target.closest('#botrow, .menu, [popover]')) { BOTLIST = false; botTick(); } }, true);
addEventListener('blur', () => { if (BOTLIST) { BOTLIST = false; botTick(); } document.querySelectorAll('.acard:popover-open').forEach(c => c.hidePopover()); });
$('botbub').addEventListener('pointerenter', () => BOTHOV = true);
$('botbub').addEventListener('pointerleave', () => { BOTHOV = false; BOTN.forEach(n => n.end = Math.max(n.end, Date.now() + 2500)); });
$('log').addEventListener('scroll', () => BOTEND = atEnd());
$('prompt').addEventListener('input', () => BOTKEY = BOTSEEN = Date.now());
addEventListener('pointermove', e => { BOTSEEN = Date.now(); if (!botOn() && !$('onbbot')) return; const r = botEl().getBoundingClientRect(), dx = e.clientX - r.left - r.width / 2, dy = e.clientY - r.top - r.height / 2, l = Math.hypot(dx, dy) || 1, n = Math.min(1, l / 200); BOTLOOK = [dx / l * 7 * n, dy / l * 6 * n]; });
new ResizeObserver(() => botOutline()).observe($('botbub')); BUBS.observe($('composer')); addEventListener('resize', () => { const s = document.querySelector('#onb .osay'); if (s) botOutline(s); });
setInterval(() => BOTBLINK = performance.now() / 1e3 + .13, 3600);
setInterval(botTick, 300); botTick();
// shortcut: 30 drawings a second, 12 while idle or asleep, none when he can't be seen or motion is off (then one per mood)
let botLast = 0, botDrawn = '';
(function loop(ms) { requestAnimationFrame(loop); if (document.hidden || !botOn() && !$('onbbot')) return;
  if (!LOOK.motion) { if (botDrawn !== BOTM + NURG()) { botDrawn = BOTM + NURG(); botDraw(.6); } return; } botDrawn = '';
  if (ms - botLast < (/Idle|Asleep/.test(BOTM) && !NURG() && BOTPOKE < ms / 1e3 && BOTS.shake < ms / 1e3 && !BOTS.spin && Math.abs(BOTS.vy) + Math.abs(BOTS.vd) < 6 ? 80 : 32) || !$('onbbot') && !botVisible() && ms - botLast < 1000) return; botLast = ms; botDraw(ms / 1e3); })(performance.now());
