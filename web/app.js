'use strict';
const $ = id => document.getElementById(id);
const cv = $('map');
const esc = s => String(s).replace(/[&<>"']/g, c => `&#${c.charCodeAt(0)};`);
const usd = v => { const s = v < 0 ? '−' : '', a = Math.abs(v); return s + (a >= 1e9 ? `$${(a / 1e9).toFixed(2)}B` : a >= 1e8 ? `$${Math.round(a / 1e6)}M` : a >= 1e6 ? `$${(a / 1e6).toFixed(1)}M` : a >= 1e4 ? `$${Math.round(a / 1e3)}K` : a >= 1e3 ? `$${(a / 1e3).toFixed(1).replace('.0', '')}K` : `$${Math.round(a)}`); };
const gain = v => `<span class="${v < 0 ? 'bad' : 'good'}">${v < 0 ? '' : '+'}${usd(v)}</span>`;
const model = kind => WORLD.kinds.find(k => k.kind === kind);

let WORLD = null, S = null, L = null, sel = null, quote = null, ideas = null, fits = null, holders = null, view = null, drag = null, hover = null;
let past = null, askedPast = 0; // everyone's value, day by day, for the race chart
let seenNews = null, pressing = false, intro = false, pairCode = null, lastSpeed = 1, visual = 0, lastFrame = 0;
const legs = new Map();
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
async function getQuote(a, b, cargo, plan) { const q = await get(`/api/quote?a=${code(a)}&b=${code(b)}${cargo ? '&cargo=1' : ''}${plan ? `&fare=${plan.fare}&service=${plan.service}` : ''}`); return q && { ...q, a, b }; }
let polling = null, asOf = null, build = null;
// Ask again just after the next day starts, so days tick by evenly however fast they go.
let nextDay = Infinity;
async function follow() { await poll(); setTimeout(follow, Math.max(30, Math.min(250, nextDay + 12 - performance.now()))); }
async function poll(fresh) {
  if (polling) { await polling; if (!fresh) return; }
  await (polling = load().catch(() => { /* retried on the next poll */ }).finally(() => { polling = null; }));
}
async function load() {
  const r = store.key ? await fetch(`/api/state${S ? `?seen=${S.version}` : ''}`, { headers: auth() }) : { status: 401 };
  if (r.status === 401) {
    if (S) { S = null; sel = null; legs.clear(); seenNews = null; readNews = null; trail = []; picking = peek = shop = null; document.body.classList.remove('open'); }
    L = await (await fetch('/api/lobby')).json();
    ['card', 'next', 'top', 'dock', 'tools', 'panel', 'peek', 'pickbar'].forEach(id => { $(id).hidden = true; }); paint('inbox', '');
    return modal();
  }
  const s = await r.json();
  if (s.same) { nextDay = Math.max(nextDay, performance.now() + 15); S.self.cash = s.cash; S.self.net = s.net; return card(); } // same day, nobody did anything: only the money moved
  s.airports = WORLD.airports.map((a, i) => ({ ...a, ...s.airports[i] }));
  s.countries = WORLD.countries.map((name, i) => ({ name, ...s.countries[i] }));
  build ??= s.build; if (s.build !== build) return location.reload(); // the game was updated
  nextDay = s.speed ? performance.now() + (Math.floor(s.time) + 1 - s.time) * s.day_secs * 1000 : Infinity;
  const first = !S, before = S;
  S = s; L = null;
  if (first) { ['card', 'top', 'dock', 'tools'].forEach(id => { $(id).hidden = false; }); fit(); }
  else if (before.speed !== s.speed && s.speed_by !== null && s.speed_by !== s.me) toast(`${s.airlines[s.speed_by].name} ${s.speed ? `set the speed to ${s.speed}` : 'paused the game'}`);
  update(true);
  if (racing() && past?.day !== S.day && Date.now() - askedPast > 1500) refresh();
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
let W = 0, H = 0, mode = 'plain';
const MODES = { plain: 'Plain map', airlines: 'Who’s dominant', relations: 'Who likes you' };
function resize() {
  const d = Math.min(2, devicePixelRatio || 1); W = innerWidth; H = innerHeight;
  pen.cv.width = W * d; pen.cv.height = H * d; changed = dirty = true;
  if (!view) globe();
  look(view.k);
}
const minZoom = () => Math.max(W / TAU, 120);
function look(k, x = view.x, y = view.y) { view = { k: Math.max(minZoom(), Math.min(9000, k)), x: wrap(x), y: Math.max(-2.3, Math.min(1, y)) }; }
function globe() { view = { k: minZoom(), x: 0.6, y: -0.45 }; }
function fit(list = null) {
  // Frame home and everywhere you fly, clear of the side panels.
  const home = S.airlines[S.me].home, h = WORLD.airports[home], own = list || S.routes.filter(r => r.airline === S.me).flatMap(r => [r.a, r.b]);
  let x0 = -0.62, x1 = 0.22, y0 = -0.24, y1 = 0.3;
  const [hx, hy] = merc(h.lon, h.lat);
  for (const i of own) { const [x, y] = merc(WORLD.airports[i].lon, WORLD.airports[i].lat), d = wrap(x - hx); x0 = Math.min(x0, d); x1 = Math.max(x1, d); y0 = Math.min(y0, y - hy); y1 = Math.max(y1, y - hy); }
  const [l, r] = W > 900 ? [dealing ? 430 : 60, sel ? 520 : 60] : [40, 40], k = Math.min((W - l - r) / (x1 - x0), (H - 200) / (y1 - y0), 1500);
  look(k, hx + (x0 + x1) / 2 - (l - r) / 2 / Math.max(k, minZoom()), hy + (y0 + y1) / 2);
}
/** Pull back far enough to see where you could fly. */
function globeFrom(i) { const a = WORLD.airports[i], [x, y] = merc(a.lon, a.lat), far = Math.max(...reachable()); look(Math.min(H / 2.6, W / 4) / (far / 6371) * 0.8, x, y); }
/** How far each plane you could use will go. */
const reachable = () => [...WORLD.kinds.filter(k => !!k.cargo === !!picking?.cargo && k.stage <= S.growth.stage).map(k => k.range), ...S.fleet.filter(p => p.route === null && !!model(p.kind).cargo === !!picking?.cargo).map(p => p.range), 0];
const km = (i, j) => { const [p, q] = [WORLD.airports[i], WORLD.airports[j]], t = Math.PI / 180, h = Math.sin((q.lat - p.lat) * t / 2) ** 2 + Math.cos(p.lat * t) * Math.cos(q.lat * t) * Math.sin((q.lon - p.lon) * t / 2) ** 2; return 12742 * Math.asin(Math.sqrt(h)); };
// Every place is drawn on whichever copy of the world is nearest the middle of the screen.
const place = i => { const [x, y] = at(i); return [wrap(x - view.x) * view.k + W / 2, (y - view.y) * view.k + H / 2]; };

const rgb = h => [1, 3, 5].map(i => parseInt(h.slice(i, i + 2), 16));
const mix = (a, b, t) => { const p = rgb(a), q = rgb(b); return `rgb(${p.map((v, i) => Math.round(v + (q[i] - v) * t)).join()})`; };

/** The colour of a country's land in the current map mode. */
function landColor(s) {
  const paper = '#fdf5e2';
  if (mode === 'airlines' && s.leader !== null) return mix(paper, S.airlines[s.leader].color, 0.42);
  if (mode === 'relations' && Math.abs(s.opinion) > 2) return mix(paper, s.opinion > 0 ? '#1f9a5c' : '#d0304a', Math.min(0.75, 0.15 + Math.abs(s.opinion) / 90));
  return paper;
}

// The map is one WebGL canvas (see gl.js). Workers paint the land, lines and airports in tiles, which stay on the graphics
// card, so moving the map only copies pictures and never waits.
const pen = new Pen($('map').firstElementChild), ruler = document.createElement('canvas').getContext('2d');
const land = { still: 0 };
let dirty = true, drawn = null, changed = true; // `dirty`: the lines or airports changed. `drawn`: the view last drawn. `changed`: there's a new picture to show
const ratio = () => Math.min(2, devicePixelRatio || 1);
// land.js draws each tile of land once per zoom level. Under them lies one rough picture of the whole world, so
// there's never a hole.
const TILE = 512, painter = new Worker('/land.js'), old = { tiles: new Map(), k: 0 };
let tiles = new Map(), world = null, batch = 0, sought = '';
painter.onmessage = ({ data: m }) => {
  if (m.world) { world?.pic.close(); world = { ...m.world, pic: pen.picture(m.world.pic) }; changed = true; } else arrived.push(m);
};
// Tiles go to the graphics card a few at a time, what's on screen first, so a batch of them can't hold up a frame.
let arrived = [];
function unpack(now) {
  if (!arrived.length) return;
  // Some are no longer any use: made for another zoom level, or far off screen by now.
  const set = m => m.pic ? m.batch === batch && tiles : [front, back].find(s => s?.id === m.id)?.pics, box = new Map([[tiles, span(land.k)], ...[front, back].filter(s => s).map(s => [s.pics, span(s.k)])]);
  const away = m => { const { x0, x1, y0, y1 } = box.get(set(m)), [x, y] = m.key.split(',').map(Number); return Math.max(x0 - x, x - x1, y0 - y, y - y1, 0); };
  arrived = arrived.filter(m => { const s = set(m); if (s && !s.has(m.key) && (m.far = away(m)) < 2) return true; m.pic ? m.pic.close() : spill(m.pics); return false; }).sort((a, b) => a.far - b.far);
  for (const t = performance.now(), most = now - land.still < 90 ? 0 : 1.2; arrived.length;) { // just one at a time while you zoom
    const m = arrived.shift(), s = set(m);
    s.set(m.key, m.pic ? pen.picture(m.pic) : m.pics.map((p, l) => p === 'same' ? pen.share([last, front].find(s => s?.id === m.id - 1)?.pics.get(m.key)?.[l]) : p && pen.picture(p))); if (s !== back?.pics) changed = true;
    if (performance.now() - t >= most) break;
  }
}
const drop = m => { for (const t of m.values()) t.close(); m.clear(); };
/** Where the middle of the map is on screen. Counts on past the date line, so crossing it doesn't throw tiles away. */
function anchor() { land.x = (land.x ?? view.x) + wrap(view.x - (land.x ?? view.x)); land.ox = Math.round(W / 2 - land.x * view.k); land.oy = Math.round(H / 2 - view.y * view.k); }
/** Which tiles made for zoom k are on screen, and how big they are there. */
const span = k => { const size = TILE * view.k / k, { ox, oy } = land; return { size, x0: Math.floor(-ox / size), x1: Math.floor((W - ox) / size), y0: Math.floor(-oy / size), y1: Math.floor((H - oy) / size) }; };
/** Copy a set of tiles to the screen. Rounding both edges keeps neighbours touching. */
function lay(k, tile) { const { size, x0, x1, y0, y1 } = span(k), { ox, oy } = land; for (let y = y0; y <= y1; y++) for (let x = x0; x <= x1; x++) { const t = tile(`${x},${y}`); if (!t) continue; const l = Math.round(ox + x * size), u = Math.round(oy + y * size); pen.drawImage(t, l, u, Math.round(ox + (x + 1) * size) - l, Math.round(oy + (y + 1) * size) - u); } }
/** The tiles still missing, nearest the middle first, with a ring around the screen for the next drag. */
function missing(set, k, mine) {
  const here = new Set(arrived.filter(mine).map(m => m.key));
  const { x0, x1, y0, y1 } = span(k), mx = (x0 + x1) / 2, my = (y0 + y1) / 2, list = [], off = ([x, y]) => (x < x0 || x > x1 || y < y0 || y > y1 ? 1e3 : 0) + Math.hypot(x - mx, y - my);
  for (let y = y0 - 1; y <= y1 + 1; y++) for (let x = x0 - 1; x <= x1 + 1; x++) if (!set.has(`${x},${y}`) && !here.has(`${x},${y}`)) list.push([x, y]);
  return list.sort((p, q) => off(p) - off(q));
}
/** Forget tiles far off screen once there are a lot of them. */
function prune(set, k, close) {
  const { x0, x1, y0, y1 } = span(k), most = 1.8 * (x1 - x0 + 3) * (y1 - y0 + 3); if (set.size <= most) return;
  for (const [key, t] of set) { const [x, y] = key.split(',').map(Number); if (set.size > most / 2 && (x < x0 - 1 || x > x1 + 1 || y < y0 - 1 || y > y1 + 1)) { close(t); set.delete(key); } }
}
/** Work out which land to show, and ask for what's missing. */
function planLand(now) {
  const d = ratio(), paints = S && mode !== 'plain' ? S.countries.map(landColor) : [], look = d + paints.join();
  if (land.lk !== view.k) { land.still = now; land.lk = view.k; }
  // While you zoom the old tiles are stretched. New ones are drawn once you stop, over the old until they're all there.
  if (land.look !== look || land.k !== view.k && now - land.still > 90) {
    if (tiles.size) { drop(old.tiles); old.tiles = tiles; old.k = land.k; tiles = new Map(); }
    if (land.look !== look) painter.postMessage({ paints, d });
    land.look = look; land.k = view.k; batch++; sought = ''; changed = true;
  }
  const { x0, x1, y0, y1 } = span(land.k); let holes = false;
  for (let y = y0; y <= y1; y++) for (let x = x0; x <= x1; x++) if (!tiles.has(`${x},${y}`)) holes = true;
  const want = `${batch}|${x0},${x1},${y0},${y1}`;
  if (land.k === view.k && sought !== want) {
    sought = want; painter.postMessage({ batch, k: land.k, list: missing(tiles, land.k, m => m.batch === batch) }); prune(tiles, land.k, t => t.close());
  }
  land.holes = holes; if (!holes && old.tiles.size) drop(old.tiles);
}
function drawLand() {
  const { ox, oy } = land;
  if (land.holes) {
    if (world) { const w = TAU * view.k, h = world.h * view.k; for (let x = ox - Math.PI * view.k - Math.ceil((ox - Math.PI * view.k) / w) * w; x < W; x += w) pen.drawImage(world.pic, x, oy + world.y * view.k, w, h); }
    if (old.k) lay(old.k, key => old.tiles.get(key));
  }
  lay(land.k, key => tiles.get(key));
}

// ink.js paints the lines and airports. `front` is what you see. When something changes, a new set is made in `back`
// and swapped in once it covers the screen. Tiles that came out the same are taken from the set before, `last`.
const inker = new Worker('/ink.js');
let front = null, back = null, last = null, draft = null, tapeK = 0, inks = 0, inkAt = 0;
const spill = pair => pair.forEach(p => p?.close?.());
inker.onmessage = ({ data }) => arrived.push(data);
/** Stands in for a canvas and writes down what's drawn, for ink.js. Each part comes with the box it fits in. */
class Tape { parts = []; part(...b) { this.parts.push({ b, o: this.o = [] }); } measureText(t) { ruler.font = this.type; return ruler.measureText(t); } }
for (const f of ['beginPath', 'moveTo', 'quadraticCurveTo', 'arc', 'roundRect', 'stroke', 'fill', 'fillText', 'setLineDash']) Tape.prototype[f] = function (...a) { this.o.push([f, ...a]); };
for (const p of ['strokeStyle', 'fillStyle', 'lineWidth', 'globalAlpha', 'font']) Object.defineProperty(Tape.prototype, p, { set(v) { if (p === 'font') this.type = v; this.o.push([`=${p}`, v]); } });
function planInk(now) {
  const d = ratio(), k = view.k;
  // While you zoom, the lines and labels are stretched until they'd look wrong. Writing new tapes takes a while, so it's
  // spread over three frames.
  if (draft) {
    if (!draft.spots) draft.spots = JSON.stringify(drawSpots());
    else {
      const t = draft, near = front?.k === t.k && front.d === t.d; draft = null;
      if (!near || t.lines !== front.lines || t.spots !== front.spots) {
        back = { ...t, id: ++inks, pics: new Map(), sought: '' };
        inker.postMessage({ tape: true, id: inks, k: t.k, d: t.d, lines: t.lines === front?.lines ? null : t.lines, spots: t.spots === front?.spots ? null : t.spots, have: near ? [...front.pics.keys()] : [] });
      }
    }
  } else if (!back && (dirty || front.k !== k || front.d !== d) && !(front && front.k !== k && now - land.still < 90 && (now - inkAt < 300 || k < front.k * 1.7 && k > front.k * 0.75))) {
    inkAt = now; tapeK = k; dirty = false; draft = { k, d, lines: JSON.stringify(drawLines()) };
  }
  const s = back || front; if (!s) return;
  const { x0, x1, y0, y1 } = span(s.k), want = [x0, x1, y0, y1].join();
  if (s.sought !== want) { s.sought = want; inker.postMessage({ id: s.id, list: missing(s.pics, s.k, m => m.id === s.id) }); prune(s.pics, s.k, spill); }
  if (back) {
    for (let y = y0; y <= y1; y++) for (let x = x0; x <= x1; x++) if (!back.pics.has(`${x},${y}`)) return;
    last?.pics.forEach(spill); last = front; front = back; back = null; changed = true;
  }
}
/** The lines (0) or the airports (1). */
const drawInk = l => front && lay(front.k, key => front.pics.get(key)?.[l]);
const at = i => { const a = WORLD.airports[i]; return a.m || (a.m = merc(a.lon, a.lat)); };
/** A route's line on the map itself, with the box around it. It never changes, so it's worked out once. */
const arcs = new Map();
function arc(r) {
  const key = (r.a * 1000 + r.b) * 100 + (r.airline ?? 0); let v = arcs.get(key); if (v) return v;
  const p = at(r.a), q = [...at(r.b)];
  if (q[0] - p[0] > Math.PI) q[0] -= TAU; else if (p[0] - q[0] > Math.PI) q[0] += TAU;
  // Bow each airline's line a little differently so shared routes stay readable.
  const dx = q[0] - p[0], dy = q[1] - p[1], bow = 0.09 + (r.airline ?? 0) * 0.022, s = dx > 0 ? 1 : -1;
  const c = [(p[0] + q[0]) / 2 + dy * bow * s, (p[1] + q[1]) / 2 - dx * bow * s];
  v = { c: [p, c, q], box: [Math.min(p[0], c[0], q[0]), Math.min(p[1], c[1], q[1]), Math.max(p[0], c[0], q[0]), Math.max(p[1], c[1], q[1])] };
  arcs.set(key, v); return v;
}
/** The route's line on screen, once for each copy of the world where you can see it. */
function curves(r) {
  const { c, box } = arc(r), k = view.k, ox = W / 2 - view.x * k, oy = H / 2 - view.y * k, out = [];
  if (box[3] * k + oy < -20 || box[1] * k + oy > H + 20) return out;
  for (const n of [-TAU, 0, TAU]) if ((box[2] + n) * k + ox > -20 && (box[0] + n) * k + ox < W + 20) out.push(c.map(([x, y]) => [(x + n) * k + ox, y * k + oy]));
  return out;
}
/** The same line for a tape, which has the map's middle at 0, 0. */
const flat = (g, r) => { const k = tapeK, { c, box: b } = arc(r); g.part(b[0] * k - 12, b[1] * k - 12, b[2] * k + 12, b[3] * k + 12); return [c.map(([x, y]) => [x * k, y * k])]; };
const bend = (g, c) => { g.moveTo(c[0][0], c[0][1]); g.quadraticCurveTo(c[1][0], c[1][1], c[2][0], c[2][1]); };
const along = ([p, c, q], t) => [0, 1].map(i => (1 - t) ** 2 * p[i] + 2 * t * (1 - t) * c[i] + t * t * q[i]);

function planeShape(g, kind) {
  g.beginPath();
  if (['atr42', 'atr72', 'dh8d', 'at7f'].includes(kind)) { // straight wings and propellers
    g.rect(-7, -1, 14, 2); g.rect(-0.5, -8, 2.2, 16); g.rect(-7, -3, 1.6, 6); g.rect(1.5, -3.8, 2, 1.4); g.rect(1.5, 2.4, 2, 1.4); return;
  }
  g.moveTo(7, 0); g.lineTo(2, -1.2); g.lineTo(-2, -6); g.lineTo(-3.4, -6); g.lineTo(-1.4, -1.2); g.lineTo(-5, -1); g.lineTo(-6.6, -3); g.lineTo(-7.4, -3); g.lineTo(-6.6, 0);
  g.lineTo(-7.4, 3); g.lineTo(-6.6, 3); g.lineTo(-5, 1); g.lineTo(-1.4, 1.2); g.lineTo(-3.4, 6); g.lineTo(-2, 6); g.lineTo(2, 1.2); g.closePath();
}
// Planes are drawn in three sizes and scaled from the nearest one up, so zooming never has to draw new ones.
const SIZES = [0.65, 0.95, 1.35], SHADE = '#1b2f3a';
/** The name of a plane's picture. Each one is drawn once, then stamped. */
const face = (kind, color, s, outline) => {
  const key = `${kind}${color}${s}${outline}${ratio()}`;
  if (!pen.makes.has(key)) pen.makes.set(key, () => {
    const size = s * (0.45 + model(kind).span / 62) * ratio(), half = Math.ceil(10 * size) + 1, c = document.createElement('canvas'), g = c.getContext('2d', { willReadFrequently: true });
    c.width = c.height = 2 * half; g.translate(half, half); g.scale(size, size); g.fillStyle = color; g.strokeStyle = '#fff'; g.lineWidth = 2.4; g.lineJoin = 'round';
    planeShape(g, kind); if (outline) g.stroke(); g.fill(); return c;
  });
  return key;
};
/** Draw every kind of plane in the game before the map moves for the first time. */
function hangar() {
  const seen = new Set(), all = [];
  for (const r of S.routes) for (const p of r.planes) {
    const mine = r.airline === S.me, key = p.kind + r.airline; if (seen.has(key)) continue; seen.add(key);
    for (const s of SIZES) { all.push(face(p.kind, S.airlines[r.airline].color, s, mine)); if (mine) all.push(face(p.kind, SHADE, s, false)); }
  }
  pen.stock(all);
}

const visible = () => { if (dealing) return [...S.routes]; const focus = sel?.type === 'airline' ? sel.i : null; return S.routes.filter(r => r.airline === S.me || showRivals && !picking || r.airline === focus || sel?.type === 'route' && sel.id === r.id).sort((a, b) => (a.airline === S.me) - (b.airline === S.me)); };
const chosen = r => sel?.type === 'route' && sel.id === r.id || peek === r.id || hover?.route === r.id;
const losing = r => r.airline === S.me && r.profit < 0 && S.day > r.opened + 14;
function drawRoute(g, r, fade = 1) {
  const d = shownDeal(), cs = g instanceof Tape ? flat(g, r) : curves(r);
  if (d && !chosen(r)) { // an open deal: only the routes it's about stand out
    const mine = d.mine.includes(r.id), on = mine || d.theirs.includes(r.id);
    for (const c of cs) {
      g.beginPath(); bend(g, c); if (!on) { g.globalAlpha = 0.08; g.strokeStyle = '#33435f'; g.lineWidth = 1; g.stroke(); continue; }
      g.globalAlpha = 0.9; g.strokeStyle = '#fff'; g.lineWidth = mine ? 8 : 5; g.stroke(); g.globalAlpha = 1; g.strokeStyle = S.airlines[r.airline].color; g.lineWidth = mine ? 4.5 : 2.4; g.stroke();
    }
    g.globalAlpha = 1; return;
  }
  const focus = sel?.type === 'airline' ? sel.i : null, mine = r.airline === S.me, up = chosen(r), dash = losing(r) || r.cargo ? [6, 7] : [];
  const alpha = up ? 1 : focus !== null ? (r.airline === focus ? 0.95 : 0.08) : mine ? (picking ? 0.35 : 0.95) : 0.3;
  for (const c of cs) {
    if (mine || up || r.airline === focus) { g.beginPath(); bend(g, c); g.strokeStyle = '#fff'; g.lineWidth = up ? 9 : 4.5; g.globalAlpha = alpha * (up ? 1 : 0.55); g.stroke(); }
    g.beginPath(); bend(g, c); g.strokeStyle = S.airlines[r.airline].color; g.lineWidth = up ? 5 : mine ? 2.2 : 1.2; g.globalAlpha = alpha * fade; g.setLineDash(dash); g.stroke(); g.setLineDash([]);
  }
  g.globalAlpha = 1;
}
let order = [];
function drawLines() {
  const g = new Tape(); order = visible(); const d = shownDeal();
  if (d) { const rank = r => d.mine.includes(r.id) ? 2 : d.theirs.includes(r.id) ? 1 : 0; order.sort((a, b) => rank(a) - rank(b)); }
  for (const r of order) if ((d || !losing(r)) && !chosen(r)) drawRoute(g, r);
  if (d) order = order.filter(r => d.mine.includes(r.id) || d.theirs.includes(r.id));
  return g.parts;
}

// How smoothly the map drags on this screen. After a longer drag it goes in the server's log.
let beats = [], beat0 = 0;
function smooth(now) {
  if (drag?.moved) { if (beat0) beats.push(now - beat0); beat0 = now; return; }
  if (beats.length > 5) { const all = beats.reduce((a, b) => a + b, 0), f = beats.sort((a, b) => a - b); if (all > 700) post('/api/smooth', { fps: Math.round(1000 * f.length / all), slow: Math.round(f[Math.floor(f.length * 0.95)]), worst: Math.round(f.at(-1)), w: W, h: H, ratio: ratio(), zoom: Math.round(view.k) }); }
  beats = []; beat0 = 0;
}
function draw(now) {
  requestAnimationFrame(draw);
  const dt = Math.min(0.1, (now - lastFrame) / 1000); lastFrame = now;
  if (!view) return;
  if (!S && !drag) view.x = wrap(view.x + dt * 0.02);
  smooth(now);
  anchor(); unpack(now);
  if (!S) {
    if (drawn) { for (const s of [last, front, back]) s?.pics.forEach(spill); last = front = back = draft = drawn = null; dirty = true; }
    planLand(now); pen.begin(ratio()); drawLand(); pen.flush(); return;
  }
  const stale = dirty; if (!drawn) hangar();
  planInk(now); planLand(now);
  // With the game paused and nothing else going on there's nothing new to show.
  const busy = S.speed || drag?.moved || sel?.type === 'plan' || (sel?.type === 'ideas' || picking) && ideas, moved = !drawn || drawn.x !== view.x || drawn.y !== view.y || drawn.k !== view.k || drawn.hover !== hover?.route + '/' + hover?.airport;
  if (!busy && !stale && !moved && !changed && !drawn.busy) return;
  drawn = { ...view, hover: hover?.route + '/' + hover?.airport, busy }; changed = false;
  visual += dt * [0, 1, 1.9, 3.2][S.speed];
  pen.begin(ratio()); drawLand(); drawInk(0); drawSky(now); drawInk(1); pen.flush();
}

/** Planes, and everything else that moves or follows the mouse. */
function drawSky(now) {
  const cx = pen, color = S.airlines[S.me].color, small = Math.max(0.6, Math.min(1.15, view.k / 700)), focus = sel?.type === 'airline' ? sel.i : null;
  cx.globalAlpha = 1;
  const beat = S.speed ? (now / 1400) % 1 : 0.3; // rings around auctions and festivals
  for (const i of shown) {
    const auction = S.auctions.some(q => q.airport === i); if (!auction && !S.airports[i].festive) continue;
    const [x, y] = place(i); cx.strokeStyle = auction ? '#ffb11f' : '#d63fb8'; cx.globalAlpha = 1 - beat; cx.lineWidth = 3; cx.beginPath(); cx.arc(x, y, 10 * small + 22 * beat, 0, 7); cx.stroke();
  }
  const trails = Array.from({ length: 7 }, () => []), stamped = [], faces = [];
  for (const up of [false, true]) for (const r of order) if (chosen(r) === up && (up || losing(r) && !dealing)) drawRoute(cx, r, losing(r) && S.speed ? 0.6 + 0.4 * Math.sin(now / 160) : 1);
  // Planes are decoration: they show how busy a route is, not real positions.
  for (const r of order) {
    if (!r.planes.length || S.airports[r.a].closed || S.airports[r.b].closed || focus !== null && r.airline !== focus) continue;
    const mine = r.airline === S.me, cs = curves(r); if (!cs.length && !mine) continue;
    const size = small * (mine ? 1.15 : 0.8), tint = S.airlines[r.airline].color, kinds = faces[r.airline] ||= {}, made = SIZES.find(s => s >= size) || SIZES[2];
    for (const p of r.planes) {
      if (p.ready_in) continue;
      const trip = visual / (2.2 + r.km / 550) + (p.id * 0.618) % 1, leg = Math.floor(trip), f = trip - leg, back = leg % 2 === 1, t = back ? 1 - f : f, step = back ? -1 : 1;
      if (mine) { if (legs.has(p.id) && legs.get(p.id) !== leg && S.speed && r.pax > 0) float(back ? r.a : r.b, each(r)); legs.set(p.id, leg); }
      for (const [a, c, b] of cs) {
        const u = 1 - t, x = u * u * a[0] + 2 * t * u * c[0] + t * t * b[0], y = u * u * a[1] + 2 * t * u * c[1] + t * t * b[1];
        if (x < -90 || x > W + 90 || y < -90 || y > H + 90) continue;
        const dx = step * (u * (c[0] - a[0]) + t * (b[0] - c[0])), dy = step * (u * (c[1] - a[1]) + t * (b[1] - c[1])), n = Math.hypot(dx, dy) || 1;
        if (mine) { let q = [x, y]; for (let i = 0; i < 7; i++) { const v = t - step * (i + 1) * 0.014; if (v < 0 || v > 1) break; const o = along([a, c, b], v); trails[i].push([q, o]); q = o; } }
        stamped.push([kinds[p.kind] ||= [face(p.kind, tint, made, mine), mine && face(p.kind, SHADE, made, false), size / made], x, y, dx / n, dy / n]);
      }
    }
  }
  cx.strokeStyle = '#fff'; cx.lineWidth = 3.45 * small;
  trails.forEach((path, i) => { cx.globalAlpha = 0.8 * (1 - (i + 1) / 8); cx.beginPath(); cx.paths = path; cx.stroke(); });
  for (const [[look, shade, f], x, y, cos, sin] of stamped) {
    if (shade) { cx.globalAlpha = 0.2; cx.stamp(shade, x + 3, y + 6, cos * f, sin * f); }
    cx.globalAlpha = shade ? 1 : 0.85; cx.stamp(look, x, y, cos * f, sin * f);
  }
  cx.globalAlpha = 1;
  const flow = (path, style, width, dash, speed) => { cx.beginPath(); path(); cx.strokeStyle = style; cx.lineWidth = width; cx.setLineDash(dash); cx.lineDashOffset = -now / speed; cx.stroke(); cx.setLineDash([]); };
  if ((sel?.type === 'ideas' || picking) && ideas) for (const r of ideas) if (r.route === null) for (const c of curves({ ...r, airline: 1 })) flow(() => bend(cx, c), color, 2.5, [3, 8], 40);
  if (sel?.type === 'plan') for (const c of curves({ a: sel.a, b: sel.b, airline: S.me })) for (const [style, width] of [['#fff', 7], ['#17233f', 3.5]]) flow(() => bend(cx, c), style, width, [14, 11], 40);
  if (drag?.from !== undefined && drag.moved) for (const [style, width] of [['#fff', 7], [dragQuote?.error ? '#c3203a' : color, 3.5]]) flow(() => { cx.moveTo(...place(drag.from)); cx.lineTo(drag.x, drag.y); }, style, width, [10, 9], 30);
  for (const [h, who] of offLimits()) { const [x, y] = place(h); cx.strokeStyle = S.airlines[who].color; cx.lineWidth = 4; cx.beginPath(); cx.arc(x, y, 19, 0, 7); cx.moveTo(x - 13, y - 13); cx.lineTo(x + 13, y + 13); cx.stroke(); }
  const ring = hover?.airport ?? drag?.from;
  if (ring !== undefined) { const [x, y] = place(ring); cx.strokeStyle = '#17233f'; cx.lineWidth = 2.5; cx.beginPath(); cx.arc(x, y, 9 * Math.max(0.75, Math.min(1.1, view.k / 700)) + 6, 0, 7); cx.stroke(); }
}

/** A flight's earnings drift up from the airport it just reached. */
function float(i, v) {
  const [x, y] = place(i); if (x < 0 || x > W || y < 0 || y > H || $('floats').childElementCount > 13) return;
  const e = document.createElement('i'); e.textContent = `${v < 0 ? '' : '+'}${usd(v)}`; if (v < 0) e.className = 'bad';
  e.style.left = `${x}px`; e.style.top = `${y}px`; e.onanimationend = () => e.remove(); $('floats').append(e);
}

/** Which airports to draw: smaller ones appear as you zoom in. */
let shown = [], inRange = new Set();
function pickShown() {
  const k = tapeK, least = k < 330 ? 7 : k < 520 ? 5 : k < 800 ? 3 : k < 1250 ? 1.9 : 0, served = new Set(), mine = new Set(S.growth.hubs.map(h => h.airport));
  for (const r of S.routes) for (const i of [r.a, r.b]) if (r.airline === S.me) mine.add(i); else if (showRivals) served.add(i);
  if (sel?.type === 'airport') mine.add(sel.i);
  for (const [h] of offLimits()) mine.add(h);
  if (sel?.type === 'plan') { mine.add(sel.a); mine.add(sel.b); }
  if (sel?.type === 'ideas') ideas?.forEach(i => { mine.add(i.a); mine.add(i.b); });
  inRange = new Set();
  if (picking) { const far = Math.max(...reachable()), taken = new Set(mineRoutes().filter(r => r.cargo === picking.cargo && (r.a === picking.from || r.b === picking.from)).map(r => r.a + r.b - picking.from)); WORLD.airports.forEach((a, i) => { if (i !== picking.from && !taken.has(i) && km(i, picking.from) <= far) { inRange.add(i); mine.add(i); } }); }
  shown = WORLD.airports.map((a, i) => i).filter(i => {
    return mine.has(i) || WORLD.airports[i].size >= least - (served.has(i) ? 2 : 0);
  }).sort((x, y) => mine.has(y) - mine.has(x) || WORLD.airports[y].size - WORLD.airports[x].size);
}
function drawSpots() {
  const cx = new Tape(); pickShown();
  const color = S.airlines[S.me].color, hubs = new Set(S.growth.hubs.map(h => h.airport)), mine = new Set(mineRoutes().flatMap(r => [r.a, r.b])), small = Math.max(0.75, Math.min(1.1, tapeK / 700));
  const radius = i => (hubs.has(i) ? 9 : 6) * small, circle = (x, y, r) => { cx.beginPath(); cx.arc(x, y, r, 0, 7); };
  // Labels keep clear of dots and of each other.
  const dots = shown.map(i => [i, at(i)[0] * tapeK, at(i)[1] * tapeK]);
  const taken = dots.map(([i, x, y]) => { const q = radius(i) + 1; return [x - q, y - q, 2 * q, 2 * q]; });
  for (const [i, x, y] of [...dots].reverse()) {
    const a = S.airports[i], rad = radius(i), own = hubs.has(i) || mine.has(i); cx.part(x - 24, y - 24, x + 24, y + 24);
    if (hubs.has(i)) { cx.fillStyle = color; cx.globalAlpha = 0.2; circle(x, y, rad * 2.3); cx.fill(); cx.globalAlpha = 1; }
    if (inRange.has(i)) { cx.strokeStyle = '#12a05f'; cx.lineWidth = 3; circle(x, y, rad + 6); cx.stroke(); }
    cx.globalAlpha = picking && !inRange.has(i) && !hubs.has(i) ? 0.45 : 1;
    circle(x, y, rad); cx.fillStyle = a.closed ? '#8b97a8' : own ? color : '#fff'; cx.fill(); cx.strokeStyle = own || a.closed ? '#fff' : '#33435f'; cx.lineWidth = own ? 2.5 : 2; cx.stroke();
    if (hubs.has(i)) { cx.fillStyle = '#fff'; circle(x, y, rad * 0.35); cx.fill(); }
    cx.globalAlpha = 1;
  }
  const best = picking && ideas ? new Set(ideas.filter(i => i.route === null && i.hub === picking.from && i.cargo === picking.cargo).slice(0, 3).map(i => i.a + i.b - i.hub)) : new Set();
  const off = new Map(offLimits());
  // Hubs and best picks get their labels first.
  for (const [i, x, y] of [...dots].sort(([p], [q]) => off.has(q) - off.has(p) || hubs.has(q) - hubs.has(p) || best.has(q) - best.has(p))) {
    const a = S.airports[i], rad = off.has(i) ? 21 : radius(i), no = off.get(i), hub = hubs.has(i) || no !== undefined, pick = best.has(i);
    const type = cx.type = `800 ${hub ? 13 : 12}px Figtree, system-ui`;
    const text = no !== undefined ? `${a.code} · No hub for ${no === S.me ? 'you' : 'them'}` : hub ? `${a.code} · ${a.city}` : a.code + (a.closed ? ` closed ${a.closed}d` : ''), tag = pick ? '★ BEST PICK' : '', w1 = cx.measureText(text).width, w = w1 + 18 + (tag ? cx.measureText(tag).width + 20 : 0), h = hub ? 25 : 22;
    for (const [lx, ly] of [[x - w / 2, y + rad + 5], [x - w / 2, y - rad - 5 - h], [x + rad + 6, y - h / 2], [x - rad - 6 - w, y - h / 2]]) {
      if (taken.some(t => lx < t[0] + t[2] && lx + w > t[0] && ly < t[1] + t[3] && ly + h > t[1])) continue;
      taken.push([lx, ly, w, h]); cx.part(lx - 3, ly - 3, lx + w + 3, ly + h + 4); cx.font = type;
      for (const [o, style] of [[2, '#17233c0c'], [1, '#17233c1c'], [0, no !== undefined ? S.airlines[no].color : hub ? color : '#fff']]) { cx.fillStyle = style; cx.beginPath(); cx.roundRect(lx - o, ly - o + (o && 1), w + 2 * o, h + 2 * o, h / 2 + o); cx.fill(); } // two faint rims are far cheaper than a blurred shadow
      cx.fillStyle = hub ? '#fff' : '#17233c'; cx.fillText(text, lx + 9, ly + h / 2 + 0.5);
      if (tag) { cx.fillStyle = '#d9f4e4'; cx.beginPath(); cx.roundRect(lx + w1 + 13, ly + 3, w - w1 - 17, h - 6, h / 2); cx.fill(); cx.fillStyle = '#0b6a3d'; cx.fillText(tag, lx + w1 + 20, ly + h / 2 + 0.5); }
      break;
    }
  }
  return cx.parts;
}

function hitAirport(x, y) {
  let best = null, d = 22;
  for (const i of shown) { const p = place(i), q = Math.hypot(p[0] - x, p[1] - y); if (q < d) { d = q; best = i; } }
  return best;
}
function hitRoute(x, y) {
  let best = null, d = 9;
  for (const r of S.routes) if (r.airline === S.me || showRivals) for (const c of curves(r)) {
    if (Math.min(c[0][0], c[1][0], c[2][0]) > x + 12 || Math.max(c[0][0], c[1][0], c[2][0]) < x - 12 || Math.min(c[0][1], c[1][1], c[2][1]) > y + 12 || Math.max(c[0][1], c[1][1], c[2][1]) < y - 12) continue;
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
  if (g.from !== undefined && g.moved) { if (a !== null && a !== g.from) showRoute(g.from, a); return; }
  if (g.moved) return;
  if (picking) {
    if (a === null) return;
    if (S.growth.hubs.some(h => h.airport === a)) { picking.from = a; return render(); }
    if (!inRange.has(a)) return toast(mineRoutes().some(r => (r.a === a || r.b === a) && (r.a === picking.from || r.b === picking.from)) ? 'You already fly there' : 'None of your planes reach that far yet', true);
    return showRoute(picking.from, a, picking.cargo);
  }
  const r = a === null ? S.routes.find(q => q.id === hitRoute(e.clientX, e.clientY)) : null;
  if (a !== null) return select({ type: 'airport', i: a });
  if (!r) return select(null);
  if (r.airline !== S.me) return select({ type: 'route', id: r.id });
  select(null); peek = r.id; render();
});
cv.addEventListener('wheel', e => {
  e.preventDefault(); if (!view) return;
  zoom(Math.exp(-e.deltaY * 0.0012), e.clientX, e.clientY);
}, { passive: false });

let asked = '', dragQuote = null;
async function tip(x, y) {
  const t = $('tip');
  let html = '';
  if (drag?.from !== undefined && drag.moved) {
    const to = hover?.airport;
    if (to === undefined || to === drag.from) { html = `From <b>${code(drag.from)}</b> to…`; dragQuote = null; asked = ''; }
    else {
      const key = `${drag.from}-${to}`;
      if (asked !== key) { asked = key; dragQuote = null; getQuote(drag.from, to).then(q => { if (asked === key && drag) { dragQuote = q; tip(drag.x, drag.y); } }); }
      html = `<b>${code(drag.from)} – ${code(to)}</b> <span class="dim">${esc(WORLD.airports[to].city)}</span>`;
      if (dragQuote) {
        const best = Math.max(...dragQuote.kinds.filter(k => !k.error).map(k => k.profit));
        html += dragQuote.error ? `<br><span class="bad">${esc(dragQuote.error)}</span>` : Number.isFinite(best) ? `<br>${Math.round(dragQuote.demand)} passengers a day<br>Best plane: ${gain(best)}/day` : '<br><span class="bad">Too far for your planes</span>';
      }
    }
  } else if (hover?.airport !== undefined) {
    const a = S.airports[hover.airport];
    html = `<b>${a.code}</b> ${esc(a.city)}, ${esc(S.countries[a.country].name)}<br>${S.growth.hubs.some(h => h.airport === hover.airport) ? 'Your hub. Drag to open a route' : `${a.used} of ${a.slots} slots used`}`;
  } else if (hover?.route) {
    const r = S.routes.find(q => q.id === hover.route);
    if (r) html = `<b style="color:${S.airlines[r.airline].color}">${esc(S.airlines[r.airline].name)}</b><br>${code(r.a)} – ${code(r.b)}<br>${Math.round(r.load * 100)}% full, $${Math.round(r.price)} fare`;
  }
  t.hidden = !html; if (t.was !== html) t.innerHTML = t.was = html;
  t.style.left = Math.min(x + 16, W - 280) + 'px'; t.style.top = Math.min(y + 16, H - 100) + 'px';
}

// ---- panels -----------------------------------------------------------------
// `sel` is the open page. `trail` remembers the pages behind it for the back button.
let trail = [];
const ROOTS = ['routes', 'fleet', 'company', 'rivals', 'more'];
function select(s, back) {
  if (s && sel && !back && !ROOTS.includes(s.type) && JSON.stringify(s) !== JSON.stringify(sel)) trail.push(sel); else if (!back) trail = [];
  if (s && picking) picking = null;
  if (sel?.type !== s?.type || s?.type === 'plan') { quote = null; ideas = null; }
  sel = s; peek = null; pairCode = null; if (s) dealing = null;
  if (s?.type === 'news') readNews = S.news[0]?.id || 0;
  painted.panel = null; $('panel').innerHTML = '';
  if (s?.type === 'route') reveal(s.id);
  update(); refresh();
}
const racing = () => sel?.type === 'rivals' && !!sel.race;
/** Slide the map if you couldn't see the route you just opened. */
function reveal(id) {
  const r = S.routes.find(q => q.id === id); if (!r) return;
  const right = W > 760 ? W - 500 : W, low = W > 760 ? H : H * 0.32, [mx, my] = along(arc(r).c, 0.5), x = wrap(mx - view.x) * view.k + W / 2, y = (my - view.y) * view.k + H / 2;
  if (x > 40 && x < right - 40 && y > 60 && y < low - 20) return;
  look(view.k, view.x + (x - right / 2) / view.k, view.y + (y - low / 2) / view.k);
}
const goBack = () => select(trail.pop() || null, true);
async function refresh() {
  if (!S) return;
  const s = sel;
  if (racing()) { askedPast = Date.now(); const h = await get('/api/history'); if (S && h) { past = h; render(); } }
  if (s?.type === 'ideas' || picking) { const list = await get('/api/ideas'); if (S && (picking || sel === s)) { ideas = list; render(); } }
  if (s?.type === 'plane' && S.fleet.some(p => p.id === s.id)) { const f = await get(`/api/fits?plane=${s.id}`); if (S && f && sel === s) { fits = f; render(); } }
  if (s?.type === 'airport') { const h = await get(`/api/slots?airport=${code(s.i)}`); if (S && h && sel === s) { holders = h; render(); } }
  const r = s?.type === 'route' && S.routes.find(q => q.id === s.id);
  if (s?.type === 'plan' || (r && r.airline === S.me)) {
    const q = await getQuote(r ? r.a : s.a, r ? r.b : s.b, r ? r.cargo : s.cargo, s.type === 'plan' ? s : null);
    if (sel === s && S) { quote = q; if (q && s.type === 'plan' && !s.kind) s.kind = choices(q)[0]?.kind; render(); }
  }
}
const painted = {};
let missed = false, repainting = false;
function released() { pressing = false; if (missed) { missed = false; if (S) update(); } }
function paint(id, html) {
  if (painted[id] === html) return;
  if (pressing && html) { missed = true; return; } // never swap a button out mid-click: catch up when it ends
  painted[id] = html;
  const at = [...$(id).querySelectorAll('[data-scroll]')].map(e => [e.dataset.scroll, e.scrollTop]), had = document.activeElement?.closest?.('#' + id) && document.activeElement.dataset.act + document.activeElement.dataset.args;
  const typed = [...$(id).querySelectorAll('input[type=text]')].filter(e => e === document.activeElement || (e.dataset.keep && e.value !== e.defaultValue)).map(e => ({ id: e.id, value: e.value, on: e === document.activeElement, from: e.selectionStart, to: e.selectionEnd }));
  repainting = true; $(id).innerHTML = html; repainting = false;
  for (const t of typed) { const e = $(t.id); if (!e) continue; e.value = t.value; if (t.on) { e.focus({ preventScroll: true }); e.setSelectionRange(t.from, t.to); } }
  for (const [key, top] of at) { const e = $(id).querySelector(`[data-scroll="${key}"]`); if (e) e.scrollTop = top; }
  if (had) [...$(id).querySelectorAll('button')].find(b => b.dataset.act + b.dataset.args === had)?.focus({ preventScroll: true });
}

// ---- building blocks
const data = (act, args) => `data-act="${act}" data-args="${esc(JSON.stringify(args || {}))}"`;
const btn = (act, label, args, cls = '', off = false) => `<button class="btn ${cls}" ${data(act, args)} ${off ? 'disabled' : ''}>${label}</button>`;
const tint = (name, color) => `<div class="tint t-${color}">${icon(name)}</div>`;
const li = (left, title, sub, end, act, args) => { const tag = act ? 'button' : 'div'; return `<${tag} class="li" ${act ? data(act, args) : ''}>${left}<div><b>${title}</b><small>${sub}</small></div>${end ? `<div class="end">${end}</div>` : ''}${act ? icon('next', 'go') : ''}</${tag}>`; };
const list = html => `<div class="list">${html}</div>`;
const label = text => `<div class="label">${text}</div>`;
const box = (html, cls = '') => `<div class="box ${cls}">${html}</div>`;
const chip = (text, cls = '', name) => `<span class="chip ${cls}">${name ? icon(name) : ''}${text}</span>`;
const row = (a, b) => `<div class="row"><span class="dim">${a}</span><span>${b}</span></div>`;
const note = (text, cls = '', name = 'bulb') => `<div class="note ${cls}">${icon(name)}<span>${text}</span></div>`;
const bar = (v, color, middle) => `<div class="bar"><i style="width:${Math.max(0, Math.min(100, v))}%;background:${color}"></i>${middle ? '<u></u>' : ''}</div>`;
const prog = (v, color) => `<div class="prog" style="--c:${color || 'var(--gold)'}"><i style="width:${Math.max(0, Math.min(1, v)) * 100}%"></i></div>`;
const seg = (act, now, options) => `<div class="seg">${options.map(([v, text, args, off]) => `<button class="${v === now ? 'on' : ''}" aria-pressed="${v === now}" ${data(act, args ?? { v })} ${off ? 'disabled' : ''}>${text}</button>`).join('')}</div>`;
const stats = pairs => `<div class="stats">${pairs.map(([a, b]) => `<div><small>${a}</small><b>${b}</b></div>`).join('')}</div>`;
const mood = v => v > 40 ? 'loves you' : v > 12 ? 'likes you' : v > -12 ? 'neutral' : v > -45 ? 'annoyed' : 'furious';
const stars = v => `★ ${(v / 20).toFixed(1)}`;
const people = v => v >= 1e6 ? (v / 1e6).toFixed(1) + 'M' : v >= 1e4 ? Math.round(v / 1e3) + 'K' : Math.round(v).toLocaleString('en');
const city = i => esc(WORLD.airports[i].city);
const reg = p => `${S.airlines[S.me].code}-${String(p.no).padStart(3, '0')}`;
const TIERS = [['Budget', 0.8, 'Fills seats. Earns less from each.'], ['Recommended', 1, 'A fair price for the distance.'], ['Premium', 1.25, 'Earns more per seat. Fewer may book.']];
const SERVICE = [['Basic', 'basic', 3, 'Cheap to run. Drags your rating down.'], ['Comfort', 'comfort', 9, 'Balanced. Happier passengers.'], ['Premium', 'premium', 20, 'Pulls in passengers and lifts your rating.']];
/** A price you can type, next to the ready-made ones. */
const fareBox = (id, base, fare, route) => `<label class="money">$<input type="text" inputmode="decimal" autocomplete="off" aria-label="Your own price" id="${id}" value="${Math.round(base * fare)}" data-base="${base}" ${route === undefined ? '' : `data-route="${route}"`}></label>`;
const fareSpan = base => `$${Math.ceil(base * 0.5).toLocaleString('en')} to $${Math.floor(base * 1.6).toLocaleString('en')}`;
/** What the bank would add to cover `cost`: 0 if nothing, null if it refuses. Same sum as the server's. */
const loanFor = cost => { const short = cost - S.self.cash; return short <= 0 ? 0 : short > S.self.credit ? null : Math.min(short + 1e6, S.self.credit); };
/** Yearly interest at a given debt, and what a change in the debt does to the daily bill. Same sums as the server's. */
const rateAt = debt => S.self.bank.low + S.self.bank.climb * Math.min(1, debt / S.self.bank.limit) ** 2, interest = debt => debt * rateAt(debt) / 365, percent = r => `${(r * 100).toFixed(1).replace('.0', '')}%`;
const loanTerms = loan => `It adds ${usd(interest(S.self.debt + loan) - interest(S.self.debt))} a day in interest, and all your debt then costs ${percent(rateAt(S.self.debt + loan))} a year.`;
/** Who you promised not to fly this pair, or not to open a hub here: an airline's index, or -1. */
const promised = test => S.airlines.findIndex(l => l.deals.some(d => d.deal === 'non_compete' && d.you_stay && test(d.you_stay)));
const barred = (a, b) => promised(s => s.routes.some(([x, y]) => x === Math.min(a, b) && y === Math.max(a, b))), barredHub = i => promised(s => s.hub === i);
const pactLeft = i => S.airlines[i].deals.find(d => d.deal === 'non_compete').ends_in;
const breakPact = (i, what) => note(`Your non-compete with ${esc(S.airlines[i].name)} rules out ${what} for ${pactLeft(i)} more days.`, 'bad', 'alert') + btn('break_deal', 'Break the non-compete', { with: i, deal: 'non_compete' }, 'red full');
const mineRoutes = () => S.routes.filter(r => r.airline === S.me);
/** Routes read outward from the hub. */
const ends = r => S.growth.hubs.some(h => h.airport === r.b) && !S.growth.hubs.some(h => h.airport === r.a) ? [r.b, r.a] : [r.a, r.b];
const each = r => r.trips ? r.profit / (2 * r.trips) : 0;
/** Blue banner on a route that loses money. */
const whyNote = w => { const lines = l => `<ul>${l.map(t => `<li>${esc(t)}</li>`).join('')}</ul>`; return note(`<b>Why it may be losing money</b>${lines(w.reasons)}${w.tips.length ? `<b>What to try</b>${lines(w.tips)}` : ''}${w.keep ? `<p>${esc(w.keep)}</p>` : ''}`, 'info'); };
const health = r => S.airports[r.a].closed || S.airports[r.b].closed ? ['Closed by storms', 'gold', 'alert', '#e0a100'] : S.day < r.opened + 8 ? ['New', 'blue', 'star', '#1f5fe0'] : r.profit < 0 ? ['Losing money', 'red', 'alert', '#c3203a'] : r.load > 0.85 ? ['Great', 'green', 'star', '#1aa867'] : ['Healthy', 'blue', 'check', '#1f5fe0'];
const units = (r, n) => r.cargo ? `${people(n)} t` : people(n);

const choices = q => [...q.kinds].filter(k => !k.error).sort((x, y) => (y.loan !== null) - (x.loan !== null) || (y.price === 0) - (x.price === 0) || y.profit - x.profit);
const fitChip = (k, all) => k.profit < 0 ? chip('Would lose money', 'red', 'alert') : k.price === 0 ? chip('Parked, ready to go', 'green', 'check') : k === all.reduce((a, b) => b.profit > a.profit ? b : a) ? chip('Best fit', 'green', 'star') : k.load > 0.75 ? chip('Good fit', 'blue', 'check') : chip(quote.cargo ? 'Too much space' : 'Too many seats', 'gold');
const planeRow = (k, all, act, args, on) => `<button class="pick ${on ? 'on' : ''}" ${data(act, args)}>${photo(k.kind, S.airlines[S.me].color)}<div><b>${esc(k.name)}</b><small>${k.seats} ${quote.cargo ? 'tonnes' : 'seats'}, ${k.price ? usd(k.price) : 'free'}</small>${fitChip(k, all)}</div><div class="end">${gain(k.profit)}<small>a day</small></div></button>`;

const change = d => `<small class="chg ${d < 0 ? 'bad' : 'good'}">${d < 0 ? '▼' : '▲'} ${usd(Math.abs(d))}</small>`;
const ranked = v => v.map((_, i) => i).sort((x, y) => v[y] - v[x]);
const trace = q => 'M' + q.map(p => p.map(n => n.toFixed(1)).join(' ')).join('L');
/** A month of an airline's value, small enough to sit in a row. */
function spark(a, w = 72, h = 30) {
  const v = [...a.trend.map(x => x * 1e5), a.value], lo = Math.min(...v), hi = Math.max(...v), r = Math.max(hi - lo, Math.abs(hi) * 0.06, 1), q = v.map((x, i) => [4 + i / (v.length - 1) * (w - 8), h - 4 - (x - lo) / r * (h - 8)]), end = q[q.length - 1];
  return `<svg class="spark" viewBox="0 0 ${w} ${h}" aria-hidden="true"><path d="${trace(q)}" fill="none" stroke="${a.color}" stroke-width="2" stroke-linejoin="round" stroke-linecap="round"/><circle cx="${end[0]}" cy="${end[1]}" r="3" fill="${a.color}"/></svg>`;
}
/** Everyone's value on one chart, over the last `n` days. */
function raceChart(past, n, order) {
  const w = 412, h = 224, left = 46, right = w - 34, rows = past.worth.map(v => v.slice(-n - 1).map(x => x * 1e5)), all = rows.flat();
  const top = Math.max(...all, 1e6), low = Math.min(0, ...all), step = [1, 2, 2.5, 5, 10].map(m => m * 10 ** Math.floor(Math.log10((top - low) / 4))).find(s => (top - low) / s <= 4.5), least = Math.floor(low / step) * step, most = Math.ceil(top / step) * step;
  const X = i => left + i / n * (right - left), Y = v => h - 24 - (v - least) / (most - least) * (h - 36), ticks = []; for (let v = least; v <= most + 1; v += step) ticks.push(v);
  const names = [...order].sort((x, y) => rows[y][n] - rows[x][n]).map(i => ({ i, y: Y(rows[i][n]) }));
  for (let k = 1; k < names.length; k++) names[k].y = Math.max(names[k].y, names[k - 1].y + 13);
  for (let k = names.length - 1, floor = h - 20; k >= 0; k--) { names[k].y = Math.min(names[k].y, floor); floor = names[k].y - 13; }
  const short = v => v ? usd(v).replace(/\.0+(?=[MB])|(\.\d)0(?=B)/, '$1') : '$0';
  return `<svg class="race" viewBox="0 0 ${w} ${h}" role="img" aria-label="Company value of every airline over ${n} days">${ticks.map(v => `<line x1="${left}" x2="${right}" y1="${Y(v)}" y2="${Y(v)}"/><text x="${left - 7}" y="${Y(v) + 4}" text-anchor="end">${short(v)}</text>`).join('')}<text x="${left}" y="${h - 4}">Day ${past.day - n}</text><text x="${right}" y="${h - 4}" text-anchor="end">Day ${past.day}</text>`
    + [...order].sort((x, y) => (x === S.me) - (y === S.me)).map(i => `<path d="${trace(rows[i].map((v, k) => [X(k), Y(v)]))}" stroke="${S.airlines[i].color}" stroke-width="${i === S.me ? 3.6 : 1.8}"/>`).join('')
    + names.map(l => `<text x="${right + 7}" y="${l.y + 4}" class="who" style="fill:${S.airlines[l.i].color}">${S.airlines[l.i].code}</text>`).join('') + '</svg>';
}
/** What you can rank a rival's routes by: name, value, how to write it. */
const METRICS = {
  sales: ['Ticket sales', r => r.pax * r.price, (r, v) => `${usd(v)}<small>/day</small>`], pax: ['Passengers', r => r.pax + r.linked, (r, v) => `${units(r, v)}<small>/day</small>`], load: ['Fullest', r => r.load, (r, v) => `${Math.round(v * 100)}%`],
  fare: ['Fare', r => r.price, (r, v) => `$${Math.round(v).toLocaleString('en')}`], km: ['Distance', r => r.km, (r, v) => `${Math.round(v).toLocaleString('en')} km`], opened: ['Newest', r => r.opened, (r, v) => S.day - v < 1 ? 'today' : `${S.day - v} day${S.day - v === 1 ? '' : 's'} ago`],
};
const outward = (r, l) => l.hubs.includes(r.b) && !l.hubs.includes(r.a) ? [r.b, r.a] : [r.a, r.b];
function rivalRoutes(i) {
  const l = S.airlines[i], all = S.routes.filter(r => r.airline === i), cargo = !!sel.cargo && all.some(r => r.cargo), key = sel.sort || 'sales', [, of, say] = METRICS[key], flip = sel.up ? -1 : 1;
  const rows = all.filter(r => r.cargo === cargo).sort((x, y) => flip * (of(y) - of(x)) || x.id - y.id), top = Math.max(1e-9, ...rows.map(of)), mine = new Set(mineRoutes().map(r => `${r.a},${r.b},${r.cargo}`));
  const name = k => cargo ? { sales: 'Freight sales', pax: 'Tonnes', fare: 'Rate' }[k] || METRICS[k][0] : METRICS[k][0];
  return (all.some(r => r.cargo) ? seg('tweak', cargo, [[false, 'Passengers', { cargo: false }], [true, `Freight, ${all.filter(r => r.cargo).length}`, { cargo: true }]]) : '')
    + `<div class="sorts" role="group" aria-label="Sort by">${Object.keys(METRICS).map(k => `<button class="${k === key ? 'on' : ''}" aria-pressed="${k === key}" ${data('tweak', { sort: k, up: k === key && !sel.up })}>${name(k)}${k === key ? (sel.up ? ' ↑' : ' ↓') : ''}</button>`).join('')}</div>`
    + (rows.length ? list(rows.map(r => {
      const [a, b] = outward(r, l), kinds = [...new Set(r.planes.map(p => model(p.kind).name))].map(esc).join(', ');
      const facts = [city(b), key !== 'pax' && `${units(r, r.pax + r.linked)} a day`, key !== 'load' && `${Math.round(r.load * 100)}% full`, key !== 'fare' && `$${Math.round(r.price).toLocaleString('en')}`, kinds].filter(Boolean).join(' · ');
      return `<button class="ranked" ${data('route', { id: r.id })}><b>${code(a)} → ${code(b)}</b>${mine.has(`${r.a},${r.b},${r.cargo}`) ? chip('You fly this too', 'blue') : S.day - r.opened < 30 && key !== 'opened' ? chip('New', 'gold') : '<i></i>'}<span>${say(r, of(r))}</span>${key === 'opened' ? '' : bar(of(r) / top * 100, l.color)}<small>${facts}</small></button>`; }).join('')) : note(cargo ? 'No freight routes.' : 'No routes yet.'))
    + (rows.length ? `<p class="dim">${key === 'sales' ? 'Sales are passengers times fare, without people changing planes. ' : ''}Rivals keep their profits private.</p>`.replace('passengers times fare, without people changing planes', cargo ? 'tonnes times rate' : 'passengers times fare, without people changing planes') : '');
}

const PAGES = {
  routes() {
    const all = mineRoutes(), hubs = S.growth.hubs, cargo = !!sel.cargo, hub = sel.hub ?? 'all', sort = sel.sort || 'need';
    const rows = all.filter(r => r.cargo === cargo && (hub === 'all' || r.a === hub || r.b === hub)).sort((x, y) => sort === 'need' ? x.profit / (x.planes.length || 1) - y.profit / (y.planes.length || 1) : sort === 'load' ? y.load - x.load : y.profit - x.profit);
    const linked = all.reduce((n, r) => n + r.linked, 0) / 2, freight = S.growth.stage >= 3 || all.some(r => r.cargo);
    return { icon: 'route', tint: 'teal', title: 'Routes', sub: `${all.length} routes, ${S.fleet.length} planes`, html:
      (freight ? seg('tweak', cargo, [[false, 'Passengers', { cargo: false }], [true, `Freight, ${all.filter(r => r.cargo).length}`, { cargo: true }]]) : '')
      + `<div class="acts">${btn('pickroute', `${icon('plus')} New route`, { cargo }, 'orange')}${btn('ideas', `${icon('bulb')} Best ideas`)}</div>`
      + (hubs.length > 1 ? seg('tweak', hub, [['all', 'All', { hub: 'all' }], ...hubs.map(h => [h.airport, code(h.airport), { hub: h.airport }])]) : '')
      + seg('tweak', sort, [['need', 'Needs action', { sort: 'need' }], ['profit', 'Top earners', { sort: 'profit' }], ['load', 'Fullest', { sort: 'load' }]])
      + (linked > 1 && !cargo ? note(`About ${people(linked)} travellers a day change planes at your hub.`, 'ok', 'hub') : '')
      + (rows.map(r => { const [a, b] = ends(r), h = health(r); return `<button class="route" style="--c:${h[3]}" ${data('route', { id: r.id })}><b>${code(a)} → ${code(b)}</b>${chip(h[0], h[1], h[2])}<small>${city(b)}, ${r.planes.length} plane${r.planes.length === 1 ? '' : 's'}</small><span>${gain(r.profit)}<small>/day</small></span><small>${Math.round(r.load * 100)}% full</small>${r.medal ? chip(WORLD.mastery[r.medal - 1].name, 'gold', 'star') : '<span></span>'}</button>`; }).join('') || note(cargo ? 'No freight routes yet. Freighters share your hubs and earn from trade instead of tourists.' : 'No routes yet. Press New route, then pick somewhere on the map.')) };
  },
  ideas() {
    return { icon: 'bulb', tint: 'gold', title: 'Do this next', sub: 'The best moves within your reach', html: !ideas ? '<p class="dim">Asking your planners…</p>' : ideas.length ? list(ideas.map(i => {
      const far = i.a === i.hub ? i.b : i.a;
      return li(tint(i.cargo ? 'box' : i.route === null ? 'route' : 'plus', i.cargo ? 'teal' : 'green'), i.route === null ? `Open ${code(i.hub)} → ${code(far)}${i.cargo ? ' for freight' : ''}` : `Add a plane to ${code(i.hub)} → ${code(far)}`, `${city(far)} with ${i.kind === 'e190' || i.kind.startsWith('a') || i.kind.startsWith('e') ? 'an' : 'a'} ${esc(i.name)}, ${i.cost ? usd(i.cost) : 'free'}${i.loan ? `, needs a ${usd(i.loan)} loan` : ''}${i.rivals ? `<br><span class="bad">${i.rivals} rival${i.rivals > 1 ? 's' : ''} there already</span>` : ''}`, `${gain(i.profit)}<small>a day</small>`, 'idea', i); }).join(''))
      + '<p class="dim">Estimates assume a recommended fare, Comfort service and that nobody follows you in.</p>' : note('Nothing pays off right now. Save up, repay debt or raise fares on full routes.') };
  },
  plan() {
    const { a, b, cargo, step } = sel, q = quote, hubs = S.growth.hubs, me = S.airlines[S.me], k = q?.kinds.find(k => k.kind === sel.kind), opts = q ? choices(q) : [];
    const steps = `<div class="steps">${['Route', 'Plane', cargo ? 'Rate' : 'Tickets'].map((t, i) => `<span class="${i + 1 < step ? 'done' : i + 1 === step ? 'on' : ''}"><i>${i + 1 < step ? icon('check') : i + 1}</i>${t}</span>`).join('<u></u>')}</div>`;
    const top = { icon: 'route', tint: 'orange', title: cargo ? 'Plan freight route' : 'Plan route', sub: `${code(a)} → ${code(b)}` };
    if (!q) return { ...top, html: steps + '<p class="dim">Running the numbers…</p>' };
    const foes = q.rivals.map(i => S.airlines[i].name), high = q.demand > (cargo ? 70 : 450) ? ['High', 'green'] : q.demand > (cargo ? 25 : 150) ? ['Medium', 'blue'] : ['Low', 'gold'];
    if (step === 1) return { ...top, html: steps + box(`<h3>${city(a)} → ${city(b)}</h3><p>${esc(S.countries[WORLD.airports[b].country].name)}, ${mood(S.countries[WORLD.airports[b].country].opinion)}</p>`
        + (hubs.length > 1 ? `<small class="dim">Fly from</small>${seg('replan', a, hubs.filter(h => h.airport !== b).map(h => [h.airport, code(h.airport), { a: h.airport, kind: null }]))}` : '')
        + (S.growth.stage >= 3 ? seg('replan', cargo, [[false, 'Passengers', { cargo: false, kind: null }], [true, 'Freight', { cargo: true, kind: null }]]) : ''))
      + `<div class="grid2">${[['Demand', `${chip(high[0], high[1])} <small>${people(q.demand)} ${cargo ? 'tonnes' : 'people'}/day</small>`], ['Competition', foes.length ? chip(foes.length > 1 ? 'High' : 'Medium', foes.length > 1 ? 'red' : 'gold') : chip('None', 'green')], ['Distance', `<b>${Math.round(q.km).toLocaleString('en')} km</b>`], ['Slot fees', `<b>${q.fee === null ? '–' : q.fee ? usd(q.fee) : 'Free'}</b>`]].map(([t, v]) => box(`<small>${t}</small><div>${v}</div>`)).join('')}</div>`
      + (q.error ? (barred(a, b) >= 0 ? breakPact(barred(a, b), 'this route') : note(esc(q.error) + '.', 'bad', 'alert')) : (foes.length ? note(`${esc(foes.join(', '))} already fl${foes.length > 1 ? 'y' : 'ies'} this. They won’t like it.`, 'bad', 'flame') : note('Nobody flies this yet.', 'ok', 'star'))
        + (q.connecting > 1 ? note(`Up to ${people(q.connecting)} travellers a day would change planes at ${code(a)} to use this route.`, 'ok', 'hub') : '')),
      foot: btn('step', 'Continue', { step: 2 }, 'orange', !!q.error) };
    if (step === 2) return { ...top, html: steps + box(`<h3>Choose a plane</h3><p>Bigger isn’t better. Match the ${cargo ? 'space' : 'seats'} to the demand.</p>`) + (opts.slice(0, sel.all ? 99 : 4).map(k => planeRow(k, opts, 'replan', { kind: k.kind }, k.kind === sel.kind)).join('') || note(`None of the planes you can buy reach that far. ${S.growth.stage < 5 ? `Longer-range ones unlock at the ${WORLD.stages[S.growth.stage + 1]} stage.` : ''}`, 'bad', 'lock'))
      + (opts.length > 4 && !sel.all ? btn('replan', `Show all ${opts.length}`, { all: true }) : ''), foot: btn('step', 'Back', { step: 1 }) + btn('step', 'Continue', { step: 3 }, 'orange', !k) };
    const total = k.price + (q.fee || 0), tier = TIERS.find(t => t[1] === sel.fare), sv = SERVICE.find(s => s[1] === sel.service);
    return { ...top, html: steps + box(`<h3>${cargo ? 'Freight rate' : 'Ticket price'}</h3>${seg('replan', sel.fare, TIERS.map(t => [t[1], `${t[0]}<small>$${Math.round(q.fare * t[1]).toLocaleString('en')}</small>`, { fare: t[1] }]))}<div class="row"><span class="dim">Your own price<br><small>${fareSpan(q.fare)}</small></span>${fareBox('fare-plan', q.fare, sel.fare)}</div><p>${!tier ? '' : cargo ? ['Fills the hold. Earns less per tonne.', 'A fair rate for the distance.', 'Earns more per tonne. Fewer may ship.'][TIERS.indexOf(tier)] : tier[2]}</p>`)
      + (cargo ? '' : box(`<h3>Cabin service</h3>${seg('replan', sel.service, SERVICE.map(s => [s[1], `${s[0]}<small>$${s[2]} a seat</small>`, { service: s[1] }]))}<p>${sv[3]}</p>`))
      + box(`<div class="row"><b>~${people(k.pax + k.linked)} ${cargo ? 'tonnes' : 'passengers'} a day</b><b class="good">${Math.round(k.load * 100)}% full</b></div>${prog(k.load, '#1aa867')}${row('Profit a day', gain(k.profit))}${k.feeds > 1000 ? row('…of which on your other routes', gain(k.feeds)) : ''}${row('Head office, already taken off', `${usd(k.office)} a day`)}${k.linked > 1 ? row('Changing planes at your hub', people(k.linked)) : ''}${row('Flight time', `${k.hours.toFixed(1)} h`)}${row(esc(k.name), k.price ? usd(k.price) : 'already yours')}${row('Slot fees', q.fee ? usd(q.fee) : 'free')}`, k.profit > 0 ? 'mint' : 'rose')
      + (k.short ? note(k.loan === null ? `You’re ${usd(k.short)} short, and the bank won’t lend that much.` : `You’re ${usd(k.short)} short. The bank will lend you ${usd(k.loan)}. ${loanTerms(k.loan)}`, 'bad', 'coin') : ''),
      foot: btn('step', 'Back', { step: 2 }) + btn('launch', `${icon('plane')} ${k.short ? 'Borrow and launch' : 'Launch route'}<small>${total ? usd(total) : 'free'}</small>`, {}, 'green', k.loan === null) };
  },
  route() {
    const r = S.routes.find(q => q.id === sel.id); if (!r) return null;
    const own = r.airline === S.me, l = S.airlines[r.airline], [a, b] = own ? ends(r) : outward(r, l), foes = S.routes.filter(q => q.a === r.a && q.b === r.b && q.cargo === r.cargo && q.airline !== r.airline), h = own && health(r);
    const head = { icon: r.cargo ? 'box' : 'route', tint: 'teal', title: `${code(a)} → ${code(b)}`, sub: `${city(a)} to ${city(b)}` };
    const against = foes.map(q => li(logo(S.airlines[q.airline], 42), esc(S.airlines[q.airline].name), `${Math.round(q.load * 100)}% full, ${q.planes.length} plane${q.planes.length === 1 ? '' : 's'}`, `$${Math.round(q.price)}`, 'airline', { i: q.airline })).join('');
    if (!own) return { ...head, html: box(`<h3>${esc(l.name)}</h3>` + stats([['Load', Math.round(r.load * 100) + '%'], ['Fare', '$' + Math.round(r.price)], ['A day', units(r, r.pax + r.linked)]])) + label('Their planes') + list(r.planes.map(p => li(photo(p.kind, l.color, 92), esc(model(p.kind).name), p.ready_in ? `ready in ${p.ready_in} days` : 'flying')).join('')),
      foot: btn('airline', `Talk to ${esc(l.name)}`, { i: r.airline }) + btn('fly_here', mineRoutes().some(q => q.a === r.a && q.b === r.b && q.cargo === r.cargo) ? 'Go to your route' : 'Compete here', { a: r.a, b: r.b, cargo: r.cargo }, 'orange') };
    const next = WORLD.mastery[r.medal], before = r.medal ? WORLD.mastery[r.medal - 1].need : 0, base = r.price / r.fare, tier = TIERS.find(t => Math.abs(t[1] - r.set_fare) < 0.011), auto = S.growth.research[4].done, spare = S.fleet.filter(p => p.route !== r.id && (p.route === null) && p.range >= r.km && !!model(p.kind).cargo === r.cargo);
    return { ...head, html: box(`<div class="chips">${chip(h[0], h[1], h[2])}${chip(`${Math.round(r.km).toLocaleString('en')} km`)}${chip(`${r.planes.length} plane${r.planes.length === 1 ? '' : 's'}`, '', 'plane')}${r.medal ? chip(`${WORLD.mastery[r.medal - 1].name} mastery`, 'gold', 'star') : ''}${foes.map(q => chip(esc(S.airlines[q.airline].name), 'red', 'flame')).join('')}</div>`
        + stats([['Load', Math.round(r.load * 100) + '%'], ['Per flight', gain(each(r))], ['Per day', gain(r.profit)]]) + (r.why ? whyNote(r.why) : r.advice ? note(esc(r.advice), r.profit < 0 && r.opened + 3 < S.day ? 'bad' : '') : note(r.load > 0.85 ? 'Full and profitable. Leave it alone.' : 'Making money. Nothing needs fixing.', 'ok', 'star')) + (r.office ? row('Head office, already taken off', `${usd(r.office)} a day`) : ''))
      + (r.cargo ? '' : box(`<b>Connecting travellers</b><p>${r.linked > 1 ? `${people(r.linked)} people a day change planes at your hub to use this route.${r.feeds > 1000 ? ` They also pay ${usd(r.feeds)} a day on your other routes.` : ''}` : 'None. They need empty seats here and another route from the same hub, over 450 km apart.'}</p>`, 'mint'))
      + box(`<h3>${r.cargo ? 'Freight rate' : 'Ticket price'}${r.fare < r.set_fare ? ` <span class="bad">$${Math.round(r.price)} in the fare war</span>` : ''}</h3>`
        + seg('set_fare', r.auto || r.matching ? null : tier?.[1], TIERS.map(t => [t[1], `${t[0]}<small>$${Math.round(base * t[1]).toLocaleString('en')}</small>`, { route: r.id, fare: t[1] }]))
        + `<div class="row"><span class="dim">Your own price<br><small>${fareSpan(base)}</small></span>${fareBox(`fare-${r.id}`, base, r.set_fare, r.id)}</div><input type="range" aria-label="Fare" id="fare" min="0.5" max="1.6" step="0.01" value="${r.set_fare}" data-base="${base}" data-route="${r.id}">`
        + `<div class="acts">${foes.length ? btn('set_match', r.matching ? '✓ Matching cheapest rival' : 'Match cheapest rival', { route: r.id, on: !r.matching }) : ''}${auto ? btn('set_auto', r.auto ? `✓ Setting its own ${r.cargo ? 'rate' : 'fare'}` : `Let it set its own ${r.cargo ? 'rate' : 'fare'}`, { route: r.id, on: !r.auto }) : ''}</div>`
        + (r.cargo ? '' : `<h3>Cabin service</h3>${seg('set_service', r.service, SERVICE.map(s => [s[1], `${s[0]}<small>$${s[2]} a seat</small>`, { route: r.id, service: s[1] }]))}<p>${SERVICE.find(s => s[1] === r.service)[3]}</p>`))
      + (foes.length ? label('Rivals on this route') + list(against) : '')
      + label('Planes on this route') + list(r.planes.map(p => { const f = S.fleet.find(q => q.id === p.id); return li(photo(p.kind, l.color, 92), f ? reg(f) : '', `${esc(model(p.kind).name)}<br>${p.ready_in ? `ready in ${p.ready_in} days` : p.cond < 45 ? '<span class="bad">worn out</span>' : 'flying'}`, '', 'plane', { id: p.id }); }).join('') || li(tint('alert', 'red'), 'No planes', 'This route isn’t flying'))
      + (spare.length ? label('Parked and able to help') + list(spare.slice(0, 4).map(p => li(photo(p.kind, l.color, 92), reg(p), esc(model(p.kind).name), 'Assign', 'assign', { plane: p.id, route: r.id })).join('')) : '')
      + label('Add another plane') + (quote ? choices(quote).filter(k => k.price && k.profit > 0).slice(0, 3).map(k => `<div class="pick">${photo(k.kind, l.color, 92)}<div><b>${esc(k.name)}</b><small>${k.seats} ${r.cargo ? 'tonnes' : 'seats'}</small><span>${gain(k.profit)} a day</span></div>${btn('add_plane', k.loan === null ? 'Too dear' : `${usd(k.price)}<small>${k.short ? 'with a loan' : ''}</small>`, { route: r.id, kind: k.kind, borrow: !!k.short }, 'green', k.loan === null)}</div>`).join('') || note('One more plane would lose money here. There isn’t enough demand.') : '<p class="dim">Running the numbers…</p>')
      + (r.cargo ? '' : box(`<h3>Mastery</h3>${next ? `<p>${people(r.carried)} of ${people(next.need)} passengers to ${next.name}. Each level adds 2% income.</p>${prog((r.carried - before) / (next.need - before))}` : '<p>Platinum. There’s nothing left to prove here.</p>'}`, 'sun'))
      + `<div class="acts">${btn('close_route', 'Close route', { route: r.id }, 'quiet')}</div>` };
  },
  fleet() {
    const cargo = !!sel.cargo, all = S.fleet.filter(p => !!model(p.kind).cargo === cargo), idle = S.fleet.filter(p => p.route === null).length, by = sel.by || 'all', me = S.airlines[S.me];
    const place = p => { const r = S.routes.find(r => r.id === p.route); return p.ready_in ? chip(`Ready in ${p.ready_in} days`, 'gold') : r ? chip(ends(r).map(code).join(' → '), 'blue', 'plane') : chip('Parked', 'red'); };
    const groups = WORLD.kinds.map(k => [k, all.filter(p => p.kind === k.kind)]).filter(g => g[1].length);
    return { icon: 'plane', tint: 'blue', title: 'Fleet', sub: `${S.fleet.length} aircraft, ${idle} parked`, html: (S.fleet.some(p => model(p.kind).cargo) ? seg('tweak', cargo, [[false, 'Passenger', { cargo: false }], [true, 'Freight', { cargo: true }]]) : '')
      + `<div class="acts">${btn('shop', `${icon('plus')} Buy aircraft`, {}, 'green')}</div>` + (idle ? note(`${idle} parked. Parked planes still cost money, so give them a route or sell them.`, '', 'alert') : '')
      + seg('tweak', by, [['all', 'Every plane', { by: 'all' }], ['type', 'By type', { by: 'type' }]])
      + (by === 'type' ? groups.map(([k, ps]) => `<button class="pick" ${data('model', { kind: k.kind })}>${photo(k.kind, me.color)}<div><b>${esc(k.name)}</b><small>${ps.length} in the fleet</small></div><div class="end">${gain(ps.reduce((n, p) => n + p.earned, 0))}<small>so far</small></div></button>`).join('')
        : [...all].sort((x, y) => (y.route === null) - (x.route === null) || x.no - y.no).map(p => `<button class="pick" ${data('plane', { id: p.id })}>${photo(p.kind, me.color)}<div><b>${esc(model(p.kind).name)}</b><small>${reg(p)}, ${people(p.flights)} flights</small>${place(p)}</div><div class="end">${gain(p.earned)}<small>so far</small></div></button>`).join('')) };
  },
  plane() {
    const p = S.fleet.find(q => q.id === sel.id); if (!p) return null;
    const k = model(p.kind), r = S.routes.find(q => q.id === p.route), me = S.airlines[S.me];
    return { icon: 'plane', tint: 'blue', title: k.name, sub: reg(p), html: box(photo(p.kind, me.color, 0, 'big') + `<div class="chips">${r ? chip(ends(r).map(code).join(' → '), 'blue', 'plane') : chip('Parked', 'red')}${p.cond < 45 ? chip('Worn out', 'red', 'alert') : ''}</div>` + stats([[k.cargo ? 'Tonnes' : 'Seats', p.seats], ['Range', `${Math.round(p.range).toLocaleString('en')} km`], ['Speed', `${k.speed} km/h`]]) + row('Condition', `${Math.round(p.cond)}%`) + bar(p.cond, p.cond < 45 ? '#c3203a' : '#1aa867') + row('Flights', people(p.flights)) + row('Lifetime profit', gain(p.earned)))
      + fitsHtml(p, r) + upgrades([p])
      + `<div class="acts">${r ? btn('assign', 'Park it', { plane: p.id, route: null }) + btn('route', 'View route', { id: r.id }) : btn('sell_plane', `Sell for ${usd(p.resale)}`, { kind: p.kind, plane: p.id }, 'quiet', !!p.ready_in)}</div>` };
  },
  model() {
    const ps = S.fleet.filter(p => p.kind === sel.kind); if (!ps.length) return null;
    const k = model(sel.kind);
    return { icon: 'plane', tint: 'blue', title: k.name, sub: `${ps.length} in the fleet`, html: box(photo(k.kind, S.airlines[S.me].color, 0, 'big') + `<p>${esc(k.best)}</p>` + stats([[k.cargo ? 'Tonnes' : 'Seats', k.seats], ['Range', `${k.range.toLocaleString('en')} km`], ['Price', usd(k.price)]])) + upgrades(ps) };
  },
  company() {
    const me = S.airlines[S.me], g = S.growth, s = S.self, tab = sel.tab || 'overview', cities = new Set(mineRoutes().flatMap(r => [r.a, r.b])).size;
    const top = { icon: 'trophy', tint: 'gold', title: 'Your airline', sub: '' }, tabs = seg('tweak', tab, [['overview', 'Overview', { tab: 'overview' }], ['hubs', 'Hubs', { tab: 'hubs' }], ['research', 'Research', { tab: 'research' }], ['money', 'Money', { tab: 'money' }]]);
    const done = g.goals.filter(q => q.have >= q.need).length;
    if (tab === 'hubs') return { ...top, html: tabs + hubsHtml() };
    if (tab === 'research') return { ...top, html: tabs + researchHtml() };
    if (tab === 'money') { const pay = Math.max(0, Math.min(s.cash, s.debt)), k = s.bank;
      return { ...top, html: tabs + (s.red_days ? note(`Bankrupt in ${30 - s.red_days} days unless you get back above zero.`, 'bad', 'alert') : '') + (k.called !== null ? note(`<b>The bank has called in your loans.</b> Repay ${usd(k.over)} within ${k.called} day${k.called === 1 ? '' : 's'}, or it takes planes and sells them cheap.`, 'bad', 'alert') : '') + (k.frozen ? note(`No new loans for ${k.frozen} days after your bankruptcy.`, 'bad', 'lock') : '') + box(`<h3>Bank</h3>${row('Cash', usd(s.cash))}${row('Debt', usd(s.debt))}${row('They’ll lend you', usd(s.credit))}${bar(100 * Math.min(1, s.debt / k.limit), s.debt > k.limit * 0.85 ? '#c3203a' : s.debt > k.limit * 0.5 ? '#e06a1f' : '#1aa867')}${s.debt >= 1 ? row('Interest', `${percent(k.rate)} a year, ${usd(interest(s.debt))} a day`) + row(`Due in ${k.due_in} day${k.due_in === 1 ? '' : 's'}`, usd(k.due)) : ''}<p>The more of your limit you use, the dearer all your debt gets, from ${percent(k.low)} up to ${percent(k.low + k.climb)} a year. Each month, 2% of it falls due.</p><div class="row"><span class="dim">Amount, in millions<br><small>or type 500k, 1.2b</small></span><label class="money">$<input type="text" autocomplete="off" aria-label="Amount in millions" id="amount" value="10" data-keep="1"></label></div><div class="acts">${btn('borrow', 'Borrow', { typed: true }, '', s.credit < 1)}${btn('repay', 'Repay', { typed: true }, 'blue', pay < 1)}</div>${s.debt >= 1 ? btn('repay', `Repay all you can<small>${usd(pay)}</small>`, { all: true }, 'green full', pay < 1) : ''}`)
        + box(`<h3>Where it comes from</h3>${row('Passenger routes', gain(mineRoutes().filter(r => !r.cargo).reduce((n, r) => n + r.profit, 0)) + '/day')}${row('Freight routes', gain(mineRoutes().filter(r => r.cargo).reduce((n, r) => n + r.profit, 0)) + '/day')}${row('Interest', gain(-interest(s.debt)) + '/day')}`)
        + box(`<h3>Maintenance</h3>${seg('set_upkeep', s.upkeep, ['lean', 'standard', 'premium'].map(l => [l, l[0].toUpperCase() + l.slice(1), { level: l }]))}<p>${{ lean: 'Saves 30%. Then things start falling off.', standard: 'Planes stay in decent shape.', premium: 'Costs 25% more. Planes shine and passengers notice.' }[s.upkeep]}</p>`) }; }
    return { ...top, html: tabs + `<div class="hero" style="--c:${me.color}"><div>${logo(me, 84)}<div><h3>${esc(me.name)}</h3><p>${g.stage_name} airline</p><p>Based in ${city(me.home)}${g.hubs.length > 1 ? `, +${g.hubs.length - 1} hub${g.hubs.length > 2 ? 's' : ''}` : ''}</p><p>Worth ${usd(me.value)}${g.wings ? `, ${g.wings} Gold Wings` : ''}</p></div></div>${stats([['routes', me.routes], ['aircraft', me.planes], ['cities', cities], ['rating', stars(me.rep)]])}</div>`
      + list(li(tint('flag', 'orange'), g.goals.length ? `Career: ${done} of ${g.goals.length} goals` : 'Career complete', g.goals.length ? `Next stop: ${WORLD.stages[g.stage + 1]}` : 'World-Class', '', 'career') + li(tint('star', 'gold'), 'Aviation challenges', `${g.challenges.filter(c => c.done).length} of 3 done, ${g.month_left} days left`, '', 'challenges'))
      + box(`<h3>Your rating: ${stars(me.rep)}</h3><p>Better cabin service, well-kept planes and kept promises all raise it. A higher rating draws more passengers.</p>${bar(me.rep, '#fbb92c')}${row('Trust from other airlines', `${Math.round(me.trust)}%`)}${bar(me.trust, me.trust < 40 ? '#c3203a' : '#1aa867')}`) };
  },
  career() {
    const g = S.growth, news = WORLD.kinds.filter(k => k.stage === g.stage + 1);
    return { icon: 'flag', tint: 'orange', title: 'Career', html: box(`<div class="six">${WORLD.stages.map((s, i) => `<i class="${i < g.stage ? 'on' : i === g.stage ? 'now' : ''}"></i>`).join('')}</div><p>Stage ${g.stage + 1} of 6</p><h3 style="font-size:22px">${g.stage_name} airline</h3><p>${['Two turboprops and a dream.', 'Real jets. Real rivals.', 'You’re on other countries’ maps now.', 'Widebodies, freight and a second hub.', 'The sun doesn’t set on your network.', 'The airline every other airline studies.'][g.stage]}</p>`, 'navy')
      + (g.goals.length ? label(`To become ${WORLD.stages[g.stage + 1] === 'International' ? 'an' : 'a'} ${WORLD.stages[g.stage + 1]} airline`) + g.goals.map(q => box(`<div class="row"><b>${esc(q.text)}</b>${q.have >= q.need ? chip('Done', 'green', 'check') : ''}</div>${prog(q.have / q.need)}<small class="dim">${q.need < 10 ? (Math.floor(q.have * 10) / 10) : q.text.startsWith('Earn') ? usd(q.have) : people(q.have)} of ${q.text.startsWith('Earn') ? usd(q.need) : people(q.need)}</small>`)).join('')
        + label('What it unlocks') + (WORLD.stage_hubs[g.stage + 1] > g.hub_limit ? list(li(tint('hub', 'green'), `Up to ${WORLD.stage_hubs[g.stage + 1]} hubs`, 'More places to start routes from')) : '') + list(news.map(k => li(photo(k.kind, S.airlines[S.me].color, 92), esc(k.name), esc(k.best))).join('')) : note('You’ve reached the top. Now stay there until year three is out.', 'ok', 'trophy')) };
  },
  challenges() {
    const g = S.growth;
    return { icon: 'star', tint: 'gold', title: 'Aviation challenges', sub: 'Three a month, the same for every airline', html: box(`<h3>${g.challenges.filter(c => c.done).length} of 3 complete</h3>${prog(g.challenges.filter(c => c.done).length / 3)}<p>Each pays ${usd(g.prize)}. Finish all three for Gold Wings and a better rating.<br>New ones in ${g.month_left} days. You have ${g.wings} Gold Wings.</p>`)
      + g.challenges.map(c => box(`<div class="row"><h3>${esc(c.title)}</h3>${c.done ? chip('Complete', 'gold', 'check') : ''}</div><p>${esc(c.text)}</p>${prog(c.done ? 1 : c.have / c.need)}${c.done ? '' : `<small class="dim">${people(c.have)} of ${people(c.need)}</small>`}`, c.done ? 'sun' : '')).join('') };
  },
  contracts() {
    const g = S.growth, on = g.contracts.filter(c => c.active), open = g.contracts.filter(c => !c.active), job = c => `<div class="row"><b>${esc(c.goods)}, ${code(c.a)} ⇄ ${code(c.b)}</b><span class="good">+${usd(c.reward)}</span></div>`;
    return { icon: 'box', tint: 'teal', title: 'Cargo contracts', sub: 'Bonuses for freight you fly anyway', html: g.stage < 3 && !g.contracts.length ? note('Freight opens at the Major stage.', '', 'lock') : label(`Under way, ${on.length} of ${g.contract_limit}`) + (on.map(c => box(`${job(c)}${prog(c.done / c.tonnes, '#1aa867')}<p>${people(c.done)} of ${people(c.tonnes)} tonnes, ${c.left} days left</p>`)).join('') || '<p class="dim">Nothing under way.</p>')
      + label('Offers') + (open.map(c => box(`${job(c)}<p>Deliver ${people(c.tonnes)} tonnes within ${c.days} days. Missing it costs nothing.<br>Offer ends in ${c.left} days.</p><div class="acts">${btn('contract', `${icon('check')} Accept`, { id: c.id, accept: true }, 'green', on.length >= g.contract_limit)}${btn('contract', 'Decline', { id: c.id, accept: false })}</div>`)).join('') || '<p class="dim">No offers right now. They come to airlines with working freight routes.</p>') };
  },
  rivals() {
    const order = ranked(S.airlines.map(a => a.value)), days = Math.min(30, S.airlines[0].trend.length - 1), race = !!sel.race;
    const standing = i => { const a = S.airlines[i], who = S.players[i], out = i === S.me ? ['You'] : who ? [who === 'human' ? 'Player' : 'AI agent'] : [];
      if (a.war) out.push('<span class="bad">Fare war</span>'); if (a.codeshare) out.push('Codeshare'); if (a.non_compete) out.push('Non-compete');
      if (!out.length) out.push(mood(a.relation).replace(/^./, c => c.toUpperCase())); return [`${a.routes} route${a.routes === 1 ? '' : 's'}`, ...out].join(' · '); };
    const line = (i, before, now, mid) => { const a = S.airlines[i], up = before ? ranked(before).indexOf(i) - order.indexOf(i) : 0;
      return `<button class="rv ${race ? 'slim' : ''} ${i === S.me ? 'me' : ''}" ${data(i === S.me ? 'company' : 'airline', { i })}><span class="rk">${order.indexOf(i) + 1}${up ? `<small class="${up < 0 ? 'bad' : 'good'}">${up < 0 ? '▼' : '▲'}${Math.abs(up)}</small>` : ''}</span>${mid[0]}<span><b>${esc(a.name)}</b><small>${standing(i)}</small></span>${mid[1]}<span class="v">${usd(a.value)}${before ? change(a.value - before[i]) : ''}</span></button>`; };
    const view = seg('tweak', race, [[false, 'List', { race: false }], [true, 'Race chart', { race: true }]]);
    const head = { icon: 'trophy', tint: 'gold', title: 'Rivals' };
    if (!race) {
      const before = days > 0 ? S.airlines.map(a => a.trend[a.trend.length - 1 - days] * 1e5) : null;
      return { ...head, sub: before ? `Company value, and change over ${days} day${days === 1 ? '' : 's'}` : 'Ranked by company value. Trends start tomorrow', html: view + order.map(i => line(i, before, 0, [logo(S.airlines[i]), before ? spark(S.airlines[i]) : '<i></i>'])).join('') };
    }
    const have = past ? past.worth[0].length - 1 : 0, span = sel.span || 30, n = Math.min(have, span);
    const before = n > 0 ? past.worth.map(w => w[w.length - 1 - n] * 1e5) : null;
    return { ...head, sub: before ? `Company value over ${n} day${n === 1 ? '' : 's'}` : 'Who’s pulling ahead', html: view + seg('tweak', span, [[30, '30 days', { span: 30 }], [90, '90 days', { span: 90 }], [9999, 'Whole game', { span: 9999 }]])
      + (before ? box(raceChart(past, n, order)) : note(past ? 'The game has only just started keeping score. Come back in a day or two.' : 'Adding up the numbers…'))
      + (have > 0 && have < Math.min(span, S.day) ? `<p class="dim">Records start on day ${past.day - have}.</p>` : '')
      + list(order.map(i => line(i, before, 0, [`<i class="dot" style="background:${S.airlines[i].color}"></i>`, ''])).join('')) };
  },
  airline() {
    const l = S.airlines[sel.i], to = sel.i, who = S.players[to], deal = (d, name, text) => { const p = l.deals.find(p => p.deal === d), stay = s => [...s.routes.map(([a, b]) => `${code(a)}–${code(b)}`), ...(s.hub !== null ? [`a hub in ${city(s.hub)}`] : [])].join(', ') || 'nothing';
      const say = p ? [`${p.ends_in} days left`, p.pay > 0 && `they pay you ${usd(p.pay)} a day`, p.pay < 0 && `you pay ${usd(-p.pay)} a day`, d === 'non_compete' && `they leave ${stay(p.they_stay)}; you leave ${stay(p.you_stay)}`].filter(Boolean).join(' · ') : text, sent = l.pending.includes(d);
      return li(tint('link', p ? 'green' : 'blue'), name, say, '') + `<div class="li">${p && !p.renew ? btn('break_deal', 'Tear it up', { with: to, deal: d }, 'quiet full') : btn('draft', sent ? 'Offer sent…' : p ? 'Renew it' : 'See what it’s worth', { with: to, deal: d }, 'blue full', l.war || sent)}</div>`; };
    const tabs = seg('tweak', !!sel.routes, [[false, 'Overview', { routes: false }], [true, `Routes, ${l.routes}`, { routes: true }]]), month = l.value - l.trend[0] * 1e5;
    if (sel.routes) return { icon: 'person', tint: 'gold', title: l.name, sub: `${WORLD.stages[l.stage]} airline, worth ${usd(l.value)}`, html: tabs + rivalRoutes(to) };
    return { icon: 'person', tint: 'gold', title: l.name, sub: `${who === 'human' ? 'A player. ' : who === 'agent' ? 'An AI agent. ' : ''}${WORLD.stages[l.stage]} airline, worth ${usd(l.value)}`, html: tabs + `<div class="hero" style="--c:${l.color}"><div>${logo(l, 84)}<div><h3>${esc(l.name)}</h3><p>Hubs: ${l.hubs.map(code).join(', ')}</p><p>Worth ${usd(l.value)}${l.trend.length > 1 ? `, ${month < 0 ? 'down' : 'up'} ${usd(Math.abs(month))} in ${l.trend.length - 1} day${l.trend.length === 2 ? '' : 's'}` : ''}</p></div></div>${stats([['routes', l.routes], ['aircraft', l.planes], ['rating', stars(l.rep)]])}</div>`
      + warHtml(to)
      + box(row('How they feel about you', who ? 'ask them' : mood(l.relation)) + bar((l.relation + 100) / 2, l.relation < 0 ? '#c3203a' : '#1aa867', true) + row('Keeps their word', `${Math.round(l.trust)}%`) + bar(l.trust, l.trust < 40 ? '#c3203a' : '#1aa867'))
      + label('Deals') + list(deal('codeshare', 'Codeshare', 'Where your routes meet, you fill each other’s planes') + deal('non_compete', 'Non-compete', 'You each promise to leave certain routes or hubs alone'))
      + (l.codeshare || l.non_compete ? '<p class="dim">Breaking a deal early costs you 25 trust with everyone. Letting it run out is free.</p>' : '')
      + (l.war ? '' : label('Hostilities') + box(`<p>${l.truce ? 'A truce is in force.' : l.shared ? `You overlap on ${l.shared} route${l.shared > 1 ? 's' : ''}.` : 'You need a shared route to start a fare war.'}</p>${btn('declare_war', `${icon('flame')} Start a fare war`, { on: to }, 'red', l.truce || !l.shared)}`))
      + (S.host && who ? btn('release', 'Hand this airline to the computer', { airline: to }, 'quiet') : '') };
  },
  airport() {
    const a = S.airports[sel.i], c = S.countries[a.country], here = S.routes.filter(r => r.a === sel.i || r.b === sel.i), g = S.growth, hub = g.hubs.find(h => h.airport === sel.i);
    const count = S.airlines.map((l, i) => [l, here.filter(r => r.airline === i).length, i]).filter(x => x[1]).sort((x, y) => y[1] - x[1]), q = S.auctions.find(q => q.airport === sel.i), min = q && q.bid * (q.leader === null ? 1 : 1.1);
    const serve = here.some(r => r.airline === S.me);
    return { icon: 'hub', tint: hub ? 'green' : 'blue', title: `${a.code}, ${a.city}`, sub: c.name, html: (a.closed ? note(`Closed by storms for ${a.closed} more days`, 'bad', 'alert') : '') + (a.festive ? note(`Festival crowds for ${a.festive} more days`, 'ok', 'star') : '')
      + (hub ? note(`Your ${WORLD.hub_levels[hub.level].name.toLowerCase()}. You own the terminal, so you need no slots here.`, 'ok', 'hub') : box(`<h3>Slots</h3>${row('In use', `${a.used} of ${a.slots}${a.used >= a.slots ? ' <span class="bad">full</span>' : ''}`)}<div class="pips">${Array.from({ length: Math.max(a.slots, a.used) }, (_, i) => `<i style="${i < a.used ? 'background:#7f93ae' : ''}"></i>`).join('')}</div>${a.held ? row('A slot costs you', 'nothing, you hold one') : a.used < a.slots ? row('A slot costs you', usd(a.fee)) : ''}`))
      + (q ? box(`<h3>Slot auction</h3>${row(q.leader === null ? 'Opening bid' : `${esc(S.airlines[q.leader].name)} leads`, usd(q.bid))}${row('Closes in', `${q.ends_in} days`)}${btn('bid', q.leader === S.me ? 'You’re winning' : `Bid ${usd(min)}`, { airport: a.code, amount: min }, 'green', !!hub || q.leader === S.me || min > S.self.cash)}`, 'sun') : '')
      + slotsHtml(sel.i, hub)
      + (!hub && serve && g.hub_cost !== null ? (g.hubs.length < g.hub_limit ? barredHub(sel.i) >= 0 ? breakPact(barredHub(sel.i), 'a hub here') : btn('open_hub', `${icon('hub')} Open a hub here<small>${usd(g.hub_cost)}</small>`, { airport: a.code }, 'green', S.self.cash < g.hub_cost || c.opinion < 0) : '') : '')
      + label('Who flies here') + (count.length ? list(count.map(([l, n, i]) => li(logo(l, 42), esc(l.name), l.hubs.includes(sel.i) ? 'Their hub' : '', `${n} route${n > 1 ? 's' : ''}`, i === S.me ? 'routes' : 'airline', { i })).join('')) : '<p class="dim">Nobody. Yet.</p>')
      + box(`<h3>${esc(c.name)}: ${mood(c.opinion)}</h3>${bar((c.opinion + 100) / 2, c.opinion < 0 ? '#c3203a' : '#1aa867', true)}${row('Monopoly heat', `${Math.round(c.heat)}%`)}${bar(c.heat, '#e06a1f')}${c.heat > 50 ? note('Regulators are building a case against you.', 'bad', 'capitol') : ''}${btn('lobby', c.lobby_in ? `Lobbied. Wait ${c.lobby_in} days` : `${icon('capitol')} Lobby them, $2.0M`, { country: a.country }, '', !!c.lobby_in || S.self.cash < 2e6)}`),
      foot: hub ? btn('pickroute', `${icon('plus')} New route from here`, { from: sel.i }, 'orange') : btn('fly_here', `${icon('route')} ${serve ? 'Your route here' : 'Fly here'}`, { b: sel.i }, 'orange') };
  },
  news() {
    return { icon: 'chat', tint: 'blue', title: 'Airline news', html: S.auctions.length ? label('Open now') + list(S.auctions.slice(0, 5).map(q => li(tint('gavel', 'gold'), `Slot auction at ${code(q.airport)}`, `${q.leader === null ? 'No bids yet' : `${esc(S.airlines[q.leader].name)} leads`}, ${q.ends_in} days left`, usd(q.bid), 'airport', { i: q.airport })).join('')) + newsHtml() : newsHtml() };
  },
  more() {
    const g = S.growth;
    return { icon: 'dots', tint: 'blue', title: 'More', html: label('Your network') + list(li(tint('bulb', 'gold'), 'Do this next', 'Where one more plane or route earns most', '', 'ideas') + li(tint('hub', 'green'), 'Your hubs', `${g.hubs.length} of ${g.hub_limit} open`, '', 'hubs') + li(tint('box', 'teal'), 'Cargo contracts', g.stage < 3 ? 'Opens at the Major stage' : `${g.contracts.filter(c => !c.active).length} on offer`, '', 'contracts'))
      + label('Progress') + list(li(tint('flag', 'orange'), 'Career', `${g.stage_name} airline`, '', 'career') + li(tint('flask', 'orange'), 'Research centre', `${g.research.filter(r => r.done).length} of 12 researched`, g.lab ? `${g.lab.left} days` : '', 'research_page') + li(tint('star', 'gold'), 'Aviation challenges', 'Three new ones every month', '', 'challenges') + li(tint('trophy', 'gold'), 'Rivals and deals', 'Rankings, codeshares, fare wars', '', 'rivals') + li(tint('chat', 'blue'), 'Airline news', 'What everyone’s up to', '', 'news'))
      + label('Game') + list(li(tint('bulb', 'gold'), 'Wiki', 'How everything works, with a route calculator', '', 'wiki') + li(tint('gear', 'blue'), 'Settings', 'Map, other devices, new game', '', 'settings')) };
  },
  settings() {
    const my = S.airlines[S.me];
    return { icon: 'gear', tint: 'blue', title: 'Settings', html: box(`<h3>Map colours</h3>${seg('setmode', mode, Object.entries(MODES).map(([k, v]) => [k, v]))}`)
      + box(`<h3>Play together</h3>${S.lan ? `<p>Friends on your Wi-Fi can pick their own airline at <b>${esc(S.lan)}</b></p>` : '<p>Start the game with --lan to let other devices join.</p>'}${pairCode ? `<p>To fly ${esc(my.name)} from another device, enter this code there within 5 minutes:</p><div class="bigcode">${pairCode}</div>` : btn('pair', 'Move to another device')}`)
      + `<div class="acts">${btn('leave', 'Leave this airline', {}, 'quiet')}${S.host ? btn('restart', 'New game…', {}, 'quiet') : ''}</div>` };
  },
};
PAGES.hubs = () => ({ icon: 'hub', tint: 'green', title: 'Your hubs', sub: `${S.growth.hubs.length} of ${S.growth.hub_limit} open`, html: hubsHtml() });
PAGES.research_page = () => ({ icon: 'flask', tint: 'orange', title: 'Research centre', sub: 'Twelve upgrades, one at a time', html: researchHtml() });

function newsHtml() {
  const color = { slot: 'gold', war: 'red', betrayal: 'red', incident: 'red', deal: 'green', hub: 'green', route: 'teal', star: 'gold', trophy: 'gold', career: 'orange', bank: 'red', auction: 'gold', world: 'gold' }, ago = d => d === 0 ? 'today' : d === 1 ? 'yesterday' : `${d} days ago`;
  return (S.paper ? label('The Contrail') + list(li(tint('mail', 'gold'), esc(S.paper.head || 'Latest issue'), `Issue ${S.paper.no}, ${ago(S.day - S.paper.day)}`, '', 'read_paper')) : '') + label('Latest') + list(S.news.map(n => li(tint(NEWS_ICON[n.kind] || 'star', color[n.kind] || 'blue'), esc(n.text), ago(S.day - n.day))).join(''));
}
function upgrades(ps) {
  const cost = what => ps.reduce((n, p) => n + (p.costs[what] || 0), 0), left = what => ps.filter(p => p.costs[what] !== null).length, many = ps.length > 1, ids = ps.map(p => p.id), p = ps[0];
  const row1 = (what, name, text, level) => `<div class="li"><div><b>${name}</b><small>${text}${many ? '' : level}</small></div>${left(what) ? btn('upgrade', `${usd(cost(what))}<small>${many ? `${left(what)} planes` : ''}</small>`, { planes: ids, what }, 'blue', S.self.cash < cost(what)) : chip(many || ['fuel', 'range'].includes(what) ? 'Maxed' : 'Fitted', 'green', 'check')}</div>`;
  return label(many ? `Upgrades for all ${ps.length}` : 'Upgrades') + list(row1('fuel', 'Fuel efficiency', 'Burns 6% less', `. Level ${p.fuel} of 3`) + row1('range', 'Extra tanks', '8% more range, 2% more fuel', `. Level ${p.tanks} of 2`)
    + (model(p.kind).cargo ? '' : row1('balanced', 'Balanced cabin', 'The standard layout', '') + row1('dense', 'Packed cabin', '15% more seats, cheaper tickets, lower rating', '') + row1('premium', 'Premium cabin', '18% fewer seats, dearer tickets, better rating', '')));
}
function hubsHtml() {
  const g = S.growth, me = S.airlines[S.me], places = [...new Set(mineRoutes().flatMap(r => [r.a, r.b]))].filter(i => !g.hubs.some(h => h.airport === i)).sort((x, y) => WORLD.airports[y].size - WORLD.airports[x].size).slice(0, 5);
  return g.hubs.map(h => { const n = mineRoutes().filter(r => r.a === h.airport || r.b === h.airport), next = WORLD.hub_levels[h.level + 1], now = WORLD.hub_levels[h.level];
    return box(`<div class="photo big" style="height:120px"><svg width="100%" height="120" viewBox="0 0 440 120" preserveAspectRatio="xMidYMax slice" aria-hidden="true"><g fill="#fff" opacity=".8"><ellipse cx="80" cy="24" rx="26" ry="8"/><ellipse cx="300" cy="16" rx="22" ry="6"/></g><path d="M112 84V50h14v34z" fill="#eef3f8"/><path d="M104 36h30l-4 15h-22z" fill="#33475f"/><rect x="150" y="54" width="${150 + h.level * 50}" height="32" fill="#7db4e2"/><rect x="142" y="48" width="${166 + h.level * 50}" height="7" fill="#f3f7fb"/><path d="M0 86h440v34H0z" fill="#8fa3b8"/><path d="M0 104h440" stroke="#fff" stroke-width="3" stroke-dasharray="20 14"/></svg></div><h3>${city(h.airport)}, ${code(h.airport)}</h3><p>${now.name}, ${n.length} route${n.length === 1 ? '' : 's'}${now.bonus ? `, +${Math.round(now.bonus * 100)}% income` : ''}</p>`
      + (next ? `<p>${next.name}: +${Math.round(next.bonus * 100)}% income on every route here, about <b class="good">+${usd(n.reduce((t, r) => t + r.pax * r.price, 0) * (next.bonus - now.bonus))}</b> a day right now.</p>${btn('upgrade_hub', `Upgrade<small>${usd(next.cost)}</small>`, { airport: code(h.airport) }, 'green', S.self.cash < next.cost)}` : chip('As good as it gets', 'gold', 'star')) + btn('pickroute', `${icon('plus')} New route from ${code(h.airport)}`, { from: h.airport })); }).join('')
    + label('Next hub') + (g.hub_cost === null ? note('You have every hub there is.', 'ok', 'star') : g.hubs.length >= g.hub_limit ? note(`Your next hub costs ${usd(g.hub_cost)} and opens at the ${WORLD.stages[WORLD.stage_hubs.findIndex(n => n > g.hubs.length)]} stage.`, '', 'lock')
      : `<p class="dim">Costs ${usd(g.hub_cost)}. Pick a city you already serve, in a country that likes you.</p>` + list(places.map(i => { const c = S.countries[WORLD.airports[i].country]; return `<div class="li">${tint('hub', 'green')}<div><b>${city(i)}, ${code(i)}</b><small>${barredHub(i) >= 0 ? `Ruled out by your non-compete with ${esc(S.airlines[barredHub(i)].name)}` : `${esc(c.name)}, ${mood(c.opinion)}`}</small></div>${barredHub(i) >= 0 ? btn('break_deal', 'Break it', { with: barredHub(i), deal: 'non_compete' }, 'red') : btn('open_hub', 'Open hub', { airport: code(i) }, 'green', S.self.cash < g.hub_cost || c.opinion < 0)}</div>`; }).join('')));
}
function researchHtml() {
  const g = S.growth, look = { 'Flight operations': ['plane', 'green'], 'Route intelligence': ['route', 'teal'], Cargo: ['box', 'gold'], 'Government affairs': ['capitol', 'blue'] };
  return (g.lab ? box(`<h3>${esc(WORLD.topics[g.lab.topic].name)}</h3><p>${esc(WORLD.topics[g.lab.topic].text)}. ${g.lab.left} days to go.</p>${prog(1 - g.lab.left / WORLD.topics[g.lab.topic].days, '#1f5fe0')}`, 'sky') : box('<h3>Nothing under way</h3><p>Pick an upgrade. One runs at a time.</p>'))
    + Object.keys(look).map(b => label(b) + list(WORLD.topics.map((t, i) => [t, i]).filter(([t]) => t.branch === b).map(([t, i]) => { const r = g.research[i], busy = g.lab?.topic === i, locked = !r.done && i % 3 && !g.research[i - 1].done;
      return `<div class="li ${locked ? 'off' : ''}">${tint(locked ? 'lock' : look[b][0], locked ? 'x' : look[b][1])}<div><b>${esc(t.name)}</b><small>${esc(t.text)}<br>${locked ? `Needs ${esc(WORLD.topics[i - 1].name)}` : `${t.days} days`}</small></div>${r.done ? chip('Done', 'green', 'check') : busy ? chip('Under way', 'blue') : btn('research', usd(t.cost), { topic: i }, 'blue', !!r.error || S.self.cash < t.cost)}</div>`; }).join(''))).join('');
}

let shop = null;
function shopHtml() {
  const classes = ['regional', 'narrowbody', 'widebody', 'flagship', 'freighter'], g = S.growth, me = S.airlines[S.me], rows = WORLD.kinds.filter(k => k.class === shop.cls), k = model(shop.kind), total = k.price * shop.n, short = total - S.self.cash, locked = k.stage > g.stage, own = kind => S.fleet.filter(p => p.kind === kind).length;
  return `<div class="shop" role="dialog" aria-modal="true" aria-label="Buy aircraft"><h1>Buy aircraft</h1><p>You have ${usd(S.self.cash)}. Bigger isn’t always better: match seats to demand.</p><button class="x" data-act="shut_shop" aria-label="Close">×</button>
    ${seg('stock', shop.cls, classes.map(c => [c, c[0].toUpperCase() + c.slice(1), { cls: c }]))}<div class="shelf"><div class="scroll" data-scroll="shelf">${rows.map(k => `<div class="pick ${k.kind === shop.kind ? 'on' : ''}"><button ${data('stock', { kind: k.kind })} aria-label="${esc(k.name)}">${photo(k.kind, me.color)}</button><div><b>${esc(k.name)}</b><small>${k.seats} ${k.cargo ? 'tonnes' : 'seats'}, ${k.range.toLocaleString('en')} km</small><small>${esc(k.best)}</small>${own(k.kind) ? chip(`You have ${own(k.kind)}`, 'green') : ''}</div>${k.stage > g.stage ? chip(WORLD.stages[k.stage], '', 'lock') : btn('buy_planes', `${usd(k.price)}<small>Buy</small>`, { kind: k.kind, count: 1 }, 'green', S.self.cash < k.price)}</div>`).join('')}</div>
    <div class="scroll" data-scroll="detail">${box(photo(k.kind, me.color, 0, 'big') + `<div class="row"><h3>${esc(k.name)}</h3><h3>${usd(k.price)}</h3></div>` + stats([[k.cargo ? 'Tonnes' : 'Seats', k.seats], ['Range', `${k.range.toLocaleString('en')} km`], ['Speed', `${k.speed} km/h`]]) + row('Fuel per 1,000 km', usd(k.burn * 1000)) + row('Crew and parts a day', usd(k.upkeep)) + `<p><b>Best for:</b> ${esc(k.best)}</p>`)}
      ${locked ? note(`Unlocks at the ${WORLD.stages[k.stage]} stage.`, '', 'lock') : `<div class="row"><div class="count">${btn('stock', '−', { n: Math.max(1, shop.n - 1) }, '', shop.n < 2)}<b>${shop.n}</b>${btn('stock', '+', { n: Math.min(20, shop.n + 1) })}</div>${btn('buy_planes', `${icon('plane')} Buy ${usd(total)}`, { kind: k.kind, count: shop.n }, 'green', short > 0)}</div><p class="dim">${short > 0 ? `You’re ${usd(short)} short.` : 'Delivered in 6 days. New planes wait in your fleet until you give them a route.'}</p>`}</div></div></div>`;
}

let rendered = 0;
/** `auto`: only the day changed. At top speed, open panels then catch up less often: nobody can read three pages a second. */
function render(auto) {
  if (!S) return;
  dirty = true;
  if (auto === true && S.speed === 3 && sel && performance.now() - rendered < 700) return;
  rendered = performance.now();
  const page = sel ? PAGES[sel.type]?.() : null;
  if (sel && !page) { sel = null; trail = []; }
  $('panel').hidden = !page; document.body.classList.toggle('open', !!page); document.body.classList.toggle('picking', !!picking);
  if (page) paint('panel', `<header>${trail.length ? `<button class="x" data-act="back" aria-label="Back">‹</button>` : tint(page.icon, page.tint)}<div><h2>${esc(page.title)}</h2>${page.sub ? `<p>${esc(page.sub)}</p>` : ''}</div><button class="x" data-act="shut" aria-label="Close">×</button></header><div class="scroll" data-scroll="page">${page.html}</div>${page.foot ? `<div class="foot">${page.foot}</div>` : ''}`);
  const r = peek && S.routes.find(q => q.id === peek); $('peek').hidden = !r;
  if (r) { const [a, b] = ends(r), h = health(r); paint('peek', `<button class="x" data-act="unpeek" aria-label="Close">×</button><div><h2>${code(a)} → ${code(b)}</h2><span class="dim">${city(a)} to ${city(b)}</span></div><div class="chips">${chip(h[0], h[1], h[2])}${chip(`${r.planes.length} plane${r.planes.length === 1 ? '' : 's'}`, '', 'plane')}${r.cargo ? chip('Freight', '', 'box') : ''}</div>${stats([['Load', Math.round(r.load * 100) + '%'], ['Per flight', gain(each(r))], ['Per day', gain(r.profit)]])}${btn('route', `${icon('route')} Manage route`, { id: r.id }, 'blue')}`); }
  dealCard();
  $('pickbar').hidden = !picking;
  if (picking) paint('pickbar', `<div><b>Pick a destination</b><small>Green rings are in range of ${city(picking.from)}</small></div>${S.growth.hubs.length > 1 ? seg('pickroute', picking.from, S.growth.hubs.map(h => [h.airport, code(h.airport), { from: h.airport, cargo: picking.cargo }])) : ''}${btn('unpick', 'Cancel')}`);
  if (shop) { $('modal').hidden = false; $('modal').className = ''; modalKey = 'shop'; paint('modal', shopHtml()); }
}

// ---- deals ------------------------------------------------------------------
// The open deal: an offer someone made you (`offer`), or one you're thinking of making (`draft`).
let dealing = null; const ignored = new Set();
const shownDeal = () => !dealing ? null : dealing.draft || S.offers.find(o => o.id === dealing.offer) || null;
/** Hubs the open deal rules out, and for whom. */
const offLimits = () => { const o = shownDeal(); return o ? [[o.they_stay.hub, o.with], [o.you_stay.hub, S.me]].filter(x => x[0] !== null) : []; };
const DEALS = { codeshare: 'codeshare', non_compete: 'non-compete' };
function openDeal(d) {
  const was = dealing?.was || { ...view }; select(null); picking = null; dealing = { ...d, was }; const o = shownDeal(); if (!o) { dealing = null; return; }
  const ids = [...o.mine, ...o.theirs], ends = S.routes.filter(r => ids.includes(r.id)).flatMap(r => [r.a, r.b]), hubs = [o.you_stay.hub, o.they_stay.hub].filter(h => h !== null);
  if (ends.length + hubs.length) fit([...ends, ...hubs]); render();
}
/** Close the card and put the map back where it was. */
function closeDeal() { if (dealing) view = dealing.was; dealing = null; }
function pitch(o) {
  if (o.deal === 'codeshare') return o.meet === null || o.from_to.includes(o.meet) ? '' : `You bring ${o.draft ? 'them' : 'us'} ${city(o.from_to[0])}. ${o.draft ? 'They' : 'We'}’ll take ${o.draft ? 'people' : 'them'} on to ${city(o.from_to[1])}.`;
  const none = s => !s.routes.length && s.hub === null;
  return none(o.they_stay) ? (o.draft ? 'They’d like you to stay away. You have nothing to fear from them.' : 'Stay off our patch and there’s something in it for you.') : none(o.you_stay) ? (o.draft ? 'You’d like them to stay away. They have nothing to fear from you.' : 'We could be flying your best routes by next month. Or not.') : (o.draft ? 'You each leave the other’s best business alone.' : 'You leave ours alone, we leave yours alone.');
}
function dealCard() {
  const o = shownDeal(); if (dealing && !o) dealing = null;
  $('deal').hidden = !o; document.body.classList.toggle('dealing', !!o); if (!o) return;
  const l = S.airlines[o.with], me = S.airlines[S.me], name = DEALS[o.deal], share = o.deal === 'codeshare', full = share && o.partners - (o.renew ? 1 : 0) >= o.limit;
  $('deal').style.setProperty('--c', l.color);
  const half = (a, title, text) => `<div class="half" style="--c:${a.color}"><small>${title}</small>${text}</div>`;
  const stays = s => `<ul>${s.routes.map(([a, b]) => `<li>${code(a)} – ${code(b)}</li>`).join('')}${s.hub !== null ? `<li>A hub in ${city(s.hub)}</li>` : ''}${s.routes.length || s.hub !== null ? '' : '<li class="dim">Nothing</li>'}</ul>`;
  const money = v => v < 500 ? '<b>Nothing</b> yet' : `<b>+${usd(v)}</b> a day`, left = o.draft ? '' : `${Math.max(0, o.expires - S.day)} days to answer`;
  const title = o.draft ? `${o.renew ? 'Renew' : 'Offer'} a ${name}${o.renew ? ' with' : ' to'} ${esc(l.name)}?` : o.counter ? `${esc(l.name)} name their price` : `${esc(l.name)} ${o.renew ? 'want to renew your' : share ? 'wants a' : 'offers a'} ${name}`;
  const pay = o.pay ? note(o.pay > 0 ? `They’d pay you <b>${usd(o.pay)} a day</b>.` : `You’d pay them <b>${usd(-o.pay)} a day</b>.`, o.pay > 0 ? 'ok' : '', 'coin') : '';
  const body = share ? `<div class="two">${half(me, 'You gain about', money(o.gain))}${half(l, 'They gain about', money(o.their_gain))}</div>`
      + (o.gain < 500 && o.their_gain >= 500 ? note(`You gain little ${o.partners > 1 ? 'because your other partners already cover the same airports' : 'because your planes there have no spare seats'}.${o.ask ? ' Ask to be paid for it.' : ''}`) : '')
      + `<div class="places">${Array.from({ length: Math.max(o.limit, o.partners) }, (_, i) => `<i class="${i < o.partners - (o.renew ? 1 : 0) ? 'used' : i === o.partners - (o.renew ? 1 : 0) ? 'new' : ''}"></i>`).slice(0, 8).join('')} ${full ? `You have ${o.partners}, the limit is ${o.limit}` : `Partner ${o.partners + (o.renew ? 0 : 1)} of ${o.limit}`}<span>${o.term} days</span></div>`
    : `<div class="two">${half(l, 'They won’t open', stays(o.they_stay))}${half(me, 'You won’t open', stays(o.you_stay))}</div>`
      + (o.gain >= 500 ? note(`Losing that business to them would cost you about ${usd(o.gain)} a day.`, 'ok') : o.their_gain >= 500 ? note(`It’s worth about ${usd(o.their_gain)} a day to them, and nothing to you.${o.ask || o.pay > 0 ? '' : ' Ask to be paid for it.'}`) : '')
      + `<div class="places"><b>${o.term} days</b><span>Breaking it early: −25 trust</span></div>`;
  const acts = o.draft ? (o.error ? note(esc(o.error), 'bad', 'alert') : btn('propose', 'Offer it', { to: o.with, deal: o.deal }, 'green') + (o.ask ? btn('propose', `Ask ${usd(o.ask)} a day`, { to: o.with, deal: o.deal, pay: -o.ask }, 'blue') : o.sweeten ? btn('propose', `Pay ${usd(o.sweeten)} a day too`, { to: o.with, deal: o.deal, pay: o.sweeten }, 'blue') : ''))
    : btn('respond', 'Accept', { offer: o.id, accept: true }, 'green', full) + (o.ask ? btn('counter', `Ask for ${usd(o.ask)} a day`, { offer: o.id, pay: o.ask }, 'blue') : o.buy ? btn('counter', `Pay ${usd(o.buy)} a day instead`, { offer: o.id, pay: -o.buy, free: true }, 'blue') : '') + btn('ignore', 'Ignore', { id: o.id }, 'full');
  paint('deal', `<button class="x" data-act="shut_deal" aria-label="Close">×</button><div class="top">${logo(l, 50)}<div><h2>${title}</h2><span class="dim">${left || 'They’ll answer within a week'}</span></div></div>${pitch(o) ? `<q>${pitch(o)}</q>` : ''}${body}${pay}<div class="acts">${acts}</div>`);
}

// ---- the paper ----------------------------------------------------------------
// A new issue lands with the offers. `paper` is the one being read, `readPaper` the last one opened or skipped.
let paper = null, readPaper = null;
async function openPaper(no) { const p = await get(`/api/paper${no ? `?no=${no}` : ''}`); if (!p || !S) return; paper = p; readPaper = Math.max(readPaper, p.no); painted.paper = null; update(); $('paper').querySelector('.sheet').scrollTop = 0; $('paper').focus({ preventScroll: true }); }
function closePaper() { paper = null; update(); }
function paperHtml(p) {
  const who = i => i === null ? null : S.airlines[i], [lead, ...rest] = p.stories;
  const picture = s => { const a = who(s.who); return a && s.kind ? `<div class="pic" style="--c:${a.color}">${sideview(s.kind, a.color, 330)}</div>` : `<div class="pic plain">${icon(s.icon)}</div>`; };
  const byline = s => who(s.who) ? `<button class="by" ${data('from_paper', { i: s.who })}>${tail(who(s.who), 20)}${esc(who(s.who).name)}</button>` : '';
  const move = t => t.was === t.rank ? '<i>–</i>' : t.was > t.rank ? `<i class="good">▲${t.was - t.rank}</i>` : `<i class="bad">▼${t.rank - t.was}</i>`;
  return `<div class="sheet" role="dialog" aria-modal="true" aria-label="The Contrail, issue ${p.no}"><button class="x" data-act="shut_paper" aria-label="Close">×</button>
    <div class="ears"><span>Issue ${p.no}</span><span>Printed monthly, thrown from a moving aircraft</span><span>Two bags of peanuts</span></div>
    <h1>The Contrail</h1>
    <div class="ears line"><span>Year ${Math.min(3, Math.floor((p.day - 1) / 365) + 1)}, day ${(p.day - 1) % 365 + 1}</span><span>${p.numbers[1][1].startsWith('-') ? 'Outlook: cheap fuel' : 'Outlook: dear fuel'}</span></div>
    ${lead ? `<article class="lead"><h2>${esc(lead.head)}</h2><div>${picture(lead)}<div><p>${esc(lead.text)}</p>${byline(lead)}</div></div></article>` : ''}
    <div class="cols">${rest.map(s => `<article><h3>${esc(s.head)}</h3><p>${esc(s.text)}</p>${byline(s)}</article>`).join('')}</div>
    <div class="cols low">
      <section><h4>The league</h4><table>${p.table.map(t => `<tr class="${t.who === S.me ? 'me' : ''}"><td>${t.rank}</td><td>${esc(who(t.who).name)}</td><td>${usd(t.value)}</td><td>${move(t)}</td></tr>`).join('')}</table></section>
      <section><h4>This month in numbers</h4><table>${p.numbers.map(([a, b]) => `<tr><td>${esc(a)}</td><td>${esc(b)}</td></tr>`).join('')}</table>${p.quote ? `<blockquote>“${esc(p.quote[1])}”<small>${esc(who(p.quote[0]).name)}</small></blockquote>` : ''}</section>
      <section><h4>Letters</h4><p class="letter">${esc(p.letters[S.me])}</p><small>A passenger, about ${esc(S.airlines[S.me].name)}</small><div class="ad">${esc(p.advert)}</div></section>
    </div>
    <div class="turn">${btn('read_paper', '‹ Older', { no: p.no - 1 }, '', p.no <= p.first)}${btn('read_paper', 'Newer ›', { no: p.no + 1 }, '', p.no >= p.last)}</div></div>`;
}

let peek = null, picking = null, readNews = null, dismissed = '', showRivals = true;
function card() {
  const me = S.airlines[S.me], s = S.self, g = S.growth, done = g.goals.length ? g.goals.reduce((n, q) => n + Math.min(1, q.have / q.need), 0) / g.goals.length : 1;
  paint('card', `${logo(me)}<h2>${esc(me.name)}</h2><small>${g.stage_name} airline</small><span class="cash ${s.cash < 0 ? 'bad' : ''}">${usd(s.cash)} <small style="display:inline">${gain(s.net)}/day</small></span><span class="stars">${stars(me.rep)}</span>${prog(done, 'var(--blue)')}`);
}
function update(auto) {
  if (!S) return;
  const me = S.airlines[S.me], s = S.self, g = S.growth;
  document.documentElement.style.setProperty('--me', me.color);
  card();
  const n = g.next, key = n.title;
  $('next').hidden = dismissed === key || !!picking;
  paint('next', `<div><small class="tag">Next move</small><b>${esc(n.title)}</b><small>${esc(n.sub)}</small></div>${btn(n.act, esc(n.label), n.args, 'orange')}<button class="x" data-act="dismiss" data-args="${esc(JSON.stringify({ key }))}" aria-label="Dismiss">×</button>`);
  $('date').textContent = `Year ${Math.min(3, Math.floor(S.day / 365) + 1)}, day ${S.finished ? 365 : S.day % 365 + 1}`;
  document.querySelectorAll('[data-speed]').forEach(b => b.classList.toggle('on', +b.dataset.speed === S.speed));
  readNews ??= S.news[0]?.id || 0;
  if (sel?.type === 'news') readNews = S.news[0]?.id || 0;
  const about = S.news.filter(x => x.id > readNews && (x.who === S.me || x.text.includes(me.name) || x.kind === 'world')).length;
  paint('bell', icon('bell') + (about ? `<span class="badge">${about}</span>` : '')); paint('gear', icon('gear')); paint('tohome', icon('target')); paint('toglobe', icon('globe'));
  paint('allroutes', `${icon('route')}${showRivals ? 'All routes' : 'Your routes'}`); paint('mode', `${icon('map')}${MODES[mode]}`);
  const parked = S.fleet.filter(p => p.route === null).length, root = sel && (ROOTS.includes(sel.type) ? sel.type : { route: 'routes', plan: 'routes', ideas: 'routes', plane: 'fleet', model: 'fleet', airline: 'rivals', career: 'company' }[(sel.type)]);
  paint('dock', [['routes', 'route', 'Routes'], ['fleet', 'plane', 'Fleet', parked], ['company', 'trophy', 'Airline'], ['rivals', 'person', 'Rivals', S.offers.filter(o => !ignored.has(o.id)).length + S.slot_asks.filter(a => a.yours).length], ['more', 'dots', 'More', g.contracts.filter(c => !c.active).length]].map(([t, i, name, b]) => `<button class="${root === t ? 'on' : ''}" ${data(t)}>${icon(i)}${name}${b ? `<span class="badge">${b}</span>` : ''}</button>`).join(''));
  readPaper ??= S.paper ? S.paper.no - 1 : 0;
  const fresh = S.paper && S.paper.no > readPaper && !paper;
  $('paper').hidden = !paper; if (paper) paint('paper', paperHtml(paper));
  paint('inbox', slotMail() + (fresh ? `<div class="mail press"><div class="roll">${icon('mail')}</div><p><b>The Contrail, issue ${S.paper.no}</b><br><span>${esc(S.paper.head || '')}</span></p><div class="acts">${btn('read_paper', 'Read it', { no: S.paper.no }, 'blue')}${btn('skip_paper', 'Skip')}</div></div>` : '') + S.offers.filter(o => !ignored.has(o.id)).map(o => { const f = S.airlines[o.with], v = o.gain + o.pay; return `<div class="mail">${logo(f)}<p><b>${esc(f.name)}</b> ${o.counter ? 'want money for' : o.renew ? 'want to renew' : 'offers'} a ${DEALS[o.deal]}.<br><span class="dim">${v >= 500 ? `Worth about ${usd(v)} a day to you` : `${o.expires - S.day} days to answer`}</span></p><div class="acts">${btn('see_deal', 'See the deal', { id: o.id }, 'blue')}${btn('ignore', 'Ignore', { id: o.id })}</div></div>`; }).join(''));
  const newest = S.news[0]?.id || 0;
  if (seenNews !== null) for (const n of S.news.filter(n => n.id > seenNews).reverse())
    if (n.kind === 'war' || n.kind === 'betrayal' ? n.text.includes(me.name) : ['bank', 'incident', 'politics', 'card', 'career', 'research', 'trophy', 'cargo', 'star', 'slot'].includes(n.kind) ? n.who === S.me : n.kind === 'world') toast(n.text);
  seenNews = newest;
  if (S.finished || s.card) { shop = null; if (s.card) paper = null; }
  modal(); render(auto); if (asking) confirmBox();
}

// ---- modals -----------------------------------------------------------------
const carrierPicker = () => `<label for="cr">Your airline</label><select id="cr">${WORLD.carriers.map(c => `<option value="${c.code}">${esc(c.name)}, ${esc(WORLD.airports.find(a => a.code === c.home).city)}</option>`).join('')}</select>`;
const fleetArt = () => `<div class="scene" style="background:linear-gradient(#5aaeea,#d9ecf8)"><svg viewBox="0 0 400 110" preserveAspectRatio="xMidYMid slice" aria-hidden="true"><g fill="#fff" opacity=".7"><ellipse cx="70" cy="88" rx="70" ry="18"/><ellipse cx="130" cy="98" rx="80" ry="20"/><ellipse cx="330" cy="30" rx="50" ry="10"/><ellipse cx="320" cy="96" rx="90" ry="20"/></g></svg><div style="position:relative">${sideview('b789', '#c8102e', 280)}</div></div>`;
let modalKey = '';
function modal() {
  if (shop && S) return;
  const c = S?.self.card, company = S && S.players.filter(p => p === 'human').length > 1;
  const key = L ? `lobby${L.fresh}${L.can_start}${L.finished}${L.airlines.map(a => a.name + a.player).join()}` : intro ? 'intro' : S.finished ? `end${S.host}` : c ? `card${c.id}-${c.expires}` : '';
  if (key === modalKey) return;
  modalKey = key; painted.modal = null; $('modal').hidden = !key;
  const soft = key.startsWith('card') && company;
  $('modal').className = soft ? 'soft' : '';
  let art = '', h = '';
  const seat = (a, sub, end) => `${logo(a, 42)}<div><b>${esc(a.name)}</b><small>${sub}</small></div>${end}`;
  if (L) {
    art = fleetArt();
    const pair = `<label for="code">Already playing on another device? Enter its code</label><div class="codebox"><input id="code" inputmode="numeric" maxlength="6" placeholder="6 digits">${btn('usecode', 'Connect')}</div>`;
    if (L.fresh) h = `<h1>Run an airline. Make enemies.</h1><ul><li>Open routes from your <b>hub</b>. Planes fly them on their own.</li><li>Tune fares and service, then grow from turboprops to an A380.</li><li>Sign deals with rivals, or start a fare war.</li></ul><p>Most valuable airline after three years wins. New here? <a href="/wiki#/start" target="airline-wiki">Read how to start</a>.</p>${carrierPicker()}${btn('begin', 'Take off', {}, 'green full')}`;
    else h = `<h1>Pick your airline</h1><p class="dim">The game is on day ${L.day} of ${L.days}. You take over the airline’s planes, debts and enemies.</p>`
      + L.airlines.map((a, i) => a.player ? `<div class="pick">${seat(a, a.player === 'agent' ? 'Flown by an AI agent' : 'Taken by a player', L.local ? btn('release', 'Free this seat', { airline: i }, 'quiet') : '')}</div>` : `<button class="pick" ${data('join', { airline: i })} ${L.finished ? 'disabled' : ''}>${seat(a, a.home, '<div class="end">Play</div>')}</button>`).join('')
      + pair + (L.can_start ? `<h1 style="font-size:20px;margin-top:14px">Or start a new game</h1><p class="dim">This ends the current one.</p>${carrierPicker()}${btn('begin', 'Start new game', {}, 'full')}` : '');
  } else if (key === 'intro') { art = fleetArt(); h = `<h1>Start a new game?</h1><p>This ends the current game for everyone. Other players will need to pick an airline again.</p>${carrierPicker()}${btn('begin', 'Start new game', {}, 'green full')}${btn('cancel', 'Keep playing', {}, 'full')}`; }
  else if (key.startsWith('end')) { const o = [...S.airlines].sort((a, b) => b.value - a.value); art = scene(7); h = `<h1>${o[0] === S.airlines[S.me] ? 'You rule the skies' : `${esc(o[0].name)} wins`}</h1>${list(o.map((a, i) => li(logo(a, 40), `${i + 1}. ${esc(a.name)}`, `${WORLD.stages[a.stage]} airline`, usd(a.value))).join(''))}${S.host ? btn('restart', 'Play again', {}, 'green full') : '<p class="dim">The host can start the next game.</p>'}`; }
  else if (key) { art = scene(c.id); h = `<h1>${esc(c.title)}</h1><p>${esc(c.text)}</p>` + [0, 1].map(i => `<button class="pick" ${data('choose', { option: i })}><div><b>${esc(c.options[i])}</b><small>${esc(c.hints[i])}</small></div></button>`).join('') + (soft ? '<p class="dim">Answer within 10 days, or your staff will take the second option.</p>' : ''); }
  $('modal').innerHTML = key ? `<div role="dialog" ${soft ? '' : 'aria-modal="true"'}>${art}<div class="in">${h}</div></div>` : '';
  if (!soft) $('modal').querySelector('button,select')?.focus({ preventScroll: true });
}

// ---- input ------------------------------------------------------------------
addEventListener('pointerdown', e => { pressing = e.target !== cv; }, true);
addEventListener('pointerup', () => setTimeout(released, 0), true);
addEventListener('pointercancel', released, true);
const typedFare = r => $(`fare-${r}`);
document.addEventListener('input', e => { if (e.target.id === 'fare') { const f = typedFare(e.target.dataset.route); f.value = f.defaultValue = Math.round(e.target.value * e.target.dataset.base); } });
document.addEventListener('change', e => { if (e.target.id === 'fare') { cmd('set_fare', { route: +e.target.dataset.route, fare: +e.target.value }); e.target.blur(); } });
/** Leaving a typed price sets it. */
document.addEventListener('focusout', e => {
  const t = e.target; if (repainting || !t.id?.startsWith('fare-') || t.value === t.defaultValue) return;
  const base = +t.dataset.base, v = parseFloat(t.value.replace(/[^\d.]/g, ''));
  if (!v) { t.value = t.defaultValue; return; }
  const fare = Math.max(0.5, Math.min(1.6, v / base));
  if (Math.abs(fare * base - v) >= 1) toast(`Prices here can be ${fareSpan(base)}`, true);
  t.value = t.defaultValue = Math.round(base * fare);
  if (t.dataset.route) cmd('set_fare', { route: +t.dataset.route, fare }); else ACTIONS.replan({ fare });
});
/** Dollars from what was typed: "25" means 25 million, "500k", "1.2b" and "250,000,000" mean what they say. */
function dollars(text) {
  const m = text.toLowerCase().replace(/[$,\s]/g, '').match(/^(\d+\.?\d*|\.\d+)([kmb]?)$/); if (!m) return 0;
  return +m[1] * ({ k: 1e3, m: 1e6, b: 1e9 }[m[2]] || (+m[1] >= 1e5 ? 1 : 1e6));
}

// ---- are you sure? -------------------------------------------------------------
// Everything that spends, sells or destroys asks first. Each entry says what is about to happen, from the
// state as it is now: the box keeps up while the game runs, and closes if the thing it asks about is gone.
//   cost / income: money out and in. credit: the bank may cover a shortfall. args: what to send instead.
const UPGRADES = { fuel: 'fuel efficiency', range: 'extra tanks', balanced: 'a balanced cabin', dense: 'a packed cabin', premium: 'a premium cabin' };
/** To the tenth of a million, so small sums show against a big balance. */
const exact = v => Math.abs(v) >= 1e8 && Math.abs(v) < 1e9 ? `${v < 0 ? '−' : ''}$${(Math.abs(v) / 1e6).toFixed(1)}M` : usd(v);
const CONFIRM = {
  launch: a => ({ title: `Open ${code(a.a)} → ${code(a.b)}?`, rows: [[esc(model(a.kind).name), a.price ? usd(a.price) : 'already yours'], ['Slot fees', a.fee ? usd(a.fee) : 'free'], [a.cargo ? 'Freight rate' : 'Ticket price', `$${Math.round(a.ticket)}`]], cost: a.price + a.fee, credit: true, go: 'Launch route', args: a }),
  add_plane: a => { const r = S.routes.find(r => r.id === a.route), k = model(a.kind); return r && { title: `Buy ${esc(k.name)} for ${ends(r).map(code).join(' → ')}?`, text: 'Delivered in 6 days, straight onto this route.', cost: k.price, credit: true, go: 'Buy it', args: a }; },
  buy_planes: a => { const k = model(a.kind); return { title: `Buy ${a.count > 1 ? `${a.count} × ` : ''}${esc(k.name)}?`, text: `Delivered in 6 days. Parked until you give ${a.count > 1 ? 'them' : 'it'} a route.`, cost: k.price * a.count, go: 'Buy' }; },
  sell_plane: a => { const p = S.fleet.find(p => p.id === a.plane); return p && p.route === null && { title: `Sell ${reg(p)}?`, text: `Your ${esc(model(p.kind).name)} leaves the fleet for good. A new one costs ${usd(model(p.kind).price)}.`, income: p.resale, go: 'Sell it', red: true }; },
  upgrade: a => { const ps = S.fleet.filter(p => a.planes.includes(p.id) && p.costs[a.what] !== null); return ps.length && { title: `Fit ${UPGRADES[a.what]}${ps.length > 1 ? ` to ${ps.length} planes` : ''}?`, text: ps.length > 1 ? '' : `${reg(ps[0])}, ${esc(model(ps[0].kind).name)}`, cost: ps.reduce((n, p) => n + p.costs[a.what], 0), go: 'Fit it' }; },
  open_hub: a => ({ title: `Open a hub at ${esc(a.airport)}?`, text: 'You can start routes from here, and need no slots.', cost: S.growth.hub_cost, go: 'Open hub' }),
  upgrade_hub: a => { const h = S.growth.hubs.find(h => code(h.airport) === a.airport), next = h && WORLD.hub_levels[h.level + 1]; return next && { title: `Upgrade ${esc(a.airport)}?`, text: `${esc(next.name)}: +${Math.round(next.bonus * 100)}% income on every route here.`, cost: next.cost, go: 'Upgrade' }; },
  research: a => { const t = WORLD.topics[a.topic]; return !S.growth.research[a.topic].done && { title: `Research ${esc(t.name)}?`, text: `${esc(t.text)}. Takes ${t.days} days.`, cost: t.cost, go: 'Start' }; },
  lobby: a => ({ title: `Lobby ${esc(S.countries[a.country].name)}?`, text: 'They’ll like you more and worry less about monopolies.', cost: 2e6, go: 'Lobby them' }),
  bid: a => { const q = S.auctions.find(q => code(q.airport) === a.airport); if (!q || q.leader === S.me) return null; const min = q.bid * (q.leader === null ? 1 : 1.1); return { title: `Bid for a slot at ${esc(a.airport)}?`, text: 'You pay now, and get it all back if someone outbids you.', cost: min, go: 'Bid', args: { ...a, amount: min } }; },
  borrow: a => { const amount = Math.min(a.amount, S.self.credit); return { title: `Borrow ${exact(amount)}?`, text: a.amount > S.self.credit ? `You asked for ${usd(a.amount)}, but this is all they’ll lend you.` : '', loan: amount, go: 'Borrow', args: { amount } }; },
  repay: a => { const most = Math.max(0, Math.min(S.self.cash, S.self.debt)), amount = a.all ? most : Math.min(a.amount, most); return amount > 0 && { title: `Repay ${exact(amount)}?`, text: !a.all && a.amount > most ? `You asked for ${usd(a.amount)}, but that’s more than you ${S.self.debt <= S.self.cash ? 'owe' : 'have'}.` : '', cost: amount, rows: [['Debt after', exact(S.self.debt - amount)], ['Interest saved', `${usd(interest(S.self.debt) - interest(S.self.debt - amount))} a day`]], go: 'Repay', args: { amount } }; },
  close_route: a => { const r = S.routes.find(r => r.id === a.route); return r && { title: `Close ${ends(r).map(code).join(' → ')}?`, text: `${r.planes.length === 1 ? 'Its plane is' : `Its ${r.planes.length} planes are`} parked, still yours. ${r.cargo ? '' : 'Mastery starts again from zero if you come back. '}Opening it again may cost slot fees.`, rows: [['It makes', `${gain(r.profit)} a day`]], go: 'Close route', red: true }; },
  break_deal: a => { const l = S.airlines[a.with], p = l.deals.find(p => p.deal === a.deal), t = S.airlines[S.me].trust; return p && { title: `Break your ${DEALS[a.deal].replace('-', '\u2011')} with ${esc(l.name)}?`, text: `They’ll resent it, and every airline will trust you less.${p.deal === 'non_compete' ? ' They’re free of their side of it too.' : ''} It ends on its own in ${p.ends_in} days, at no cost.`, rows: [['Your trust', `${Math.round(t)}% → <b class="bad">${Math.round(Math.max(0, t - 25))}%</b>`], ...(p.pay ? [[p.pay > 0 ? 'You lose' : 'You save', `${usd(Math.abs(p.pay))} a day`]] : [])], go: 'Break it', red: true }; },
  declare_war: a => { const l = S.airlines[a.on]; return !l.war && { title: `Start a fare war with ${esc(l.name)}?`, text: `Fares on the ${l.shared} route${l.shared === 1 ? '' : 's'} you share drop to rock bottom, for both of you, for up to 90 days.${l.deals.length ? ' It also breaks your deals with them, so every airline trusts you 25 points less.' : ''}`, go: 'Start the war', red: true }; },
  squeeze: a => { const l = S.airlines[a.on], ids = a.routes.map(id => S.routes.find(r => r.id === id)).filter(Boolean); return !l.war && { title: `Squeeze ${esc(l.name)} for a slot at ${esc(a.demand)}?`, text: `You undercut them until they hand it over, sell it, or 90 days pass. They may well sit it out, and they’ll remember.${ids.length ? ` You hit ${ids.map(r => `${code(r.a)}–${code(r.b)}`).join(', ')}${l.shared ? ', and every route you share' : ''}.` : ''}${l.deals.length ? ' It also breaks your deals with them, so every airline trusts you 25 points less.' : ''}`, rows: [['Costs them about', `${usd(a.them)} a day`], ['Costs you about', `${usd(a.you)} a day`]], go: 'Squeeze them', red: true, args: { on: a.on, demand: a.demand } }; },
  ask_slot: a => ({ title: `Offer ${esc(S.airlines[a.from].name)} ${usd(a.pay)} for a slot at ${esc(a.airport)}?`, text: 'You pay only if they say yes. Then you have 60 days to open a route there.', rows: [['Your cash', exact(S.self.cash)]], go: 'Send offer', args: a }),
  sell_slot: a => ({ title: `Offer them your slot at ${esc(a.airport)} for ${usd(a.pay)}?`, text: 'If they pay, your least profitable route there closes, and the fare war ends.', go: 'Send offer', args: a }),
  price_slot: a => { const q = S.slot_asks.find(q => q.id === a.ask); return q && { title: `Ask for ${usd(a.pay)}?`, text: 'It’s your final price. They take it or leave it.', go: 'Send', args: a }; },
  answer_slot: a => { const q = S.slot_asks.find(q => q.id === a.ask); return q && (q.selling ? { title: `Sell your slot at ${code(q.airport)}?`, text: q.route ? `You close ${ends(q.route).map(code).join(' → ')}. Its planes are parked, still yours.` : 'You aren’t using it.', income: q.pay, go: 'Sell it', red: true } : { title: `Buy a slot at ${code(q.airport)}?`, text: 'You have 60 days to open a route there.', cost: q.pay, go: 'Buy it' }); },
  concede: a => { const l = S.airlines[a.to], w = S.wars.find(w => w[0] === a.to && w[1] === S.me && w[3] !== null), mine = S.wars.find(w => w[1] === a.to && w[0] === S.me && w[3] !== null); return l.war && w ? { title: `Hand over your slot at ${code(w[3])}?`, text: 'Your least profitable route there closes, and the war ends with a 90-day truce. You get nothing for it.', go: 'Hand it over', red: true } : l.war && mine && !l.shared ? { title: 'Call off the squeeze?', text: 'It ends with a 90-day truce. You lose nothing more.', go: 'Call it off' } : l.war && { title: `Surrender to ${esc(l.name)}?`, text: 'The war ends with a 90-day truce, and you close the busiest route you share with them.', go: 'Surrender', red: true }; },
  propose: a => ({ title: `Offer to pay ${usd(a.pay)} a day?`, text: `If ${esc(S.airlines[a.to].name)} say yes, you pay this every day until the deal ends.`, go: 'Send offer' }),
  counter: a => ({ title: `Offer to pay ${usd(-a.pay)} a day?`, text: 'If they say yes, you pay this every day until the deal ends.', go: 'Send offer' }),
  respond: a => { const o = S.offers.find(o => o.id === a.offer); return o && { title: `Pay ${esc(S.airlines[o.with].name)} ${usd(-o.pay)} a day?`, text: `For ${o.term} days, in return for this ${DEALS[o.deal]}.`, go: 'Accept' }; },
  leave: () => ({ title: 'Leave this airline?', text: 'The computer takes over. You can come back only if nobody picks it first.', go: 'Leave', red: true }),
  release: a => ({ title: `Take ${esc((S || L).airlines[a.airline].name)} from its player?`, text: 'The computer flies it until someone picks it again.', go: 'Take it', red: true }),
  begin: () => ({ title: 'End the current game?', text: 'Everyone’s progress in it is lost.', go: 'Start new game', red: true }),
};
/** Some actions only need asking about when they cost you something. */
const FREE = { answer_slot: a => !a.accept, propose: a => !(a.pay > 0), counter: a => !(a.pay < 0), respond: a => !a.accept || !(S.offers.find(o => o.id === a.offer)?.pay < 0), begin: () => !L || L.fresh };
let asking = null;
function ask(act, args) {
  if (act === 'launch') { const k = quote.kinds.find(k => k.kind === sel.kind); args = { a: sel.a, b: sel.b, cargo: sel.cargo, kind: sel.kind, fare: sel.fare, service: sel.service, price: k.price, fee: quote.fee || 0, ticket: quote.fare * sel.fare }; }
  if (args.box) { const pay = dollars($(args.box).value); if (!pay) { toast('Type a price, like 12 or 500k', true); return $(args.box).focus(); } const { box: _, ...rest } = args; args = { ...rest, pay }; }
  if (args.typed) { const amount = dollars($('amount').value); if (!amount) { toast('Type an amount, like 25 or 500k', true); return $('amount').focus(); } args = { amount }; }
  asking = { act, args, at: performance.now() }; pressing = false; painted.confirm = null; confirmBox();
  if (asking) (asking.now.red ? $('confirm').querySelector('button') : $('confirm')).focus({ preventScroll: true });
}
function confirmBox() {
  const c = asking && (S || L) && (S || ['begin', 'release'].includes(asking.act)) ? CONFIRM[asking.act](asking.args) : null;
  $('confirm').hidden = !c;
  if (!c) { asking = null; painted.confirm = null; $('confirm').innerHTML = ''; return; }
  asking.now = c;
  const cost = c.cost || 0, loan = c.loan ?? (c.credit ? loanFor(cost) : cost > S?.self.cash ? null : 0), money = c.cost !== undefined || c.income !== undefined || c.loan !== undefined;
  asking.borrow = loan > 0; asking.stuck = loan === null;
  paint('confirm', `<div role="alertdialog" aria-modal="true" aria-label="${c.title}"><h1>${c.title}</h1>${c.text ? `<p>${c.text}</p>` : ''}`
    + (c.rows || money ? box((c.rows || []).map(r => row(...r)).join('') + (c.cost !== undefined && asking.act !== 'repay' ? row('Total', `<b>${usd(cost)}</b>`) : '') + (c.income ? row('You get', `<b class="good">+${usd(c.income)}</b>`) : '') + (money && loan !== null ? row('Cash after', `${exact(S.self.cash)} → <b>${exact(S.self.cash + loan + (c.income || 0) - cost)}</b>`) : '')) : '')
    + (loan > 0 ? note(`<b>This takes out a ${usd(loan)} loan.</b> ${loanTerms(loan)} Your debt goes from ${exact(S.self.debt)} to ${exact(S.self.debt + loan)}.`, 'bad', 'alert') : '')
    + (loan === null ? note(`You’re ${usd(cost - S.self.cash)} short${c.credit ? ', and the bank won’t lend that much' : ''}.`, 'bad', 'coin') : '')
    + `<div class="acts">${btn('no', 'Cancel')}${btn('yes', loan > 0 && c.credit ? `Borrow and ${c.go[0].toLowerCase()}${c.go.slice(1)}` : c.go, {}, c.red || loan > 0 ? 'red' : 'green', loan === null)}</div></div>`);
}
function answer(yes) {
  if (!asking || (yes && (asking.stuck || performance.now() - asking.at < 300))) return; // the second half of a double click isn't an answer
  const { act, args, now, borrow } = asking; asking = null; confirmBox();
  if (yes) return run(act, now.credit ? { ...now.args, borrow } : now.args || args);
}

/** Go to your route on a pair, or plan one. */
function showRoute(a, b, cargo = false, kind = null) {
  const r = mineRoutes().find(q => q.a === Math.min(a, b) && q.b === Math.max(a, b) && q.cargo === cargo);
  if (r) return select({ type: 'route', id: r.id });
  const isHub = i => S.growth.hubs.some(h => h.airport === i);
  if (!isHub(a) && isHub(b)) [a, b] = [b, a];
  select({ type: 'plan', a, b, cargo, kind, step: 1, fare: 1, service: 'comfort' });
}
/** Where this plane would earn most, and a word on every hub that has nothing for it. */
function fitsHtml(p, r) {
  const f = fits?.plane === p.id ? fits : null, head = label(r ? 'Move it to' : 'Give it a route');
  if (!f) return head + '<p class="dim">Asking your planners…</p>';
  if (f.only) return head + note('It’s the only plane on its route. Close the route to use it somewhere else.');
  const dry = r ? [] : f.hubs.filter(h => !h.pays);
  return head + (f.routes.length ? list(f.routes.map(i => {
    const far = i.a === i.hub ? i.b : i.a, old = i.route !== null;
    return li(tint(i.cargo ? 'box' : old ? 'route' : 'plus', old ? 'teal' : 'green'), `${old ? r ? 'Move to' : 'Add to' : 'Open'} ${code(i.hub)} → ${code(far)}`, `${old ? `You fly this, ${Math.round(i.load * 100)}% full` : `New route, ${i.cost ? `${usd(i.cost)} in slot fees` : 'no slot fees'}`}${i.rivals ? `<br><span class="bad">${i.rivals} rival${i.rivals > 1 ? 's' : ''} there</span>` : ''}`, `${gain(i.profit)}<small>${r ? 'more a day' : 'a day'}</small>`, old ? 'assign' : 'idea', old ? { plane: p.id, route: i.route } : i);
  }).join('')) + `<p class="dim">Estimates of what this plane would add.${r ? ' Park it to see new routes too.' : ''}</p>` : r ? note('It earns most where it is. Park it to see new routes too.', 'ok') : '')
    + (dry.length ? note(dry.map(h => h.to === null ? `<b>${code(h.hub)}</b>: no route you can open is within its range.` : `<b>${code(h.hub)}</b>: nothing pays for this plane. Its best, ${code(h.to)}, would ${h.best < 0 ? `lose ${usd(-h.best)} a day` : 'barely break even'}.`).join('<br>'), 'info') : '');
}
/** A box to type a price in, with a button beside it. */
const priced = (id, act, text, args, value = '') => `<div class="money offer"><input type="text" id="${id}" data-keep="1" inputmode="decimal" aria-label="Your price" placeholder="like 12 or 500k" value="${value}">${btn(act, text, { ...args, box: id }, 'green')}</div>`;
const millions = v => `${+(v / 1e6).toFixed(1)}M`;
/** Who has a slot at a full airport, and the ways to get one. */
function slotsHtml(i, hub) {
  const a = S.airports[i]; if (hub || a.held || a.used < a.slots) return '';
  const h = holders?.airport === i ? holders : null, head = `<div class="row">${label('Get someone’s slot')}<a href="/wiki#/slots" target="airline-wiki">How it works</a></div>`; if (!h) return head + '<p class="dim">Asking around…</p>';
  if (!h.owners.length) return '';
  return head + (h.worth ? note(`A slot here is worth about <b>${usd(h.worth)}</b> to you, going by your best new route.`) : note('None of your hubs has a route here that would pay right now.', 'info'))
    + [...h.owners].sort((x, y) => (x.price ?? 0) - (y.price ?? 0)).map(o => { const l = S.airlines[o.airline], z = o.squeeze, hurt = z.them > 1e3, ap = code(i);
      const deal = o.talking ? '<p class="dim">You’re talking. Give them a few days.</p>' : o.sulking ? '<p class="dim">They said no. Ask again in a few weeks, or lean on them.</p>' : priced(`slot-${o.airline}`, 'ask_slot', 'Offer', { from: o.airline, airport: ap }, o.price ? millions(o.price) : '');
      const push = o.squeezed !== null ? `<p class="bad">You’ve squeezed them for ${o.squeezed} days.</p>` : o.war ? '<p class="dim">You’re already in a fare war.</p>' : o.truce ? '<p class="dim">A truce is in force, so you can’t squeeze them.</p>'
        : hurt ? btn('squeeze', `${icon('flame')} Squeeze them<small>costs them ${usd(z.them)} a day, you ${usd(z.you)}</small>`, { on: o.airline, demand: ap, them: z.them, you: z.you, routes: z.routes }, 'quiet full') : '<p class="dim">You can’t squeeze them yet. Fly to both ends of one of their routes first.</p>';
      return box(`<div class="holder">${logo(l, 42)}<div><b>${esc(l.name)}</b><span class="dim">${o.price === null ? 'A player. Make them an offer' : `Would sell for about <b>${usd(o.price)}</b>`}</span></div></div>${o.why.length ? `<p class="dim">${o.why.map(esc).join('. ')}.</p>` : ''}${deal}${push}`); }).join('');
}
/** What your fare war with someone is about, and the ways out. */
function warHtml(to) {
  const w = S.wars.find(w => (w[0] === to && w[1] === S.me) || (w[1] === to && w[0] === S.me)); if (!w) return '';
  const l = S.airlines[to], days = `${w[2]} day${w[2] === 1 ? '' : 's'}`;
  if (w[3] === null) return note(`<b>Fare war.</b> Shared routes are stuck at rock-bottom fares. Whoever gives in leaves their best one. It ends by itself in ${days}.`, 'bad', 'flame') + btn('concede', 'Surrender', { to }, 'quiet');
  const ap = code(w[3]);
  if (w[0] === S.me) return note(`<b>You’re squeezing them for a slot at ${ap}.</b> They can give in, sell, or sit it out for ${days}. Then it’s over and you get nothing.`, 'bad', 'flame') + btn('concede', 'Call it off', { to }, 'quiet');
  return note(`<b>They want your slot at ${ap}.</b> You don’t have to give it up. If you hold out for ${days}, they get nothing.`, 'bad', 'flame')
    + box(`<h3>Or sell it to them</h3><p>Name your price. If they pay, the fare war ends too.</p>${priced('sell-slot', 'sell_slot', 'Offer it', { to, airport: ap })}`) + btn('concede', `Hand over the slot at ${ap}`, { to }, 'quiet');
}
/** Letters about slots, waiting for your answer. */
const slotMail = () => S.slot_asks.filter(a => a.yours).map(a => { const l = S.airlines[a.with], ap = code(a.airport), r = a.route;
  const say = a.selling ? `offers <b>${usd(a.pay)}</b> for your slot at ${ap}.` : `will sell you a slot at ${ap} for <b>${usd(a.pay)}</b>${a.peace ? ', and peace' : ''}.`;
  const sub = a.selling ? r ? `You’d close ${ends(r).map(code).join(' → ')}, which makes ${gain(r.profit)} a day` : 'You aren’t using it' : 'You’d have 60 days to use it';
  return `<div class="mail">${logo(l)}<p><b>${esc(l.name)}</b> ${say}<br><span class="dim">${sub}. ${a.left} days to answer</span></p>${a.last ? '' : priced(`ask-${a.id}`, 'price_slot', 'Ask for', { ask: a.id })}<div class="acts">${btn('answer_slot', a.selling ? 'Sell it' : 'Buy it', { ask: a.id, accept: true }, 'blue')}${btn('answer_slot', 'No', { ask: a.id, accept: false })}</div></div>`; }).join('');
const page = type => a => select(sel?.type === type && ROOTS.includes(type) ? null : { type, ...a });
const ACTIONS = {
  shut: () => select(null), back: goBack,
  read_paper: a => openPaper(a.no), shut_paper: closePaper, skip_paper: () => { readPaper = S.paper.no; update(); }, from_paper: a => { closePaper(); if (a.i === S.me) page('company')({}); else select({ type: 'airline', i: a.i }); },
  routes: () => page('routes')({}), fleet: page('fleet'), company: a => a?.tab ? select({ type: 'company', tab: a.tab }) : page('company')({}), rivals: page('rivals'), more: page('more'),
  airline: a => select({ type: 'airline', i: a.i }), airport: a => select({ type: 'airport', i: a.i }), route: a => select({ type: 'route', id: a.id }), plane: a => select({ type: 'plane', id: a.id }), model: a => select({ type: 'model', kind: a.kind }),
  wiki: a => window.open(`/wiki${a?.to ? `#/${a.to}` : ''}`, 'airline-wiki'),
  ideas: page('ideas'), career: page('career'), challenges: page('challenges'), contracts: page('contracts'), hubs: page('hubs'), research_page: page('research_page'), news: page('news'), settings: page('settings'),
  squeeze: a => cmd('declare_war', a),
  see_deal: a => openDeal({ offer: a.id }), shut_deal: () => { closeDeal(); render(); }, ignore: a => { ignored.add(a.id); closeDeal(); update(); },
  draft: async a => { const d = await get(`/api/deal?with=${a.with}&deal=${a.deal}`); if (d && S) openDeal({ draft: { ...d, draft: true } }); },
  tweak: a => { Object.assign(sel, a); render(); if (a.race) refresh(); },
  replan: a => { Object.assign(sel, a); if (a.a !== undefined || a.cargo !== undefined) quote = null; render(); refresh(); },
  step: a => { sel.step = a.step; painted.panel = null; $('panel').innerHTML = ''; render(); refresh(); },
  launch: async s => { if (await cmd('open_route', { a: code(s.a), b: code(s.b), kind: s.kind, fare: s.fare, service: s.service, borrow: !!s.borrow })) { toast(`${code(s.a)} → ${code(s.b)} is open`); trail = []; sel = null; showRoute(s.a, s.b, s.cargo); } },
  idea: a => showRoute(a.hub, a.a === a.hub ? a.b : a.a, a.cargo, a.route === null ? a.kind : null),
  fly_here: a => showRoute(a.a ?? S.growth.hubs[0].airport, a.b, !!a.cargo),
  pickroute: a => { select(null); picking = { from: a.from ?? S.growth.hubs[0].airport, cargo: !!a.cargo }; update(); refresh(); globeFrom(picking.from); },
  unpick: () => { picking = null; update(); }, unpeek: () => { peek = null; render(); }, dismiss: a => { dismissed = a.key; update(); },
  shop: () => { const k = WORLD.kinds.filter(k => k.stage <= S.growth.stage && !k.cargo).pop(); shop = { cls: k.class, kind: k.kind, n: 1 }; render(); },
  stock: a => { if (a.cls) { shop.kind = WORLD.kinds.find(k => k.class === a.cls).kind; shop.n = 1; } if (a.kind) shop.n = 1; Object.assign(shop, a); render(); },
  shut_shop: () => { shop = null; modalKey = 'x'; modal(); },
  mode: () => { const m = Object.keys(MODES); mode = m[(m.indexOf(mode) + 1) % m.length]; update(); }, setmode: a => { mode = a.v; update(); },
  rivalroutes: () => { showRivals = !showRivals; update(); },
  zoom: a => zoom(a.f, W / 2, H / 2), home: () => fit(), globe: () => globe(),
  restart: async () => { intro = true; await post('/api/speed', { speed: 0 }); modal(); },
  cancel: () => { intro = false; modal(); },
  begin: async () => { if (await post('/api/new', { carrier: $('cr').value })) { intro = false; seenNews = null; readNews = null; legs.clear(); fit(); select({ type: 'ideas' }); await post('/api/speed', { speed: 1 }); } },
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
  if (act === 'yes' || act === 'no') return answer(act === 'yes');
  if (CONFIRM[act] && !FREE[act]?.(args)) return ask(act, args);
  return run(act, args);
});
async function run(act, args) {
  if (ACTIONS[act]) return ACTIONS[act](args);
  const ok = await cmd(act, args);
  if (ok && act === 'buy_planes') toast(`${args.count > 1 ? `${args.count} planes` : `A ${model(args.kind).name}`} on order. Delivery in 6 days`);
  if (ok && (act === 'borrow' || act === 'repay')) { toast(`${act === 'repay' ? 'Repaid' : 'Borrowed'} ${usd(args.amount)}`); if ($('amount')) $('amount').value = $('amount').defaultValue; }
  if (ok && ['propose', 'counter'].includes(act)) toast('Sent. They’ll answer within a week');
  if (ok && ['propose', 'counter', 'respond'].includes(act)) { closeDeal(); update(); }
  if (ok) refresh();
}
addEventListener('keydown', e => {
  if (asking) {
    if (e.key === 'Escape') answer(false);
    else if (e.key === 'Enter' && e.target.tagName !== 'BUTTON') { e.preventDefault(); if (!e.repeat) answer(true); }
    else if (e.key === 'Tab') { e.preventDefault(); const all = [...$('confirm').querySelectorAll('button:not(:disabled)')], i = all.indexOf(document.activeElement); all[(i + (e.shiftKey ? all.length - 1 : 1) + (i < 0 && e.shiftKey ? 1 : 0)) % all.length].focus(); }
    return;
  }
  if (e.target.matches?.('.money input') && (e.key === 'Enter' || e.key === 'Escape')) { if (e.key === 'Escape') e.target.value = e.target.defaultValue; return e.target.blur(); }
  if (!S || /INPUT|SELECT/.test(e.target.tagName)) return;
  if (paper) { if (e.key === 'Escape') return closePaper(); if (e.key === 'ArrowLeft' && paper.no > paper.first) return openPaper(paper.no - 1); if (e.key === 'ArrowRight' && paper.no < paper.last) return openPaper(paper.no + 1); }
  if (e.key === 'Escape' && shop) return ACTIONS.shut_shop();
  if (!$('modal').hidden && $('modal').className !== 'soft') return;
  if (e.code === 'Space' && e.target.tagName !== 'BUTTON') { e.preventDefault(); if (S.speed) lastSpeed = S.speed; post('/api/speed', { speed: S.speed ? 0 : lastSpeed }); }
  else if ('123'.includes(e.key)) post('/api/speed', { speed: +e.key });
  else if (e.key === 'Escape') { if (dealing) ACTIONS.shut_deal(); else if (picking) { picking = null; update(); } else select(null); }
});

addEventListener('resize', resize);
(async () => {
  resize(); requestAnimationFrame(draw);
  WORLD = await (await fetch('/api/world')).json();
  for (const k of WORLD.kinds) k.cargo = k.class === 'freighter';
  await follow(); setInterval(() => { if (S && S.version !== asOf) { asOf = S.version; refresh(); } }, 1500);
})();
