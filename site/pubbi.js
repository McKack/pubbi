/* Pubbi's hero figure: a small port of ui/js/bot.js (blob, eyes on a ball, springs, blink, floating hands).
   Differences from the app: he rests looking LEFT (towards the headline) and may turn further left. */
(function () {
  var svg = document.querySelector('.pubbi-fig');
  if (!svg) return;
  var sin = Math.sin, YAW0 = -22, R = 84, rad = function (d) { return d * Math.PI / 180; };
  var reduce = matchMedia('(prefers-reduced-motion: reduce)');
  function at(lon, lat, yaw, pitch) {
    var a = rad(lon + yaw), b = rad(lat), p = rad(pitch), x = Math.cos(b) * sin(a), y0 = sin(b), z0 = Math.cos(b) * Math.cos(a),
      y = y0 * Math.cos(p) - z0 * sin(p), z = y0 * sin(p) + z0 * Math.cos(p), c = Math.cos(a);
    return [126 + R * x, 98 + R * y, c > 0 ? Math.pow(c, .6) : 0, Math.pow(Math.max(.3, Math.sqrt(Math.max(0, 1 - y * y))), .5), z > .02];
  }
  function eyes(closed, yaw, pitch) {
    return [-28, 28].map(function (lon) {
      var e = at(lon, -14, yaw, pitch), x = e[0], y = e[1], fx = e[2], fy = e[3];
      if (!e[4] || fx < .04) return '';
      var tr = 'translate(' + x.toFixed(1) + ' ' + y.toFixed(1) + ') scale(' + fx.toFixed(3) + ' ' + fy.toFixed(3) + ')';
      return closed ? '<rect x="-15" y="-3.5" width="30" height="7" rx="3.5" class="be" transform="' + tr + '"/>'
        : '<rect x="-12.75" y="-19.3" width="25.5" height="38.6" rx="6.4" class="be" transform="' + tr + '"/>';
    }).join('');
  }
  function blob(t, w) {
    var N = 14, a = .012 * w, p = [], i, f = function (n) { return n.toFixed(1); };
    for (i = 0; i < N; i++) { var q = i / N * 2 * Math.PI, r = 84 * (1 + a * (.55 * sin(2 * q + t * 1.3) + .3 * sin(3 * q - t * 1.7 + 1) + .25 * sin(5 * q + t * 2.3 + 2))); p.push([126 + Math.cos(q) * r, 98 + sin(q) * r]); }
    var g = function (k) { return p[(k + N) % N]; }, d = 'M' + f(p[0][0]) + ' ' + f(p[0][1]);
    for (i = 0; i < N; i++) { var A = g(i - 1), B = g(i), C = g(i + 1), D = g(i + 2);
      d += 'C' + f(B[0] + (C[0] - A[0]) / 6) + ' ' + f(B[1] + (C[1] - A[1]) / 6) + ' ' + f(C[0] - (D[0] - B[0]) / 6) + ' ' + f(C[1] - (D[1] - B[1]) / 6) + ' ' + f(C[0]) + ' ' + f(C[1]); }
    return d + 'Z';
  }
  var S = { yaw: YAW0, vy: 0, pitch: 0, vp: 0, dip: 0, vd: 0, t: 0 }, look = [0, 0], blinkAt = 0, nextBlink = 2, seen = 0;
  function move(t, yawGoal, pitchGoal) {
    var dt = Math.min(.05, Math.max(0, t - S.t)); S.t = t;
    var sp = function (x, v, g, k, c) { return v + (k * (g - x) - c * v) * dt; };
    S.vy = sp(S.yaw, S.vy, yawGoal, 38, 7.5); S.yaw += S.vy * dt;
    S.vp = sp(S.pitch, S.vp, pitchGoal, 60, 9); S.pitch += S.vp * dt;
    S.vd = sp(S.dip, S.vd, Math.min(12, Math.abs(S.vy) * .025), 110, 9); S.dip += S.vd * dt;
  }
  function draw(t, still) {
    var u = t * .7, hop = still ? 0 : sin(u * 2) * 2.4, tilt = still ? -3 : -3;
    var lx = 40, ly = 154 + (still ? 0 : sin(u * 2 + 1) * 5);
    var rx = 222, ry = 70 + (still ? 0 : sin(u * 2 + 2) * 4);
    var q = (t % 9) / 9; // every 9 s the raised hand waves for about 2 s
    if (!still && q < .22) { var k = sin(q / .22 * Math.PI); rx += sin(t * 11) * 9 * k; ry -= 6 * k; }
    var by = hop + S.dip, sy = 1 - S.dip * .007, lean = tilt + Math.max(-7, Math.min(7, S.vy * .012));
    var body = blob(still ? .6 : t, 1), blink = t < blinkAt;
    svg.innerHTML = '<ellipse cx="126" cy="206" rx="' + (72 + by * .8 - S.dip).toFixed(1) + '" ry="7" class="sh"/>'
      + '<g transform="translate(0 ' + by.toFixed(1) + ') rotate(' + lean.toFixed(1) + ' 126 100) translate(126 182) scale(' + (2 - sy).toFixed(3) + ' ' + sy.toFixed(3) + ') translate(-126 -182)">'
      + '<clipPath id="bc-hero"><path d="' + body + '"/></clipPath><path d="' + body + '" class="bb"/><g clip-path="url(#bc-hero)">' + eyes(blink, S.yaw, S.pitch) + '</g></g>'
      + '<circle class="bh" r="20" transform="translate(' + lx + ' ' + (ly + hop).toFixed(1) + ')"/>'
      + '<circle class="bh" r="20" transform="translate(' + rx.toFixed(1) + ' ' + (ry + hop).toFixed(1) + ')"/>';
  }
  if (reduce.matches) { S.yaw = YAW0; draw(.6, true); return; }
  addEventListener('pointermove', function (e) {
    seen = performance.now();
    var r = svg.getBoundingClientRect(), dx = e.clientX - r.left - r.width / 2, dy = e.clientY - r.top - r.height / 2, l = Math.hypot(dx, dy) || 1, n = Math.min(1, l / 200);
    look = [dx / l * 7 * n, dy / l * 6 * n];
  }, { passive: true });
  var raf = 0, onScreen = true;
  function frame(ms) {
    raf = 0; var t = ms / 1e3;
    if (ms - seen > 4000) look = [0, 0]; // nobody pointing: back to looking at the headline
    if (t > nextBlink) { blinkAt = t + .13; nextBlink = t + 2.5 + Math.random() * 2.5; }
    move(t, YAW0 + look[0] * (look[0] < 0 ? 9 : 4.5), -look[1] * 3.5);
    draw(t, false);
    go();
  }
  function go() { if (!raf && onScreen && !document.hidden) raf = requestAnimationFrame(frame); }
  if ('IntersectionObserver' in window) new IntersectionObserver(function (es) { onScreen = es[0].isIntersecting; if (onScreen) go(); else if (raf) { cancelAnimationFrame(raf); raf = 0; } }).observe(svg);
  document.addEventListener('visibilitychange', function () { if (document.hidden && raf) { cancelAnimationFrame(raf); raf = 0; } else go(); });
  reduce.addEventListener && reduce.addEventListener('change', function () { location.reload(); });
  go();
})();
