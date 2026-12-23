'use strict';
const $ = id => document.getElementById(id);
const cv = $('map');
let cx = cv.getContext('2d');
const esc = s => String(s).replace(/[&<>"']/g, c => `&#${c.charCodeAt(0)};`);
const usd = v => { const s = v < 0 ? '−' : '', a = Math.abs(v); return s + (a >= 1e9 ? `$${(a / 1e9).toFixed(2)}B` : a >= 1e6 ? `$${(a / 1e6).toFixed(1)}M` : `$${Math.round(a / 1e3)}k`); };
const gain = v => `<span class="${v < 0 ? 'bad' : 'good'}">${v < 0 ? '' : '+'}${usd(v)}</span>`;
const model = kind => WORLD.kinds.find(k => k.kind === kind);

let WORLD = null, S = null, L = null, sel = null, quote = null, ideas = null, view = null, drag = null, hover = null;
let seenNews = null, pressing = false, intro = false, allPlanes = false, pairCode = null, lastSpeed = 1, visual = 0, lastFrame = 0;
let floats = [];
const legs = new Map(), history = new Map();
const store = { get key() { try { return localStorage.getItem('airline-key') || ''; } catch { return this.k || ''; } }, set key(v) { this.k = v; try { localStorage.setItem('airline-key', v); } catch { /* private mode: lasts until reload */ } } };

// ---- server -----------------------------------------------------------------
const auth = () => ({ Authorization: `Bearer ${store.key}` });
async function post(path, body) {
  try {
    const r = await fetch(path, { method: 'POST', headers: { 'Content-Type': 'application/json', ...auth() }, body: JSON.stringify(body) });
    const j = await r.json();
    if (!r.ok) toast(j.error, true);
    if (j.key) store.key = j.key;
    await poll(true);
    return r.ok ? j : null;
  } catch { toast('The server isn’t answering', true); return null; }
}
const cmd = (type, args = {}) => post('/api/cmd', { type, ...args });
const code = i => WORLD.airports[i].code;
async function get(path) { try { const r = await fetch(path, { headers: auth() }); return r.ok ? await r.json() : null; } catch { return null; } }
async function getQuote(a, b) { const q = await get(`/api/quote?a=${code(a)}&b=${code(b)}`); return q && { ...q, a, b }; }
let polling = null;
async function poll(fresh) {
  if (polling) { await polling; if (!fresh) return; }
  await (polling = load().catch(() => { /* retried on the next poll */ }).finally(() => { polling = null; }));
}
async function load() {
  const r = store.key ? await fetch('/api/state', { headers: auth() }) : { status: 401 };
  if (r.status === 401) {
    if (S) { S = null; sel = null; legs.clear(); history.clear(); seenNews = null; }
    L = await (await fetch('/api/lobby')).json();
    ['hud', 'news', 'tools', 'panel'].forEach(id => { $(id).hidden = true; }); paint('rivals', ''); paint('inbox', '');
    return modal();
  }
  const s = await r.json();
  s.airports = WORLD.airports.map((a, i) => ({ ...a, ...s.airports[i] }));
  s.countries = WORLD.countries.map((name, i) => ({ name, ...s.countries[i] }));
  const first = !S, before = S;
  S = s; L = null;
  if (first) { ['hud', 'news', 'tools'].forEach(id => { $(id).hidden = false; }); fit(); }
  else if (before.speed !== s.speed && s.speed_by !== null && s.speed_by !== s.me) toast(`${s.airlines[s.speed_by].name} ${s.speed ? `set the speed to ${s.speed}` : 'paused the game'}`);
  update();
}

function toast(text, err) {
  const d = document.createElement('div');
  d.textContent = text; if (err) d.className = 'err';
  $('toasts').append(d);
  setTimeout(() => d.remove(), 4500);
  while ($('toasts').children.length > 3) $('toasts').firstChild.remove();
}

// ---- map --------------------------------------------------------------------
const TAU = Math.PI * 2;
const merc = (lon, lat) => [lon * Math.PI / 180, -Math.log(Math.tan(Math.PI / 4 + lat * Math.PI / 360))];
const wrap = x => ((x + Math.PI) % TAU + TAU) % TAU - Math.PI;
let lands = null, allLand = null, disputed = null, W = 0, H = 0, mode = 'airlines';
const MODES = { airlines: 'Who’s dominant', relations: 'Who likes you', plain: 'Countries' };
function resize() {
  const d = Math.min(2, devicePixelRatio || 1); W = innerWidth; H = innerHeight;
  cv.width = W * d; cv.height = H * d; base.key = '';
  if (!view) globe();
  look(view.k);
}
const minZoom = () => Math.max(W / TAU, 120);
function look(k, x = view.x, y = view.y) { view = { k: Math.max(minZoom(), Math.min(9000, k)), x: wrap(x), y: Math.max(-2.3, Math.min(1, y)) }; }
function globe() { view = { k: minZoom(), x: 0.6, y: -0.45 }; }
function fit() {
  // Frame home and everywhere you fly, clear of the side panels.
  const home = S.airlines[S.me].home, h = WORLD.airports[home], own = S.routes.filter(r => r.airline === S.me).flatMap(r => [r.a, r.b]);
  let x0 = -0.62, x1 = 0.22, y0 = -0.24, y1 = 0.3;
  const [hx, hy] = merc(h.lon, h.lat);
  for (const i of own) { const [x, y] = merc(WORLD.airports[i].lon, WORLD.airports[i].lat), d = wrap(x - hx); x0 = Math.min(x0, d); x1 = Math.max(x1, d); y0 = Math.min(y0, y - hy); y1 = Math.max(y1, y - hy); }
  const [l, r] = W > 900 ? [265, 360] : [40, 40], k = Math.min((W - l - r) / (x1 - x0), (H - 200) / (y1 - y0), 1500);
  look(k, hx + (x0 + x1) / 2 - (l - r) / 2 / Math.max(k, minZoom()), hy + (y0 + y1) / 2);
}
// Every place is drawn on whichever copy of the world is nearest the middle of the screen.
const place = i => { const a = WORLD.airports[i], [x, y] = a.m || (a.m = merc(a.lon, a.lat)); return [wrap(x - view.x) * view.k + W / 2, (y - view.y) * view.k + H / 2]; };

const rgb = h => [1, 3, 5].map(i => parseInt(h.slice(i, i + 2), 16));
const mix = (a, b, t) => { const p = rgb(a), q = rgb(b); return `rgb(${p.map((v, i) => Math.round(v + (q[i] - v) * t)).join()})`; };
const PAPER = ['#f4ecd6', '#e8eed6', '#f6e5d2', '#e3ebe6', '#efe5ea', '#f5efc9', '#dfebd9'];
function tint(c) {
  const paper = PAPER[(c.c < 0 ? 3 : c.c * 5 + 2) % PAPER.length], s = S && c.c >= 0 && S.countries[c.c];
  if (!s) return paper;
  if (mode === 'airlines' && s.leader !== null) return mix(paper, S.airlines[s.leader].color, 0.42);
  if (mode === 'relations' && Math.abs(s.opinion) > 2) return mix(paper, s.opinion > 0 ? '#1f9a5c' : '#d0304a', Math.min(0.75, 0.15 + Math.abs(s.opinion) / 90));
  return paper;
}

// The land is slow to draw, so it's kept as a picture and only redrawn once the map settles.
const base = { cv: document.createElement('canvas'), key: '', v: null, still: 0 };
function drawBase(now) {
  const want = `${mode}|${S ? S.countries.map(c => mode === 'airlines' ? c.leader ?? '' : mode === 'relations' ? Math.round(c.opinion / 5) : '').join() : ''}`;
  const moved = !base.v || base.v.k !== view.k || base.v.x !== view.x || base.v.y !== view.y;
  if (moved && (base.lx !== view.x || base.ly !== view.y || base.lk !== view.k)) { base.still = now; base.lx = view.x; base.ly = view.y; base.lk = view.k; }
  if (lands && (!base.v || !base.key || (moved && now - base.still > 90) || (base.key !== want && !moved))) { paintBase(); base.key = want; }
  if (!base.v) return;
  const f = view.k / base.v.k, w = W * PAD * f, h = H * PAD * f, dx = wrap(base.v.x - view.x) * view.k + W / 2 - w / 2, dy = (base.v.y - view.y) * view.k + H / 2 - h / 2;
  cx.drawImage(base.cv, dx, dy, w, h);
}
const PAD = 1.4;
function paintBase() {
  const d = Math.min(2, devicePixelRatio || 1), w = W * PAD, h = H * PAD, g = base.cv.getContext('2d'), k = view.k;
  base.cv.width = w * d; base.cv.height = h * d; base.v = { ...view };
  g.setTransform(d, 0, 0, d, 0, 0);
  const sea = g.createLinearGradient(0, 0, 0, h); sea.addColorStop(0, '#a9d0e2'); sea.addColorStop(0.55, '#93c1d8'); sea.addColorStop(1, '#7fb1cc');
  g.fillStyle = sea; g.fillRect(0, 0, w, h);
  // Grid of meridians and parallels.
  g.strokeStyle = '#ffffff3d'; g.lineWidth = 1; g.beginPath();
  const step = k > 1400 ? 5 : k > 500 ? 10 : 20;
  for (let lon = -180; lon < 180; lon += step) for (const n of [-1, 0, 1]) { const x = (lon * Math.PI / 180 + n * TAU - view.x) * k + w / 2; if (x > 0 && x < w) { g.moveTo(x, 0); g.lineTo(x, h); } }
  for (let lat = -60; lat <= 80; lat += step) { const y = (merc(0, lat)[1] - view.y) * k + h / 2; if (y > 0 && y < h) { g.moveTo(0, y); g.lineTo(w, y); } }
  g.stroke();
  for (const n of [-1, 0, 1]) {
    const left = view.x - w / 2 / k - n * TAU, right = view.x + w / 2 / k - n * TAU, top = view.y - h / 2 / k, bottom = view.y + h / 2 / k;
    if (left > Math.PI || right < -Math.PI) continue;
    g.save(); g.translate(w / 2, h / 2); g.scale(k, k); g.translate(n * TAU - view.x, -view.y); g.lineJoin = 'round';
    // Shallow water around the coasts.
    for (const [px, a] of [[20, '#ffffff1f'], [12, '#ffffff2b'], [5, '#ffffff47']]) { g.strokeStyle = a; g.lineWidth = px / k; g.stroke(allLand); }
    for (const c of lands) {
      if (c.b[0] > right || c.b[2] < left || c.b[1] > bottom || c.b[3] < top) continue;
      g.fillStyle = tint(c); g.fill(c.path, 'evenodd'); g.strokeStyle = '#8d8064'; g.lineWidth = 0.9 / k; g.stroke(c.path);
    }
    g.strokeStyle = '#6f6248'; g.lineWidth = 1.2 / k; g.setLineDash([4 / k, 4 / k]); g.stroke(disputed); g.setLineDash([]);
    g.restore();
    g.textAlign = 'center'; g.textBaseline = 'middle'; g.fillStyle = '#3d33208c';
    for (const c of lands) {
      const wide = (c.big[2] - c.big[0]) * k, x = (c.at[0] + n * TAU - view.x) * k + w / 2, y = (c.at[1] - view.y) * k + h / 2;
      if (x < 0 || x > w || y < 0 || y > h) continue;
      const size = Math.min(30, wide / c.name.length * 1.05); if (size < 9) continue;
      g.font = `600 ${size}px Georgia, "Times New Roman", serif`; if ('letterSpacing' in g) g.letterSpacing = `${size * 0.16}px`;
      if (g.measureText(c.name).width < wide * 0.95) g.fillText(c.name, x, y);
      if ('letterSpacing' in g) g.letterSpacing = '0px';
    }
  }
}

/** The route's line on screen; two of them if it crosses the edge of the map. */
function curves(r) {
  const p = place(r.a), q = place(r.b), world = TAU * view.k, real = q[0];
  if (q[0] - p[0] > world / 2) q[0] -= world; else if (p[0] - q[0] > world / 2) q[0] += world;
  // Bow each airline's line a little differently so shared routes stay readable.
  const dx = q[0] - p[0], dy = q[1] - p[1], bow = 0.09 + (r.airline ?? 0) * 0.022, s = dx > 0 ? 1 : -1;
  const c = [p, [(p[0] + q[0]) / 2 + dy * bow * s, (p[1] + q[1]) / 2 - dx * bow * s], q], shift = real - q[0];
  return Math.abs(shift) > 1 ? [c, c.map(([x, y]) => [x + shift, y])] : [c];
}
const along = ([p, c, q], t) => [0, 1].map(i => (1 - t) ** 2 * p[i] + 2 * t * (1 - t) * c[i] + t * t * q[i]);

function plane(x, y, ang, kind, scale, color, outline) {
  const size = scale * (0.45 + model(kind).span / 62);
  cx.save(); cx.translate(x, y); cx.rotate(ang); cx.scale(size, size); cx.fillStyle = color;
  cx.strokeStyle = '#fff'; cx.lineWidth = 2.4; cx.lineJoin = 'round';
  cx.beginPath();
  if (kind === 'atr72') { // straight wings and propellers
    cx.rect(-7, -1, 14, 2); cx.rect(-0.5, -8, 2.2, 16); cx.rect(-7, -3, 1.6, 6); cx.rect(1.5, -3.8, 2, 1.4); cx.rect(1.5, 2.4, 2, 1.4);
    if (outline) cx.stroke();
    cx.fill(); cx.restore(); return;
  }
  cx.moveTo(7, 0); cx.lineTo(2, -1.2); cx.lineTo(-2, -6); cx.lineTo(-3.4, -6); cx.lineTo(-1.4, -1.2); cx.lineTo(-5, -1); cx.lineTo(-6.6, -3); cx.lineTo(-7.4, -3); cx.lineTo(-6.6, 0);
  cx.lineTo(-7.4, 3); cx.lineTo(-6.6, 3); cx.lineTo(-5, 1); cx.lineTo(-1.4, 1.2); cx.lineTo(-3.4, 6); cx.lineTo(-2, 6); cx.lineTo(2, 1.2);
  cx.closePath(); if (outline) cx.stroke();
  cx.fill(); cx.restore();
}

function draw(now) {
  requestAnimationFrame(draw);
  const dt = Math.min(0.1, (now - lastFrame) / 1000); lastFrame = now;
  if (!view) return;
  const d = Math.min(2, devicePixelRatio || 1);
  cx.setTransform(d, 0, 0, d, 0, 0);
  cx.fillStyle = '#93c1d8'; cx.fillRect(0, 0, W, H);
  if (!S && !drag) view.x = wrap(view.x + dt * 0.02);
  drawBase(now);
  if (!S) return;
  visual += dt * [0, 1, 1.9, 3.2][S.speed];
  const focus = sel?.type === 'airline' ? sel.i : null, small = Math.max(0.6, Math.min(1.15, view.k / 700));
  const order = [...S.routes].sort((a, b) => (a.airline === S.me) - (b.airline === S.me));
  cx.lineCap = 'round';
  for (const r of order) {
    const mine = r.airline === S.me, color = S.airlines[r.airline].color;
    const picked = sel?.type === 'route' && sel.id === r.id, hot = hover?.route === r.id;
    const losing = mine && r.profit < 0 && S.day > r.opened + 14, shut = S.airports[r.a].closed || S.airports[r.b].closed;
    for (const c of curves(r)) {
      const line = (style, width, alpha, dash = []) => { cx.beginPath(); cx.moveTo(...c[0]); cx.quadraticCurveTo(...c[1], ...c[2]); cx.strokeStyle = style; cx.lineWidth = width; cx.globalAlpha = alpha; cx.setLineDash(dash); cx.stroke(); cx.setLineDash([]); };
      const alpha = picked || hot ? 1 : focus !== null ? (r.airline === focus ? 0.95 : 0.08) : mine ? 0.55 + 0.45 * r.load : 0.42;
      if (mine || picked || hot || r.airline === focus) line('#fff', picked || hot ? 8 : 5.5, alpha * 0.75);
      if (mine && r.load > 0.85 && !losing) line(color, 11, alpha * 0.16);
      line(color, picked || hot ? 4 : mine ? 2.8 : 1.4, losing ? alpha * (0.6 + 0.4 * Math.sin(now / 160)) : alpha, losing ? [5, 7] : []);
      // Planes are decoration: they show how busy a route is, not real positions.
      if (shut || focus !== null && r.airline !== focus) continue;
      for (const p of r.planes) {
        if (p.ready_in) continue;
        const trip = visual / (2.2 + r.km / 550) + (p.id * 0.618) % 1, leg = Math.floor(trip), f = trip - leg;
        const back = leg % 2 === 1, t = back ? 1 - f : f, at = along(c, t), step = back ? -1 : 1, to = along(c, t + 0.01 * step);
        const size = small * (mine ? 1.15 : 0.8), angle = Math.atan2(to[1] - at[1], to[0] - at[0]);
        if (mine) {
          cx.strokeStyle = '#fff'; cx.lineWidth = 3 * size;
          for (let i = 1; i <= 7; i++) { const u = t - step * i * 0.014, v = u + step * 0.014; if (u < 0 || u > 1) break; cx.globalAlpha = 0.8 * (1 - i / 8); cx.beginPath(); cx.moveTo(...along(c, v)); cx.lineTo(...along(c, u)); cx.stroke(); }
          cx.globalAlpha = 0.2; plane(at[0] + 3, at[1] + 6, angle, p.kind, size, '#1b2f3a');
        }
        cx.globalAlpha = mine ? 1 : 0.85;
        plane(at[0], at[1], angle, p.kind, size, color, mine);
        if (mine && legs.has(p.id) && legs.get(p.id) !== leg && S.speed && r.pax > 0) floats.push({ at: back ? r.a : r.b, t: now, v: r.profit });
        if (mine) legs.set(p.id, leg);
      }
    }
  }
  if (sel?.type === 'ideas' && ideas) for (const r of ideas) if (r.route === null) for (const c of curves({ ...r, airline: 1 })) {
    cx.globalAlpha = 0.9; cx.strokeStyle = S.airlines[S.me].color; cx.lineWidth = 2.5; cx.setLineDash([3, 8]); cx.lineDashOffset = -now / 40;
    cx.beginPath(); cx.moveTo(...c[0]); cx.quadraticCurveTo(...c[1], ...c[2]); cx.stroke(); cx.setLineDash([]);
  }
  cx.globalAlpha = 1;
  drawAirports(now);
  if (drag?.from !== undefined && drag.moved) {
    const p = place(drag.from), color = quote?.error ? '#c0203a' : S.airlines[S.me].color;
    for (const [style, width] of [['#fff', 7], [color, 3.5]]) { cx.strokeStyle = style; cx.lineWidth = width; cx.setLineDash([10, 9]); cx.lineDashOffset = -now / 30; cx.beginPath(); cx.moveTo(...p); cx.lineTo(drag.x, drag.y); cx.stroke(); }
    cx.setLineDash([]);
  }
  cx.font = '700 12.5px system-ui'; cx.textAlign = 'center'; cx.lineJoin = 'round';
  floats = floats.filter(f => now - f.t < 1100).slice(-14);
  for (const f of floats) {
    const age = (now - f.t) / 1100, p = place(f.at), text = `${f.v < 0 ? '' : '+'}${usd(f.v)}/day`;
    cx.globalAlpha = 1 - age; cx.strokeStyle = '#fff'; cx.lineWidth = 4; cx.strokeText(text, p[0], p[1] - 18 - age * 26);
    cx.fillStyle = f.v < 0 ? '#c0203a' : '#137a4b'; cx.fillText(text, p[0], p[1] - 18 - age * 26);
  }
  cx.globalAlpha = 1;
}

/** Which airports to draw: smaller ones appear as you zoom in. */
let shown = [];
function pickShown() {
  const k = view.k, least = k < 330 ? 7 : k < 520 ? 5 : k < 800 ? 3 : k < 1250 ? 1.9 : 0, served = new Set(), mine = new Set([S.airlines[S.me].home]);
  for (const r of S.routes) for (const i of [r.a, r.b]) (r.airline === S.me ? mine : served).add(i);
  if (sel?.type === 'airport') mine.add(sel.i);
  if (sel?.type === 'open') { mine.add(sel.a); mine.add(sel.b); }
  if (sel?.type === 'ideas') ideas?.forEach(i => { mine.add(i.a); mine.add(i.b); });
  shown = WORLD.airports.map((a, i) => i).filter(i => {
    if (!mine.has(i) && WORLD.airports[i].size < least - (served.has(i) ? 2 : 0)) return false;
    const [x, y] = place(i); return x > -60 && x < W + 60 && y > -40 && y < H + 40;
  }).sort((x, y) => mine.has(y) - mine.has(x) || WORLD.airports[y].size - WORLD.airports[x].size);
}
function drawAirports(now) {
  pickShown();
  const color = S.airlines[S.me].color, home = S.airlines[S.me].home, small = Math.max(0.62, Math.min(1, view.k / 700));
  const radius = i => (3 + WORLD.airports[i].size * 0.6) * small;
  cx.textAlign = 'left'; cx.textBaseline = 'middle';
  // Labels keep clear of dots and of each other.
  const taken = shown.map(i => { const [x, y] = place(i), q = radius(i) + 2; return [x - q, y, 2 * q]; });
  for (const i of [...shown].reverse()) {
    const a = S.airports[i], [x, y] = place(i), rad = radius(i), full = a.used >= a.slots, dot = (r, style) => { cx.beginPath(); cx.arc(x, y, r, 0, 7); cx.fillStyle = style; cx.fill(); };
    const auction = S.auctions.some(q => q.airport === i);
    if (auction || a.festive) {
      cx.strokeStyle = auction ? '#d98200' : '#c238a8'; cx.globalAlpha = 1 - (now / 1400) % 1; cx.lineWidth = 3;
      cx.beginPath(); cx.arc(x, y, rad + 4 + 22 * ((now / 1400) % 1), 0, 7); cx.stroke(); cx.globalAlpha = 1;
    }
    cx.shadowColor = '#1b2f3a66'; cx.shadowBlur = 5; cx.shadowOffsetY = 1; dot(rad + 4, '#fff'); cx.shadowColor = 'transparent'; cx.shadowBlur = 0; cx.shadowOffsetY = 0;
    // The ring shows how full the airport is.
    if (a.used) { cx.lineWidth = 3; cx.strokeStyle = full ? '#d3263d' : '#2fae74'; cx.beginPath(); cx.arc(x, y, rad + 2.5, -Math.PI / 2, -Math.PI / 2 + TAU * Math.min(1, a.used / a.slots)); cx.stroke(); }
    dot(rad, a.closed ? '#d98a92' : i === home ? color : a.used ? '#27414f' : '#8b9aa1');
    if (i === home) { cx.fillStyle = '#fff'; cx.beginPath(); for (let n = 0; n < 10; n++) { const r = (n % 2 ? 0.32 : 0.75) * rad, t = n * Math.PI / 5 - Math.PI / 2; cx.lineTo(x + r * Math.cos(t), y + r * Math.sin(t)); } cx.fill(); }
    if (hover?.airport === i || drag?.from === i) { cx.strokeStyle = '#1b2f3a'; cx.lineWidth = 2.5; cx.beginPath(); cx.arc(x, y, rad + 9, 0, 7); cx.stroke(); }
  }
  for (const i of shown) {
    const a = S.airports[i], [x, y] = place(i), rad = radius(i);
    cx.font = `700 ${i === home ? 15 : 13}px system-ui`;
    const label = a.code + (a.closed ? ` (closed ${a.closed}d)` : ''), w = cx.measureText(label).width;
    for (const [lx, ly] of [[x + rad + 8, y], [x - rad - 8 - w, y], [x - w / 2, y + rad + 14], [x - w / 2, y - rad - 13]]) {
      if (lx < 4 && x > 4 || lx + w > W - 4 && x < W - 4) continue; // would run off the screen
      if (taken.some(t => lx < t[0] + t[2] && lx + w > t[0] && Math.abs(ly - t[1]) < 14)) continue;
      taken.push([lx, ly, w]);
      cx.lineWidth = 4; cx.strokeStyle = '#fffffff0'; cx.lineJoin = 'round'; cx.strokeText(label, lx, ly);
      cx.fillStyle = i === home ? color : '#1b2f3a'; cx.fillText(label, lx, ly); break;
    }
  }
}

function hitAirport(x, y) {
  let best = null, d = 22;
  for (const i of shown) { const p = place(i), q = Math.hypot(p[0] - x, p[1] - y); if (q < d) { d = q; best = i; } }
  return best;
}
function hitRoute(x, y) {
  let best = null, d = 9;
  for (const r of S.routes) for (const c of curves(r)) {
    const bias = r.airline === S.me ? 2 : 0;
    for (let t = 0.02; t < 1; t += 0.015) { const p = along(c, t), q = Math.hypot(p[0] - x, p[1] - y) - bias; if (q < d) { d = q; best = r.id; } }
  }
  return best;
}

const fingers = new Map();
let pinch = null;
function zoom(f, x, y) {
  const k = Math.max(minZoom(), Math.min(9000, view.k * f)), mx = (x - W / 2) / view.k + view.x, my = (y - H / 2) / view.k + view.y;
  look(k, mx - (x - W / 2) / k, my - (y - H / 2) / k);
}
const spread = () => { const [p, q] = [...fingers.values()]; return { d: Math.hypot(p[0] - q[0], p[1] - q[1]), x: (p[0] + q[0]) / 2, y: (p[1] + q[1]) / 2 }; };
const lift = e => { fingers.delete(e.pointerId); if (fingers.size < 2) pinch = null; };
cv.addEventListener('pointerdown', e => {
  if (!S) return;
  cv.setPointerCapture(e.pointerId);
  fingers.set(e.pointerId, [e.clientX, e.clientY]);
  if (fingers.size === 2) { pinch = spread(); drag = null; hover = null; $('tip').hidden = true; }
  if (fingers.size > 1) return;
  const a = hitAirport(e.clientX, e.clientY);
  quote = null;
  drag = { x: e.clientX, y: e.clientY, sx: e.clientX, sy: e.clientY, moved: false, vx: view.x, vy: view.y };
  if (a !== null) drag.from = a;
});
cv.addEventListener('pointermove', e => {
  if (!S) return;
  const x = e.clientX, y = e.clientY;
  if (fingers.has(e.pointerId)) fingers.set(e.pointerId, [x, y]);
  if (pinch) {
    const n = spread();
    look(view.k, view.x - (n.x - pinch.x) / view.k, view.y - (n.y - pinch.y) / view.k);
    zoom(n.d / pinch.d, n.x, n.y); pinch = n; return;
  }
  if (drag) {
    drag.x = x; drag.y = y;
    if (Math.hypot(x - drag.sx, y - drag.sy) > 6) drag.moved = true;
    if (drag.from === undefined) { if (drag.moved) { look(view.k, drag.vx - (x - drag.sx) / view.k, drag.vy - (y - drag.sy) / view.k); } return; }
  }
  const a = hitAirport(x, y);
  hover = a !== null ? { airport: a } : drag ? null : { route: hitRoute(x, y) };
  cv.style.cursor = a !== null || hover?.route ? 'pointer' : 'grab';
  tip(x, y);
});
cv.addEventListener('pointerleave', () => { hover = null; $('tip').hidden = true; });
cv.addEventListener('pointercancel', e => { lift(e); drag = null; $('tip').hidden = true; });
cv.addEventListener('pointerup', async e => {
  lift(e);
  const g = drag; drag = null; $('tip').hidden = true;
  if (!g || !S) return;
  const a = hitAirport(e.clientX, e.clientY);
  if (g.from !== undefined && g.moved) {
    if (a === null || a === g.from) return;
    const [lo, hi] = [Math.min(a, g.from), Math.max(a, g.from)];
    const mine = S.routes.find(r => r.airline === S.me && r.a === lo && r.b === hi);
    return select(mine ? { type: 'route', id: mine.id } : { type: 'open', a: g.from, b: a });
  }
  if (g.moved) return;
  const r = a === null ? hitRoute(e.clientX, e.clientY) : null;
  select(a !== null ? { type: 'airport', i: a } : r ? { type: 'route', id: r } : null);
});
cv.addEventListener('wheel', e => {
  e.preventDefault(); if (!view) return;
  zoom(Math.exp(-e.deltaY * 0.0012), e.clientX, e.clientY);
}, { passive: false });

let asked = '';
async function tip(x, y) {
  const t = $('tip');
  let html = '';
  if (drag?.from !== undefined && drag.moved) {
    const to = hover?.airport;
    if (to === undefined || to === drag.from) { html = `From <b>${code(drag.from)}</b> to…`; quote = null; asked = ''; }
    else {
      const key = `${drag.from}-${to}`;
      if (asked !== key) { asked = key; quote = null; getQuote(drag.from, to).then(q => { if (asked === key && drag) { quote = q; tip(drag.x, drag.y); } }); }
      html = `<b>${code(drag.from)} – ${code(to)}</b> <span class="dim">${esc(WORLD.airports[to].city)}</span>`;
      if (quote) {
        const best = Math.max(...quote.kinds.filter(k => k.in_range).map(k => k.profit));
        html += quote.error ? `<br><span class="bad">${esc(quote.error)}</span>` : Number.isFinite(best) ? `<br>${Math.round(quote.demand)} passengers a day<br>Best plane: ${gain(best)}/day` : '<br><span class="bad">Too far for any plane</span>';
      }
    }
  } else if (hover?.airport !== undefined) {
    const a = S.airports[hover.airport];
    html = `<b>${a.code}</b> ${esc(a.city)}, ${esc(S.countries[a.country].name)}<br>${a.used} of ${a.slots} slots used<br><span class="dim">Drag to open a route</span>`;
  } else if (hover?.route) {
    const r = S.routes.find(q => q.id === hover.route);
    if (r) html = `<b style="color:${S.airlines[r.airline].color}">${esc(S.airlines[r.airline].name)}</b><br>${code(r.a)} – ${code(r.b)}<br>${Math.round(r.load * 100)}% full, $${Math.round(r.price)} fare`;
  }
  t.hidden = !html; t.innerHTML = html;
  t.style.left = Math.min(x + 16, W - 280) + 'px'; t.style.top = Math.min(y + 16, H - 100) + 'px';
}

// ---- panels -----------------------------------------------------------------
function select(s) {
  sel = s; quote = null; ideas = null; allPlanes = false; pairCode = null; paint('panel', '');
  render(); $('panel').scrollTop = 0; refresh();
}
async function refresh() {
  if (!S || !sel) return;
  const s = sel, r = s.type === 'route' && S.routes.find(q => q.id === s.id);
  if (s.type === 'ideas') { const list = await get('/api/ideas'); if (sel === s && S) { ideas = list; render(); } }
  else if (s.type === 'open' || (r && r.airline === S.me)) {
    const q = await getQuote(r ? r.a : s.a, r ? r.b : s.b);
    if (sel === s && S) { quote = q; render(); }
  }
}
const painted = {};
function paint(id, html) {
  if (painted[id] === html || (pressing && html)) return; // never swap a button out mid-click
  painted[id] = html; $(id).innerHTML = html;
}
const btn = (act, label, args = {}, cls = '', off = false) => `<button class="${cls}" data-act="${act}" data-args="${esc(JSON.stringify(args))}" ${off ? 'disabled' : ''}>${label}</button>`;
const bar = (v, color, middle) => `<div class="bar"><i style="left:0;width:${Math.max(0, Math.min(100, v))}%;background:${color}"></i>${middle ? '<u></u>' : ''}</div>`;
const mood = v => v > 40 ? 'loves you' : v > 12 ? 'likes you' : v > -12 ? 'neutral' : v > -45 ? 'annoyed' : 'furious';
const row = (a, b) => `<div class="row"><span class="dim">${a}</span><span>${b}</span></div>`;
const note = (text, cls = '', name = 'bulb') => `<div class="note ${cls}">${icon(name)}<span>${text}</span></div>`;
const banner = (title, sub, a, color) => `<div class="banner" style="--c:${color || a.color}">${a ? tail(a, 46) : ''}<div><h2>${esc(title)}</h2><p>${sub}</p></div></div>`;
const dial = v => { const n = 2 * Math.PI * 18, c = v > 0.6 ? 'var(--good)' : 'var(--bad)'; return `<svg class="dial" viewBox="0 0 46 46"><circle cx="23" cy="23" r="18" fill="none" stroke="#ddd5c1" stroke-width="6"/><circle cx="23" cy="23" r="18" fill="none" stroke="${c}" stroke-width="6" stroke-linecap="round" stroke-dasharray="${n * v} ${n}" transform="rotate(-90 23 23)"/><text x="23" y="27.5" text-anchor="middle" font-size="12.5" font-weight="700" fill="currentColor">${Math.round(v * 100)}%</text></svg>`; };
const pass = (a, b, km, title, color) => `<div class="pass" style="--c:${color}"><small>${title}</small><div class="legs"><div><b>${code(a)}</b><small>${esc(WORLD.airports[a].city)}</small></div>
  <svg viewBox="0 0 120 38" preserveAspectRatio="xMidYMid meet" aria-hidden="true"><path d="M4 30Q60-4 116 30" fill="none" stroke="#fff" stroke-width="1.6" stroke-dasharray="2 4"/><g transform="translate(48 1)" fill="#fff">${ICONS.plane}</g><text x="60" y="36" text-anchor="middle" font-size="10.5" fill="#fff">${km ? Math.round(km).toLocaleString('en') + ' km' : ''}</text></svg>
  <div><b>${code(b)}</b><small>${esc(WORLD.airports[b].city)}</small></div></div></div><div class="tear"></div>`;

function planeChoices(act, args) {
  if (!quote) return '<p class="dim">Running the numbers…</p>';
  if (quote.error) return '';
  // Lead with free parked planes, then the best earners within reach, loans included.
  const reach = k => k.in_range && k.loan !== null, color = S.airlines[S.me].color;
  const list = [...quote.kinds].sort((x, y) => reach(y) - reach(x) || y.in_range - x.in_range || (y.price === 0) - (x.price === 0) || y.profit - x.profit);
  return (allPlanes ? list : list.slice(0, 3)).map(k => {
    const cost = k.price + (quote.fee || 0), go = { ...args, kind: k.kind };
    const what = !k.in_range ? 'can’t fly this far' : k.price ? `${usd(cost)} total` : `parked, ${cost ? `${usd(cost)} for slots` : 'free'}`;
    const inside = `${sideview(k.kind, color)}<b>${esc(k.name)}</b><span>${k.in_range ? gain(k.profit) + '/day' : ''}</span><small>${k.seats} seats, ${what}</small>`;
    if (!k.in_range || !k.short) return btn(act, inside, go, 'pick', !k.in_range);
    return `<div class="pick">${inside}<div class="acts"><small class="bad">You’re ${usd(k.short)} short.${k.loan === null ? ' The bank won’t lend that much.' : ''}</small>${k.loan === null ? '' : btn(act, `Borrow ${usd(k.loan)} and buy`, { ...go, borrow: true })}</div></div>`;
  }).join('') + `<div class="acts">${btn('all_planes', allPlanes ? 'Show the best three' : `Show all ${list.length} planes`)}</div>`;
}

function panelHtml() {
  const A = S.airports, me = S.me, my = S.airlines[me];
  if (sel.type === 'ideas') return banner('Where to fly next', 'The best routes within your reach', my) + '<div class="body">' + (!ideas ? '<p class="dim">Asking your planners…</p>' : ideas.length ? ideas.map(i =>
    btn('idea', `<b>${code(i.a)} – ${code(i.b)}</b><span>${gain(i.profit)}/day</span><small>${esc(WORLD.airports[i.a].city)} to ${esc(WORLD.airports[i.b].city)}<br>${i.route === null ? '' : 'Add a plane: '}${esc(i.name)}, ${i.cost ? usd(i.cost) : 'free'}${i.loan ? `, needs a ${usd(i.loan)} loan` : ''}${i.rivals ? `<br><span class="bad">${i.rivals} rival${i.rivals > 1 ? 's' : ''} there already</span>` : ''}</small>`, { a: i.a, b: i.b, route: i.route }, 'pick')).join('')
    + '<p class="dim">Estimates assume the standard fare and that nobody follows you in.</p>' : note('Nothing pays off right now. Save up, repay debt or raise fares on full routes.')) + '</div>';
  if (sel.type === 'open') {
    const names = (quote?.rivals || []).map(i => S.airlines[i].name);
    return pass(sel.a, sel.b, quote?.km, 'New route', my.color) + '<div class="body">' + (quote ? `<div class="trio"><div><b>${Math.round(quote.demand)}</b><small>people a day</small></div><div><b>$${Math.round(quote.fare)}</b><small>usual fare</small></div><div><b>${quote.fee === null ? '–' : usd(quote.fee)}</b><small>for slots</small></div></div>`
      + (quote.error ? note(esc(quote.error), 'bad', 'alert') : names.length ? note(`${esc(names.join(', '))} already fl${names.length > 1 ? 'y' : 'ies'} this. They won’t like it.`, 'bad', 'flame') : note('Nobody flies this yet.', 'ok', 'star')) : '')
      + (quote?.error ? '' : '<h3>Launch with</h3>') + planeChoices('open_route', { a: code(sel.a), b: code(sel.b) }) + '</div>';
  }
  if (sel.type === 'route') {
    const r = S.routes.find(q => q.id === sel.id); if (!r) return null;
    const l = S.airlines[r.airline], foes = S.routes.filter(q => q.a === r.a && q.b === r.b && q.airline !== r.airline);
    const head = pass(r.a, r.b, r.km, esc(l.name), l.color) + `<div class="body"><div class="trio"><div>${dial(r.load)}<small>full</small></div><div><b>${Math.round(r.pax)}</b><small>people a day</small></div><div><b>${r.airline === me ? gain(r.profit) : `$${Math.round(r.price)}`}</b><small>${r.airline === me ? 'profit a day' : 'fare'}</small></div></div>`;
    const fleet = r.planes.map(p => `<div class="row"><span>${sideview(p.kind, l.color, 92)}</span><span>${esc(model(p.kind).name)}<br><small class="dim">${p.ready_in ? `ready in ${p.ready_in} days` : p.cond < 45 ? '<span class="bad">worn out</span>' : 'flying'}</small></span></div>`).join('');
    if (r.airline !== me) return head + `<h3>Planes</h3>${fleet}<div class="acts">${btn('fly_here', S.routes.some(q => q.airline === me && q.a === r.a && q.b === r.b) ? 'Go to your route' : 'Compete here', { a: r.a, b: r.b }, 'go')}${btn('airline', `Talk to ${esc(l.name)}`, { i: r.airline })}</div></div>`;
    return head + (r.advice ? note(esc(r.advice), r.profit < 0 && r.opened + 3 < S.day ? 'bad' : '') : note('This route is doing well.', 'ok', 'star'))
      + `<h3>Fare: $<span id="fareval">${Math.round(r.price / r.fare * r.set_fare)}</span>${r.fare < r.set_fare ? ` <span class="bad">(war price $${Math.round(r.price)})</span>` : ''}</h3>`
      + `<input type="range" aria-label="Fare" id="fare" min="0.5" max="1.6" step="0.02" value="${r.set_fare}" data-base="${r.price / r.fare}" data-route="${r.id}">`
      + `<div class="row dim"><small>Cheap and full</small><small>Pricey and empty</small></div>`
      + foes.map(q => row(`<span style="color:${S.airlines[q.airline].color}">${esc(S.airlines[q.airline].name)}</span>`, `$${Math.round(q.price)}, ${Math.round(q.load * 100)}% full`)).join('')
      + (foes.length ? `<div class="acts">${btn('set_match', r.matching ? '✓ Matching cheapest rival' : 'Always match cheapest rival', { route: r.id, on: !r.matching })}</div>` : '')
      + `<h3>Your planes here</h3>${fleet}<h3>Add a plane</h3>` + planeChoices('add_plane', { route: r.id })
      + `<div class="acts">${r.planes.length > 1 ? btn('remove_plane', 'Park a plane', { route: r.id }) : ''}${btn('close_route', 'Close route', { route: r.id }, 'danger')}</div></div>`;
  }
  if (sel.type === 'airport') {
    const a = A[sel.i], c = S.countries[a.country], here = S.routes.filter(r => r.a === sel.i || r.b === sel.i);
    const count = S.airlines.map((l, i) => [l, here.filter(r => r.airline === i).length]).filter(x => x[1]).sort((x, y) => y[1] - x[1]);
    const q = S.auctions.find(q => q.airport === sel.i), min = q && q.bid * (q.leader === null ? 1 : 1.1);
    const pips = count.flatMap(([l, n]) => Array(n).fill(l.color));
    return `<div class="banner" style="--c:${count[0]?.[0].color || '#46606d'}"><div><h2 style="font:800 40px/1 var(--code)">${a.code}</h2><p>${esc(a.city)}, ${esc(c.name)}</p></div></div><div class="body">`
      + (a.closed ? note(`Closed by storms for ${a.closed} more days`, 'bad', 'alert') : '') + (a.festive ? note(`Festival crowds for ${a.festive} more days`, 'ok', 'star') : '')
      + row('Slots', `${a.used} of ${a.slots}${a.used >= a.slots ? ' <span class="bad">full</span>' : ''}`) + `<div class="pips">${Array.from({ length: Math.max(a.slots, a.used) }, (_, i) => `<i style="${i < pips.length ? `background:${pips[i]}` : i < a.used ? 'background:#a9a08a' : ''}"></i>`).join('')}</div>`
      + row('Next slot costs you', a.held ? 'nothing, you hold one' : usd(a.fee))
      + (q ? `<h3>Slot auction, ${q.ends_in} days left</h3>${row(q.leader === null ? 'Opening bid' : `${esc(S.airlines[q.leader].name)} leads`, usd(q.bid))}<div class="acts">${btn('bid', q.leader === me ? 'You’re winning' : `Bid ${usd(min)}`, { airport: a.code, amount: min }, 'go', q.leader === me || min > S.self.cash)}</div>` : '')
      + '<h3>Who flies here</h3>' + (count.map(([l, n]) => `<div class="row"><span style="display:flex;gap:8px;align-items:center">${tail(l, 24)}${esc(l.name)}</span><span>${n} route${n > 1 ? 's' : ''}</span></div>`).join('') || '<p class="dim">Nobody. Yet.</p>')
      + `<h3>${esc(c.name)} ${mood(c.opinion)}</h3>` + bar((c.opinion + 100) / 2, c.opinion < 0 ? 'var(--bad)' : 'var(--good)', true)
      + row('Monopoly heat', `${Math.round(c.heat)}%`) + bar(c.heat, '#d9691e') + (c.heat > 50 ? note('Regulators are building a case against you.', 'bad', 'capitol') : '')
      + `<div class="acts">${btn('lobby', c.lobby_in ? `Lobbied, wait ${c.lobby_in} days` : 'Lobby the government, $2.0M', { country: a.country }, '', !!c.lobby_in || S.self.cash < 2e6)}</div></div>`;
  }
  if (sel.type === 'airline') {
    const l = S.airlines[sel.i], to = sel.i, who = S.players[to], deal = (key, d, label) => l[key]
      ? btn('break_deal', `Tear up ${label}`, { with: to, deal: d }, 'danger') : btn('propose', l.pending.includes(d) ? `${label} offered…` : `Offer ${label}`, { to, deal: d }, '', l.war || l.pending.includes(d));
    return banner(l.name, `${who === 'human' ? 'A player, ' : who === 'agent' ? 'An AI agent, ' : ''}${usd(l.value)}, based at ${code(l.home)}`, l) + '<div class="body">'
      + row('How they feel about you', who ? 'ask them' : mood(l.relation)) + bar((l.relation + 100) / 2, l.relation < 0 ? 'var(--bad)' : 'var(--good)', true)
      + row('Reputation with passengers', Math.round(l.rep)) + bar(l.rep, l.color) + row('Keeps their word', Math.round(l.trust)) + bar(l.trust, l.trust < 40 ? 'var(--bad)' : l.color)
      + (l.war ? note('<b>Fare war.</b> Shared routes are stuck at rock-bottom fares. Whoever gives in leaves their best one.', 'bad', 'flame') + `<div class="acts">${btn('concede', 'Surrender', { to }, 'danger')}</div>` : '')
      + `<h3>Deals</h3><p class="dim">Codeshare: you both draw more passengers.<br>Non-compete: no new routes on top of each other.</p><div class="acts">${deal('codeshare', 'codeshare', 'codeshare')}${deal('non_compete', 'non_compete', 'non-compete')}</div>`
      + (l.codeshare || l.non_compete ? '<p class="dim">Breaking a deal costs you 25 trust with everyone.</p>' : '')
      + (l.war ? '' : `<h3>Hostilities</h3>${l.truce ? '<p class="dim">A truce is in force.</p>' : l.shared ? `<p class="dim">You overlap on ${l.shared} route${l.shared > 1 ? 's' : ''}.</p>` : '<p class="dim">You need a shared route to start a fare war.</p>'}<div class="acts">${btn('declare_war', 'Start a fare war', { on: to }, 'danger', l.truce || !l.shared)}</div>`)
      + (S.host && who ? `<h3>Seat</h3><div class="acts">${btn('release', 'Hand this airline to the computer', { airline: to }, 'danger')}</div>` : '') + '</div>';
  }
  const s = S.self, pay = Math.min(10e6, s.debt), loan = Math.min(10e6, s.credit);
  return banner(my.name, `${usd(my.value)}, based at ${code(my.home)}`, my) + '<div class="body">' + row('Cash', usd(s.cash)) + row('Debt (10% a year)', usd(s.debt)) + row('Bank will lend', usd(s.credit))
    + `<div class="acts">${btn('borrow', `Borrow ${usd(loan)}`, { amount: loan }, '', loan < 1e5)}${btn('repay', `Repay ${usd(pay)}`, { amount: pay }, '', pay < 1 || s.cash < pay)}</div>`
    + `<h3>Standing</h3>` + row('Reputation with passengers', Math.round(my.rep)) + bar(my.rep, 'var(--me)') + row('Trust from other airlines', Math.round(my.trust)) + bar(my.trust, 'var(--me)')
    + '<h3>Maintenance</h3><p class="dim">Lean saves 30% on upkeep. Then things start falling off.</p><div class="acts">' + ['lean', 'standard', 'premium'].map(l => btn('set_upkeep', l[0].toUpperCase() + l.slice(1), { level: l }, s.upkeep === l ? 'go' : '')).join('') + '</div>'
    + '<h3>Parked planes</h3>' + (s.idle.some(Boolean) ? WORLD.kinds.map((k, i) => s.idle[i] ? `<div class="row"><span>${sideview(k.kind, my.color, 92)}${s.idle[i]} × ${esc(k.name)}</span>${btn('sell_plane', 'Sell one', { kind: k.kind })}</div>` : '').join('') : '<p class="dim">None. Everything’s flying.</p>')
    + '<h3>Play together</h3>' + (S.lan ? `<p>Friends on your Wi-Fi can pick their own airline at <b>${esc(S.lan)}</b></p>` : '<p class="dim">Start the game with --lan to let other devices join.</p>')
    + (pairCode ? `<p>To fly <b>${esc(my.name)}</b> from another device, enter this code there within 5 minutes:</p><div class="bigcode">${pairCode}</div>` : `<div class="acts">${btn('pair', 'Move to another device')}</div>`)
    + `<div class="acts" style="margin-top:18px">${btn('leave', 'Leave this airline', {}, 'danger')}${S.host ? btn('restart', 'New game…', {}, 'danger') : ''}</div></div>`;
}

function render() {
  if (!S) return;
  const html = sel ? panelHtml() : null;
  if (sel && html === null) sel = null;
  $('panel').hidden = !sel;
  if (sel) paint('panel', `<button class="x" data-act="shut" aria-label="Close">×</button>${html}`);
}

function sparkline(list) {
  if (list.length < 3) return '';
  const lo = Math.min(...list), span = Math.max(...list) - lo || 1;
  return `<svg width="58" height="24" viewBox="0 0 58 24" aria-hidden="true"><path d="${list.map((v, i) => `${i ? 'L' : 'M'}${(i / (list.length - 1) * 56 + 1).toFixed(1)} ${(22 - (v - lo) / span * 20).toFixed(1)}`).join('')}" fill="none" stroke="var(--me)" stroke-width="2" stroke-linejoin="round"/></svg>`;
}

function update() {
  const me = S.airlines[S.me], s = S.self, past = [...history.values()];
  history.set(S.day, S.airlines.map(a => a.value)); if (history.size > 90) history.delete(history.keys().next().value);
  document.documentElement.style.setProperty('--me', me.color);
  const order = S.airlines.map((a, i) => i).sort((x, y) => S.airlines[y].value - S.airlines[x].value), rank = order.indexOf(S.me) + 1;
  paint('company', `${tail(me, 38)}<span>${esc(me.name)}<small>#${rank} of ${S.airlines.length}</small></span>`);
  const stat = (name, label, value, extra = '') => `<div>${icon(name)}<span><small>${label}</small><b>${value}</b></span>${extra}</div>`;
  paint('stats', stat('coin', 'Cash', `<span class="${s.cash < 0 ? 'bad' : ''}">${usd(s.cash)}</span>`) + stat('trend', 'Per day', gain(s.net)) + stat('trophy', 'Value', usd(me.value), W > 900 ? sparkline(past.map(p => p[S.me])) : '')
    + stat('drop', s.cheap_fuel ? 'Fuel, 35% off' : 'Fuel price', `<span class="${S.fuel > 1.25 ? 'bad' : ''}">${Math.round(S.fuel * 100)}%</span>`) + (s.red_days ? `<div class="bad">${icon('alert')}<span><small>Bankrupt in</small><b>${30 - s.red_days} days</b></span></div>` : ''));
  paint('ideas', `${icon('bulb')}<span>Where to fly?</span>`);
  $('ideas').setAttribute('aria-label', 'Where to fly?');
  paint('mode', `Map: ${MODES[mode]}`);
  $('date').textContent = `Year ${Math.min(3, Math.floor(S.day / 365) + 1)}, day ${S.finished ? 365 : S.day % 365 + 1}`;
  document.querySelectorAll('[data-speed]').forEach(b => b.classList.toggle('on', +b.dataset.speed === S.speed));
  const top1 = Math.max(1, S.airlines[order[0]].value), old = past[Math.max(0, past.length - 30)];
  paint('rivals', order.map(i => {
    const a = S.airlines[i], who = S.players[i], move = old && past.length > 5 ? (a.value > old[i] * 1.02 ? ' <span class="good">▲</span>' : a.value < old[i] * 0.98 ? ' <span class="bad">▼</span>' : '') : '';
    const say = i === S.me ? 'You' : (who === 'human' ? 'Player, ' : who === 'agent' ? 'AI agent, ' : '') + (a.war ? '<span class="bad">fare war!</span>' : [a.codeshare && 'codeshare', a.non_compete && 'non-compete'].filter(Boolean).join(', ') || (who ? 'no deals' : mood(a.relation)));
    return `<button class="${i === S.me ? 'me' : ''}" data-act="${i === S.me ? 'company' : 'airline'}" data-args='{"i":${i}}'>${tail(a, 30)}<b>${esc(a.name)}</b><span>${usd(a.value)}${move}</span><small>${say}</small><i style="width:${Math.max(2, a.value / top1 * 100).toFixed(0)}%;background:${a.color}"></i></button>`;
  }).join(''));
  document.documentElement.style.setProperty('--rivals', `${$('rivals').offsetHeight}px`);
  paint('inbox', S.offers.map(o => { const f = S.airlines[o.from]; return `<div class="mail" style="--c:${f.color}">${tail(f, 34)}<p><b>${esc(f.name)}</b> offers a ${o.deal === 'codeshare' ? 'codeshare' : 'non-compete'}.<br><span class="dim">${o.expires - S.day} days to answer</span></p><div class="acts">${btn('respond', 'Accept', { offer: o.id, accept: true }, 'go')}${btn('respond', 'Refuse', { offer: o.id, accept: false })}</div></div>`; }).join(''));
  paint('news', '<h2>The Daily Runway</h2>' + S.news.slice(0, 7).map(n => `<p class="${esc(n.kind)}" title="Day ${n.day}">${icon(NEWS_ICON[n.kind])}<span>${esc(n.text)}</span></p>`).join(''));
  const newest = S.news[0]?.id || 0;
  if (seenNews !== null) for (const n of S.news.filter(n => n.id > seenNews).reverse())
    if (n.kind === 'war' || n.kind === 'betrayal' ? n.text.includes(me.name) : n.kind === 'incident' || n.kind === 'politics' || n.kind === 'card' ? n.who === S.me : n.kind === 'world') toast(n.text);
  seenNews = newest;
  modal(); render();
}

// ---- modals -----------------------------------------------------------------
const carrierPicker = () => `<label for="cr">Your airline</label><select id="cr">${WORLD.carriers.map(c => `<option value="${c.code}">${esc(c.name)}, ${esc(WORLD.airports.find(a => a.code === c.home).city)}</option>`).join('')}</select>`;
const fleetArt = () => `<div class="scene" style="background:linear-gradient(#7fb6d2,#d9ecf3)"><svg viewBox="0 0 400 110" preserveAspectRatio="xMidYMid slice" aria-hidden="true"><g fill="#fff" opacity=".7"><ellipse cx="70" cy="88" rx="70" ry="18"/><ellipse cx="130" cy="98" rx="80" ry="20"/><ellipse cx="330" cy="30" rx="50" ry="10"/><ellipse cx="320" cy="96" rx="90" ry="20"/></g></svg><div style="position:relative">${sideview('b789', '#00704a', 270)}</div></div>`;
let modalKey = '';
function modal() {
  const c = S?.self.card, company = S && S.players.filter(p => p === 'human').length > 1;
  const key = L ? `lobby${L.fresh}${L.can_start}${L.finished}${L.airlines.map(a => a.name + a.player).join()}` : intro ? 'intro' : S.finished ? `end${S.host}` : c ? `card${c.id}-${c.expires}` : '';
  if (key === modalKey) return;
  modalKey = key; $('modal').hidden = !key;
  const soft = key.startsWith('card') && company;
  $('modal').className = soft ? 'soft' : '';
  let art = '', h = '';
  if (L) {
    art = fleetArt();
    const pair = `<label for="code">Already playing on another device? Enter its code</label><div class="codebox"><input id="code" inputmode="numeric" maxlength="6" placeholder="6 digits">${btn('usecode', 'Connect')}</div>`;
    if (L.fresh) h = `<h1>Run an airline. Make enemies.</h1><ul><li><b>Drag from one airport to another</b> to open a route.</li><li>Click a route to change its fare or add planes.</li><li>Click a rival to make deals, or break them.</li></ul><p>Most valuable airline after three years wins.</p>${carrierPicker()}${btn('begin', 'Take off', {}, 'go wide')}`;
    else h = `<h1>Pick your airline</h1><p>The game is on day ${L.day} of ${L.days}. You take over the airline’s planes, debts and enemies.</p>`
      + L.airlines.map((a, i) => a.player ? `<div class="pick seat">${tail(a, 34)}<span><b>${esc(a.name)}</b><br><small>${a.player === 'agent' ? 'Flown by an AI agent' : 'Taken by a player'}</small></span>${L.local ? btn('release', 'Free this seat', { airline: i }, 'danger') : ''}</div>`
        : btn('join', `${tail(a, 34)}<span><b>${esc(a.name)}</b><br><small>${a.home}</small></span><span>Play</span>`, { airline: i }, 'pick seat', L.finished)).join('')
      + pair + (L.can_start ? `<h1 style="font-size:19px;margin-top:24px">Or start a new game</h1><p class="dim">This ends the current one.</p>${carrierPicker()}${btn('begin', 'Start new game', {}, 'danger wide')}` : '');
  } else if (key === 'intro') { art = fleetArt(); h = `<h1>Start a new game?</h1><p>This ends the current game for everyone. Other players will need to pick an airline again.</p>${carrierPicker()}${btn('begin', 'Start new game', {}, 'go wide')}${btn('cancel', 'Keep playing', {}, 'wide')}`; }
  else if (key.startsWith('end')) { const o = [...S.airlines].sort((a, b) => b.value - a.value); art = scene(7); h = `<h1>${o[0] === S.airlines[S.me] ? 'You rule the skies' : `${esc(o[0].name)} wins`}</h1>${o.map((a, i) => `<div class="row"><span style="display:flex;gap:9px;align-items:center">${i + 1}. ${tail(a, 26)} ${esc(a.name)}</span><b>${usd(a.value)}</b></div>`).join('')}${S.host ? btn('restart', 'Play again', {}, 'go wide') : '<p class="dim">The host can start the next game.</p>'}`; }
  else if (key) { art = scene(c.id); h = `<h1>${esc(c.title)}</h1><p>${esc(c.text)}</p>` + [0, 1].map(i => btn('choose', `<b>${esc(c.options[i])}</b><small>${esc(c.hints[i])}</small>`, { option: i }, 'pick')).join('') + (soft ? '<p class="dim">Answer within 10 days, or your staff will take the second option.</p>' : ''); }
  $('modal').innerHTML = key ? `<div role="dialog" ${soft ? '' : 'aria-modal="true"'}>${art}<div class="in">${h}</div></div>` : '';
  if (!soft) $('modal').querySelector('button,select')?.focus({ preventScroll: true });
}

// ---- input ------------------------------------------------------------------
addEventListener('pointerdown', e => { pressing = e.target !== cv; }, true);
addEventListener('pointerup', () => setTimeout(() => { pressing = false; }, 0), true);
addEventListener('pointercancel', () => { pressing = false; }, true);
document.addEventListener('input', e => { if (e.target.id === 'fare') $('fareval').textContent = Math.round(e.target.value * e.target.dataset.base); });
document.addEventListener('change', e => { if (e.target.id === 'fare') { cmd('set_fare', { route: +e.target.dataset.route, fare: +e.target.value }); e.target.blur(); } });
const showRoute = (a, b) => { const r = S.routes.find(q => q.airline === S.me && q.a === Math.min(a, b) && q.b === Math.max(a, b)); select(r ? { type: 'route', id: r.id } : { type: 'open', a, b }); };
const ACTIONS = {
  shut: () => select(null),
  company: () => select({ type: 'company' }),
  airline: a => select({ type: 'airline', i: a.i }),
  ideas: () => select(sel?.type === 'ideas' ? null : { type: 'ideas' }),
  idea: a => showRoute(a.a, a.b),
  fly_here: a => showRoute(a.a, a.b),
  all_planes: () => { allPlanes = !allPlanes; render(); },
  mode: () => { const m = Object.keys(MODES); mode = m[(m.indexOf(mode) + 1) % m.length]; paint('mode', `Map: ${MODES[mode]}`); },
  zoom: a => zoom(a.f, W / 2, H / 2),
  home: () => fit(),
  globe: () => globe(),
  restart: async () => { intro = true; await post('/api/speed', { speed: 0 }); modal(); },
  cancel: () => { intro = false; modal(); },
  begin: async () => { if (await post('/api/new', { carrier: $('cr').value })) { intro = false; seenNews = null; legs.clear(); history.clear(); fit(); select({ type: 'ideas' }); modal(); await post('/api/speed', { speed: 1 }); } },
  join: async a => { if (await post('/api/join', a)) select({ type: 'company' }); },
  usecode: () => post('/api/join', { code: $('code').value }),
  pair: async () => { const r = await post('/api/pair', {}); if (r) { pairCode = r.code; render(); } },
  release: a => post('/api/release', a),
  leave: async () => { if (await post('/api/leave', {})) { store.key = ''; await poll(true); } },
};
document.addEventListener('click', async e => {
  const b = e.target.closest('button'); if (!b || !WORLD) return;
  if (b.dataset.speed) return post('/api/speed', { speed: +b.dataset.speed });
  const act = b.dataset.act, args = JSON.parse(b.dataset.args || '{}');
  if (!act) return;
  if (ACTIONS[act]) return ACTIONS[act](args);
  const ok = await cmd(act, args);
  if (ok && act === 'open_route') { const r = [...S.routes].reverse().find(q => q.airline === S.me); if (r) select({ type: 'route', id: r.id }); }
  else if (ok) refresh();
});
addEventListener('keydown', e => {
  if (!S || /INPUT|SELECT/.test(e.target.tagName) || (!$('modal').hidden && $('modal').className !== 'soft')) return;
  if (e.code === 'Space') { e.preventDefault(); if (S.speed) lastSpeed = S.speed; post('/api/speed', { speed: S.speed ? 0 : lastSpeed }); }
  else if ('123'.includes(e.key)) post('/api/speed', { speed: +e.key });
  else if (e.key === 'Escape') select(null);
});

addEventListener('resize', resize);
(async () => {
  resize(); requestAnimationFrame(draw);
  WORLD = await (await fetch('/api/world')).json();
  await poll(); setInterval(poll, 250); setInterval(refresh, 1500);
  const [shapes, lines] = await Promise.all(['/countries.json', '/borders.json'].map(async f => (await fetch(f)).json()));
  allLand = new Path2D();
  const ready = shapes.map(s => {
    const path = new Path2D(), b = [9, 9, -9, -9]; let big = b, most = 0;
    for (const poly of s.p) {
      const box = [9, 9, -9, -9];
      for (const ring of poly) { ring.forEach((p, i) => { const [x, y] = merc(...p); path[i ? 'lineTo' : 'moveTo'](x, y); box[0] = Math.min(box[0], x); box[1] = Math.min(box[1], y); box[2] = Math.max(box[2], x); box[3] = Math.max(box[3], y); }); path.closePath(); }
      const area = (box[2] - box[0]) * (box[3] - box[1]); if (area > most) { most = area; big = box; }
      for (const i of [0, 1]) { b[i] = Math.min(b[i], box[i]); b[i + 2] = Math.max(b[i + 2], box[i + 2]); }
    }
    allLand.addPath(path);
    return { c: s.c, name: s.n.toUpperCase(), at: merc(s.x, s.y), path, b, big };
  });
  disputed = new Path2D(); for (const l of lines) l.forEach((p, i) => disputed[i ? 'lineTo' : 'moveTo'](...merc(...p)));
  lands = ready;
})();
