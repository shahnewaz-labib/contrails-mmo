// Paints the route lines and the airports for app.js, in the background, in square tiles like the land.
// app.js writes down what to draw as a tape: a list of parts, each with the box it fits in and its canvas calls.
const TAU = Math.PI * 2, TILE = 512, tapes = new Map();
let job = null, ready = false, running = false;
onmessage = ({ data: m }) => {
  if (m.tape) { tapes.set(m.id, { ...JSON.parse(m.tape), k: m.k, d: m.d }); for (const id of tapes.keys()) if (id < m.id - 1) tapes.delete(id); }
  else job = m;
  run();
};
const pause = new MessageChannel(); pause.port1.onmessage = () => { running = false; run(); };
/** One tile at a time, so a newer request can cut in. */
function run() {
  if (running || !ready || !job?.list.length) return;
  running = true;
  const [x, y] = job.list.shift(), t = tapes.get(job.id), pics = ['lines', 'spots'].map(l => t && picture(t[l], t, x * TILE, y * TILE));
  postMessage({ id: job.id, key: `${x},${y}`, pics }, pics.filter(p => p));
  pause.port2.postMessage(0);
}
const sheets = {};
/** One tile with its corner at (left, top), or null if nothing falls on it. */
function picture(parts, { k, d }, left, top) {
  const around = TAU * k, near = Math.round((left + TILE / 2) / around), size = Math.round(TILE * d); let g = null;
  for (let n = near - 2; n <= near + 2; n++) {
    const dx = Math.round(n * around) - left;
    for (const { b, o } of parts) {
      if (b[0] + dx > TILE || b[2] + dx < 0 || b[1] - top > TILE || b[3] - top < 0) continue;
      if (!g) { g = sheets[size] ||= new OffscreenCanvas(size, size).getContext('2d', { willReadFrequently: true }); g.setTransform(1, 0, 0, 1, 0, 0); g.clearRect(0, 0, size, size); }
      g.setTransform(d, 0, 0, d, dx * d, -top * d); g.globalAlpha = 1; g.lineCap = 'round'; g.textBaseline = 'middle'; g.textAlign = 'left';
      for (const [f, ...a] of o) if (f[0] === '=') g[f.slice(1)] = a[0]; else g[f](...a);
    }
  }
  return g && g.canvas.transferToImageBitmap();
}
(async () => {
  const font = new FontFace('Figtree', 'url(/figtree.woff2)', { weight: '300 900' });
  await font.load().then(f => fonts.add(f)).catch(() => {});
  ready = true; run();
})();
