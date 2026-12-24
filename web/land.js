// Draws the land for app.js, in the background. The CPU does the drawing: filling coastlines this detailed holds up
// the graphics card, and then the whole map stutters.
const TAU = Math.PI * 2, TILE = 512;
const merc = (lon, lat) => [lon * Math.PI / 180, -Math.log(Math.tan(Math.PI / 4 + lat * Math.PI / 360))];
let lands = null, disputed = null, paints = [], d = 1, job = null, worldDue = false, running = false;
onmessage = ({ data: m }) => {
  if (m.paints) { paints = m.paints; d = m.d; worldDue = true; job = null; } else job = m;
  run();
};
const pause = new MessageChannel(); pause.port1.onmessage = () => { running = false; run(); };
/** One picture at a time, so a newer request can cut in. */
function run() {
  if (running || !lands || !worldDue && !job?.list.length) return;
  running = true;
  if (worldDue) { worldDue = false; const k = 1024 / Math.PI, y = -3.05, h = 4.65, pic = picture(2048, Math.round(h * k), k, -Math.PI, y, 0); postMessage({ world: { pic, y, h } }, [pic]); }
  else { const [x, y] = job.list.shift(), k = job.k, pic = picture(TILE, TILE, k, x * TILE / k, y * TILE / k, k < 420 ? 0 : k < 1500 ? 1 : 2); postMessage({ batch: job.batch, key: `${x},${y}`, pic }, [pic]); }
  pause.port2.postMessage(0);
}
const sheets = {};
function picture(w, h, k, left, top, level) {
  const cw = Math.round(w * d), ch = Math.round(h * d), key = `${cw},${ch}`;
  const g = sheets[key] ||= new OffscreenCanvas(cw, ch).getContext('2d', { alpha: false, willReadFrequently: true });
  g.setTransform(d, 0, 0, d, 0, 0); paintLand(g, w, h, k, left, top, level); return g.canvas.transferToImageBitmap();
}
/** Paint a w by h window of the map at zoom k, its top left corner at (left0, top0) on the map. */
function paintLand(g, w, h, k, left0, top0, level) {
  const near0 = Math.round((left0 + w / 2 / k) / TAU), copies = [near0 - 1, near0, near0 + 1], cx0 = left0 + w / 2 / k, cy0 = top0 + h / 2 / k;
  // The sea gets deeper to the south.
  const sea = g.createLinearGradient(0, (-1.6 - top0) * k, 0, (1.1 - top0) * k); sea.addColorStop(0, '#66b5ee'); sea.addColorStop(0.55, '#4c9fdf'); sea.addColorStop(1, '#3a8ad2');
  g.fillStyle = sea; g.fillRect(0, 0, w, h);
  // Grid of meridians and parallels.
  g.strokeStyle = '#ffffff1c'; g.lineWidth = 1; g.beginPath();
  const step = k > 1400 ? 5 : k > 500 ? 10 : 20;
  for (let lon = -180; lon < 180; lon += step) for (const n of copies) { const x = (lon * Math.PI / 180 + n * TAU - cx0) * k + w / 2; if (x > 0 && x < w) { g.moveTo(x, 0); g.lineTo(x, h); } }
  for (let lat = -60; lat <= 80; lat += step) { const y = (merc(0, lat)[1] - cy0) * k + h / 2; if (y > 0 && y < h) { g.moveTo(0, y); g.lineTo(w, y); } }
  g.stroke();
  for (const n of copies) {
    const edge = 12 / k, left = cx0 - w / 2 / k - n * TAU - edge, right = cx0 + w / 2 / k - n * TAU + edge, top = cy0 - h / 2 / k - edge, bottom = cy0 + h / 2 / k + edge;
    if (left > Math.PI || right < -Math.PI) continue;
    const near = [], allLand = new Path2D(), coast = new Path2D();
    for (const c of lands) {
      let own = null; for (const { b, path } of c.parts) if (b[0] <= right && b[2] >= left && b[1] <= bottom && b[3] >= top) { (own ||= new Path2D()).addPath(path[level]); coast.addPath(path[level + 3]); }
      if (own) { near.push([own, paints[c.c] || '#fdf5e2']); allLand.addPath(own); }
    }
    g.save(); g.translate(w / 2, h / 2); g.scale(k, k); g.translate(n * TAU - cx0, -cy0); g.lineJoin = 'round';
    // Shallow water around the coasts.
    for (const [px, a] of [[16, '#ffffff1a'], [8, '#ffffff26']]) { g.strokeStyle = a; g.lineWidth = px / k; g.stroke(coast); }
    g.save(); g.translate(0, 3 / k); g.strokeStyle = g.fillStyle = '#cdbb93'; g.lineWidth = 1.5 / k; g.fill(allLand, 'evenodd'); g.stroke(allLand); g.restore();
    for (const [own, color] of near) { g.fillStyle = color; g.fill(own, 'evenodd'); g.strokeStyle = '#dccfb0'; g.lineWidth = 1 / k; g.stroke(own); }
    g.strokeStyle = '#6f6248'; g.lineWidth = 1.2 / k; g.setLineDash([4 / k, 4 / k]); g.stroke(disputed); g.setLineDash([]);
    g.restore();
    g.textAlign = 'center'; g.textBaseline = 'middle'; g.fillStyle = '#8a7a5699';
    for (const c of lands) {
      const wide = (c.big[2] - c.big[0]) * k, x = (c.at[0] + n * TAU - cx0) * k + w / 2, y = (c.at[1] - cy0) * k + h / 2;
      if (x + wide / 2 < 0 || x - wide / 2 > w || y < -20 || y > h + 20) continue;
      const size = Math.min(22, wide / c.name.length * 0.9); if (size < 9) continue;
      g.font = `700 ${size}px Figtree, system-ui`; if ('letterSpacing' in g) g.letterSpacing = `${size * 0.16}px`;
      if (g.measureText(c.name).width < wide * 0.95) g.fillText(c.name, x, y);
      if ('letterSpacing' in g) g.letterSpacing = '0px';
    }
  }
}

