// Paints the route lines and the airports for app.js, in the background, in square tiles like the land.
// app.js writes down what to draw as a tape: a list of parts, each with the box it fits in and its canvas calls.
const TAU = Math.PI * 2, TILE = 512, tapes = new Map();
let job = null, ready = false, running = false;
onmessage = ({ data: m }) => {
  if (m.tape) {
    // A layer that hasn't changed isn't sent again.
    const before = tapes.get(m.id - 1), read = l => m[l] ? JSON.parse(m[l]).map(p => ({ ...p, h: hash(JSON.stringify(p)) })) : before[l];
    tapes.set(m.id, { lines: read('lines'), spots: read('spots'), k: m.k, d: m.d, have: new Set(m.have), before: before?.made, made: new Map() }); for (const id of tapes.keys()) if (id < m.id - 1) tapes.delete(id);
  }
  else job = m;
  run();
};
const hash = s => { let h = 5381, g = 0; for (let i = 0; i < s.length; i++) { const c = s.charCodeAt(i); h = h * 33 ^ c; g = g * 31 + c | 0; } return `${h >>> 0}.${g}`; };
const pause = new MessageChannel(); pause.port1.onmessage = () => { running = false; run(); };
/** One tile at a time, so a newer request can cut in. */
function run() {
  if (running || !ready || !job?.list.length) return;
  running = true;
  const [x, y] = job.list.shift(), t = tapes.get(job.id), key = `${x},${y}`, marks = [];
  // app.js still has the tile from the tape before. If the same things fall on it, there's no need to paint it again.
  const pics = !t ? [null, null] : ['lines', 'spots'].map((l, i) => {
    const on = within(t[l], t, x * TILE, y * TILE), mark = marks[i] = on.map(([p, dx]) => `${p.h}@${dx}`).join();
    return !on.length ? null : t.have.has(key) && t.before?.get(key)?.[i] === mark ? 'same' : picture(on, t, y * TILE);
  });
  t?.made.set(key, marks); postMessage({ id: job.id, key, pics }, pics.filter(p => p && p !== 'same'));
  pause.port2.postMessage(0);
}
const sheets = {};
/** The parts that fall on the tile with its corner at (left, top), and how far across to draw each. */
function within(parts, { k }, left, top) {
  const around = TAU * k, near = Math.round((left + TILE / 2) / around), on = [];
  for (let n = near - 2; n <= near + 2; n++) {
    const dx = Math.round(n * around) - left;
    for (const p of parts) { const b = p.b; if (b[0] + dx <= TILE && b[2] + dx >= 0 && b[1] - top <= TILE && b[3] - top >= 0) on.push([p, dx]); }
  }
  return on;
}
function picture(on, { d }, top) {
  const size = Math.round(TILE * d), g = sheets[size] ||= new OffscreenCanvas(size, size).getContext('2d', { willReadFrequently: true });
  g.setTransform(1, 0, 0, 1, 0, 0); g.clearRect(0, 0, size, size);
  for (const [{ o }, dx] of on) {
    g.setTransform(d, 0, 0, d, dx * d, -top * d); g.globalAlpha = 1; g.lineCap = 'round'; g.textBaseline = 'middle'; g.textAlign = 'left';
    for (const [f, ...a] of o) if (f[0] === '=') g[f.slice(1)] = a[0]; else g[f](...a);
  }
  return g.canvas.transferToImageBitmap();
}
(async () => {
  const font = new FontFace('Figtree', 'url(/figtree.woff2)', { weight: '300 900' });
  await font.load().then(f => fonts.add(f)).catch(() => {});
  ready = true; run();
})();