(async () => {
  const font = new FontFace('Figtree', 'url(/figtree.woff2)', { weight: '300 900' });
  await font.load().then(f => fonts.add(f)).catch(() => {});
  const [shapes, lines] = await Promise.all(['/countries.json', '/borders.json'].map(async f => (await fetch(f)).json()));
  // Three levels of detail. Points snap to a grid about half a pixel wide, so neighbours still share a border.
  // The last three are rougher still, for the glow along each level's coasts.
  const GRID = [0.0012, 0.00033, 0, 0.01, 0.0035, 0.001];
  lands = shapes.map(s => {
    const parts = []; let most = 0, big;
    for (const poly of s.p) {
      const b = [9, 9, -9, -9], path = GRID.map(() => new Path2D());
      for (const ring of poly) {
        const pts = ring.map(p => merc(...p));
        GRID.forEach((grid, l) => { let ox, oy, n = 0; for (let [x, y] of pts) { if (grid) { x = Math.round(x / grid) * grid; y = Math.round(y / grid) * grid; if (x === ox && y === oy) continue; } path[l][n++ ? 'lineTo' : 'moveTo'](x, y); ox = x; oy = y; } path[l].closePath(); });
        for (const [x, y] of pts) { b[0] = Math.min(b[0], x); b[1] = Math.min(b[1], y); b[2] = Math.max(b[2], x); b[3] = Math.max(b[3], y); }
      }
      const area = (b[2] - b[0]) * (b[3] - b[1]); if (area > most) { most = area; big = b; }
      parts.push({ b, path });
    }
    return { c: s.c, name: s.n.toUpperCase(), at: merc(s.x, s.y), parts, big };
  });
  disputed = new Path2D(); for (const l of lines) l.forEach((p, i) => disputed[i ? 'lineTo' : 'moveTo'](...merc(...p)));
  run();
})();
