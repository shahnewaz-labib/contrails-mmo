'use strict';
const $ = id => document.getElementById(id);
const cv = $('map'), cx = cv.getContext('2d');
const esc = s => String(s).replace(/[&<>"']/g, c => `&#${c.charCodeAt(0)};`);
const usd = v => { const s = v < 0 ? '−' : '', a = Math.abs(v); return s + (a >= 1e9 ? `$${(a / 1e9).toFixed(2)}B` : a >= 1e6 ? `$${(a / 1e6).toFixed(1)}M` : `$${Math.round(a / 1e3)}k`); };
const gain = v => `<span class="${v < 0 ? 'bad' : 'good'}">${v < 0 ? '' : '+'}${usd(v)}</span>`;
const model = kind => S.kinds.find(k => k.kind === kind);

let S = null, land = [], sel = null, quote = null, view = null, drag = null, hover = null;
let seenNews = null, pressing = false, intro = false, allPlanes = false, lastSpeed = 1, visual = 0, lastFrame = 0;
const floats = [], legs = new Map();

// ---- server -----------------------------------------------------------------
async function post(path, body) {
  try {
    const r = await fetch(path, { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(body) });
    const j = await r.json();
    if (!r.ok) toast(j.error, true);
    await poll();
    return r.ok;
  } catch { toast('The server isn’t answering', true); return false; }
}
const cmd = (type, args = {}) => post('/api/cmd', { type, ...args });
const code = i => S.airports[i].code;
async function getQuote(a, b) {
  try { const r = await fetch(`/api/quote?a=${code(a)}&b=${code(b)}`); return r.ok ? { ...await r.json(), a, b } : null; } catch { return null; }
}
let polling = false;
async function poll() {
  if (polling) return;
  polling = true;
  try { const r = await fetch('/api/state'); S = await r.json(); update(); } catch { /* retried on the next poll */ }
  polling = false;
}

function toast(text, err) {
  const d = document.createElement('div');
  d.textContent = text; if (err) d.className = 'err';
  $('toasts').append(d);
  setTimeout(() => d.remove(), 4500);
  while ($('toasts').children.length > 3) $('toasts').firstChild.remove();
}

// ---- map --------------------------------------------------------------------
const merc = (lon, lat) => [lon * Math.PI / 180, -Math.log(Math.tan(Math.PI / 4 + lat * Math.PI / 360))];
let landPath = null, borderPath = null, disputedPath = null, W = 0, H = 0;
function resize() {
  const d = devicePixelRatio || 1; W = innerWidth; H = innerHeight;
  cv.width = W * d; cv.height = H * d;
  if (!view) fit();
}
function fit() {
  const [x0, y1] = merc(36, 1), [x1, y0] = merc(95, 37);
  // Keep every airport clear of the side panels.
  const [l, r] = W > 900 ? [245, 340] : [30, 30];
  const k = Math.min((W - l - r) / (x1 - x0), (H - 90) / (y1 - y0));
  view = { k, x: (x0 + x1) / 2 - (l - r) / 2 / k, y: (y0 + y1) / 2 - 10 / k };
}
const toScreen = ([x, y]) => [(x - view.x) * view.k + W / 2, (y - view.y) * view.k + H / 2];
const place = i => toScreen(merc(S.airports[i].lon, S.airports[i].lat));

function curve(r) {
  // Bow each airline's line a little differently so shared routes stay readable.
  const p = place(r.a), q = place(r.b), dx = q[0] - p[0], dy = q[1] - p[1];
  const bow = 0.13 + (r.airline - 2) * 0.035;
  const s = dx > 0 ? 1 : -1;
  return [p, [(p[0] + q[0]) / 2 + dy * bow * s, (p[1] + q[1]) / 2 - dx * bow * s], q];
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
  if (!S || !view) return;
  visual += dt * [0, 1, 1.9, 3.2][S.speed];
  const d = devicePixelRatio || 1;
  cx.setTransform(d, 0, 0, d, 0, 0);
  cx.fillStyle = '#cbdde8'; cx.fillRect(0, 0, W, H);
  if (landPath) {
    cx.save(); cx.translate(W / 2, H / 2); cx.scale(view.k, view.k); cx.translate(-view.x, -view.y);
    cx.fillStyle = '#f8f6ef'; cx.strokeStyle = '#8aa3b0'; cx.lineWidth = 1 / view.k;
    cx.fill(landPath, 'evenodd'); cx.stroke(landPath);
    if (borderPath) {
      cx.strokeStyle = '#b3aa9a'; cx.lineWidth = 1.2 / view.k; cx.lineJoin = 'round'; cx.stroke(borderPath);
      cx.setLineDash([4 / view.k, 4 / view.k]); cx.stroke(disputedPath);
    }
    cx.restore();
  }
  const focus = sel?.type === 'airline' ? sel.i : null;
  const order = [...S.routes].sort((a, b) => (a.airline === S.me) - (b.airline === S.me));
  for (const r of order) {
    const c = curve(r), mine = r.airline === S.me, color = S.airlines[r.airline].color;
    const picked = sel?.type === 'route' && sel.id === r.id, hot = hover?.route === r.id;
    const losing = mine && r.profit < 0 && S.day > r.opened + 14;
    cx.beginPath(); cx.moveTo(...c[0]); cx.quadraticCurveTo(...c[1], ...c[2]);
    cx.strokeStyle = color; cx.setLineDash(losing ? [5, 6] : []);
    cx.globalAlpha = picked || hot ? 1 : focus !== null ? (r.airline === focus ? 0.95 : 0.1) : mine ? 0.45 + 0.55 * r.load : 0.38;
    if (losing) cx.globalAlpha *= 0.55 + 0.45 * Math.sin(now / 160);
    if (mine && r.load > 0.85 && !losing) { cx.save(); cx.lineWidth = 8; cx.globalAlpha *= 0.22; cx.stroke(); cx.restore(); }
    cx.lineWidth = picked || hot ? 3.5 : mine ? 2.2 : 1.3; cx.stroke(); cx.setLineDash([]);
    // Planes are decoration: they show how busy a route is, not real positions.
    const shut = S.airports[r.a].closed || S.airports[r.b].closed;
    cx.globalAlpha = focus !== null && r.airline !== focus ? 0.12 : mine ? 1 : 0.7;
    if (!shut) for (const p of r.planes) {
      if (p.ready_in) continue;
      const trip = visual / (2.2 + r.km / 550) + (p.id * 0.618) % 1, leg = Math.floor(trip), f = trip - leg;
      const back = leg % 2 === 1, t = back ? 1 - f : f, at = along(c, t), to = along(c, t + (back ? -0.01 : 0.01));
      plane(at[0], at[1], Math.atan2(to[1] - at[1], to[0] - at[0]), p.kind, mine ? 1.1 : 0.8, color, mine);
      if (mine && legs.has(p.id) && legs.get(p.id) !== leg && S.speed && r.pax > 0) floats.push({ at: back ? r.a : r.b, t: now, v: r.profit });
      if (mine) legs.set(p.id, leg);
    }
  }
  cx.globalAlpha = 1;
  drawAirports(now);
  if (drag?.from !== undefined && drag.moved) {
    const p = place(drag.from), bad = quote?.error;
    cx.strokeStyle = bad ? '#c81e3a' : S.airlines[S.me].color; cx.lineWidth = 3; cx.setLineDash([9, 7]); cx.lineDashOffset = -now / 30;
    cx.beginPath(); cx.moveTo(...p); cx.lineTo(drag.x, drag.y); cx.stroke(); cx.setLineDash([]);
  }
  cx.font = '600 12px system-ui'; cx.textAlign = 'center';
  for (let i = floats.length - 1; i >= 0; i--) {
    const f = floats[i], age = (now - f.t) / 1100;
    if (age > 1 || floats.length > 25) { floats.splice(i, 1); continue; }
    const p = place(f.at);
    cx.globalAlpha = 1 - age; cx.fillStyle = f.v < 0 ? '#c81e3a' : '#137a4b';
    cx.fillText(`${f.v < 0 ? '' : '+'}${usd(f.v)}/day`, p[0], p[1] - 16 - age * 24);
  }
  cx.globalAlpha = 1;
}

function drawAirports(now) {
  const mine = S.airlines[S.me].color;
  cx.textAlign = 'left'; cx.textBaseline = 'middle';
  // Labels keep clear of dots and of each other.
  const taken = S.airports.map((a, i) => { const [x, y] = place(i), q = 6 + a.size * 0.55; return [x - q, y, 2 * q]; });
  S.airports.map((a, i) => i).sort((x, y) => S.airports[y].size - S.airports[x].size).forEach(i => {
    const a = S.airports[i], [x, y] = place(i), rad = 4 + a.size * 0.55, full = a.used >= a.slots;
    const auction = S.auctions.some(q => q.airport === i), home = i === S.airlines[S.me].home;
    if (auction || a.festive) {
      cx.strokeStyle = auction ? '#d98200' : '#c238a8'; cx.globalAlpha = 1 - (now / 1400) % 1; cx.lineWidth = 2;
      cx.beginPath(); cx.arc(x, y, rad + 4 + 20 * ((now / 1400) % 1), 0, 7); cx.stroke(); cx.globalAlpha = 1;
    }
    cx.beginPath(); cx.arc(x, y, rad, 0, 7); cx.fillStyle = a.closed ? '#d98a92' : home ? mine : '#2c4a5a'; cx.fill();
    // Ring shows how full the airport is.
    cx.lineWidth = 3; cx.strokeStyle = '#fff'; cx.beginPath(); cx.arc(x, y, rad + 3.5, 0, 7); cx.stroke();
    cx.strokeStyle = full ? '#d3263d' : '#2fae74'; cx.beginPath(); cx.arc(x, y, rad + 3.5, -Math.PI / 2, -Math.PI / 2 + Math.PI * 2 * Math.min(1, a.used / a.slots)); cx.stroke();
    if (hover?.airport === i || drag?.from === i) { cx.strokeStyle = '#17303d'; cx.lineWidth = 2; cx.beginPath(); cx.arc(x, y, rad + 8, 0, 7); cx.stroke(); }
    cx.font = `${home ? 700 : 600} 13px system-ui`;
    const label = a.code + (a.closed ? ` (closed ${a.closed}d)` : ''), w = cx.measureText(label).width;
    for (const [lx, ly] of [[x + rad + 9, y], [x - rad - 9 - w, y], [x - w / 2, y + rad + 15], [x - w / 2, y - rad - 14]]) {
      if (lx < 4 && x > 4 || lx + w > W - 4 && x < W - 4) continue; // would run off the screen
      if (taken.some(t => lx < t[0] + t[2] && lx + w > t[0] && Math.abs(ly - t[1]) < 15)) continue;
      taken.push([lx, ly, w]);
      cx.lineWidth = 3.5; cx.strokeStyle = '#fffffff0'; cx.lineJoin = 'round'; cx.strokeText(label, lx, ly);
      cx.fillStyle = home ? mine : '#17303d'; cx.fillText(label, lx, ly); break;
    }
  });
}

function hitAirport(x, y) {
  let best = null, d = 22;
  S.airports.forEach((_, i) => { const p = place(i), q = Math.hypot(p[0] - x, p[1] - y); if (q < d) { d = q; best = i; } });
  return best;
}
function hitRoute(x, y) {
  let best = null, d = 9;
  for (const r of S.routes) {
    const c = curve(r), bias = r.airline === S.me ? 2 : 0;
    for (let t = 0.05; t < 1; t += 0.02) { const p = along(c, t), q = Math.hypot(p[0] - x, p[1] - y) - bias; if (q < d) { d = q; best = r.id; } }
  }
  return best;
}

const fingers = new Map();
let pinch = null;
function zoom(f, x, y) {
  const k = Math.max(300, Math.min(9000, view.k * f));
  const mx = (x - W / 2) / view.k + view.x, my = (y - H / 2) / view.k + view.y;
  view.x = mx - (x - W / 2) / k; view.y = my - (y - H / 2) / k; view.k = k;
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
    view.x -= (n.x - pinch.x) / view.k; view.y -= (n.y - pinch.y) / view.k;
    zoom(n.d / pinch.d, n.x, n.y); pinch = n; return;
  }
  if (drag) {
    drag.x = x; drag.y = y;
    if (Math.hypot(x - drag.sx, y - drag.sy) > 6) drag.moved = true;
    if (drag.from === undefined) { if (drag.moved) { view.x = drag.vx - (x - drag.sx) / view.k; view.y = drag.vy - (y - drag.sy) / view.k; } return; }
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
    if (to === undefined || to === drag.from) { html = `From <b>${esc(S.airports[drag.from].code)}</b> to…`; quote = null; asked = ''; }
    else {
      const key = `${drag.from}-${to}`;
      if (asked !== key) { asked = key; quote = null; getQuote(drag.from, to).then(q => { if (asked === key && drag) { quote = q; tip(drag.x, drag.y); } }); }
      html = `<b>${esc(S.airports[drag.from].code)} – ${esc(S.airports[to].code)}</b>`;
      if (quote) {
        const best = Math.max(...quote.kinds.filter(k => k.in_range).map(k => k.profit));
        html += quote.error ? `<br><span class="bad">${esc(quote.error)}</span>` : `<br>${Math.round(quote.demand)} passengers a day<br>Best plane: ${gain(best)}/day`;
      }
    }
  } else if (hover?.airport !== undefined) {
    const a = S.airports[hover.airport];
    html = `<b>${a.code}</b> ${esc(a.city)}, ${esc(S.countries[a.country].name)}<br>${a.used}/${a.slots} slots used<br><span class="dim">Drag to open a route</span>`;
  } else if (hover?.route) {
    const r = S.routes.find(q => q.id === hover.route);
    if (r) html = `<b style="color:${r.airline === S.me ? 'var(--me)' : esc(S.airlines[r.airline].color)}">${esc(S.airlines[r.airline].name)}</b><br>${esc(S.airports[r.a].code)} – ${esc(S.airports[r.b].code)}<br>${Math.round(r.load * 100)}% full, $${Math.round(r.price)} fare`;
  }
  t.hidden = !html; t.innerHTML = html;
  t.style.left = Math.min(x + 16, W - 280) + 'px'; t.style.top = Math.min(y + 16, H - 100) + 'px';
}

// ---- panels -----------------------------------------------------------------
function select(s) {
  sel = s; quote = null; allPlanes = false; paint('panel', '');
  render(); refreshQuote();
}
async function refreshQuote() {
  if (!S || !sel) return;
  const s = sel, r = s.type === 'route' && S.routes.find(q => q.id === s.id);
  if (s.type === 'open' || (r && r.airline === S.me)) {
    const q = await getQuote(r ? r.a : s.a, r ? r.b : s.b);
    if (sel === s) { quote = q; render(); }
  }
}
const painted = {};
function paint(id, html) {
  if (painted[id] === html || (pressing && html)) return; // never swap a button out mid-click
  painted[id] = html; $(id).innerHTML = html;
}
const btn = (act, label, args = {}, cls = '', off = false) => `<button class="${cls}" data-act="${act}" data-args="${esc(JSON.stringify(args))}" ${off ? 'disabled' : ''}>${label}</button>`;
const bar = (v, color) => `<div class="bar"><i style="left:0;width:${Math.max(0, Math.min(100, v))}%;background:${color}"></i></div>`;
const mood = v => v > 40 ? 'loves you' : v > 12 ? 'likes you' : v > -12 ? 'neutral' : v > -45 ? 'annoyed' : 'furious';
const row = (a, b) => `<div class="row"><span class="dim">${a}</span><span>${b}</span></div>`;

function planeChoices(act, args) {
  if (!quote) return '<p class="dim">Running the numbers…</p>';
  // Lead with free parked planes, then the best earners you can actually buy.
  const slots = act === 'open_route' ? quote.fee || 0 : 0, usable = k => k.in_range && k.price + slots <= S.self.cash;
  const list = [...quote.kinds].sort((x, y) => usable(y) - usable(x) || y.in_range - x.in_range || (y.price === 0) - (x.price === 0) || y.profit - x.profit);
  return (allPlanes ? list : list.slice(0, 3)).map(k => {
    const cost = k.price + (act === 'open_route' ? quote.fee || 0 : 0), poor = cost > S.self.cash;
    const note = !k.in_range ? 'out of range' : k.price ? `${usd(cost)} total` : `idle plane${cost ? `, ${usd(cost)} in slots` : ', free'}`;
    return btn(act, `<b>${k.name}</b><span>${k.in_range ? gain(k.profit) + '/day' : ''}</span><small>${k.seats} seats, ${note}${poor && k.in_range ? ' (can’t afford)' : ''}</small>`, { ...args, kind: k.kind }, 'pick', !k.in_range || poor || !!quote.error);
  }).join('') + `<div class="acts">${btn('all_planes', allPlanes ? 'Show the best three' : `Show all ${list.length} planes`)}</div>`;
}

function panelHtml() {
  const A = S.airports, me = S.me;
  if (sel.type === 'open') {
    const names = (quote?.rivals || []).map(i => S.airlines[i].name);
    return `<h2>${esc(A[sel.a].code)} – ${esc(A[sel.b].code)}</h2>` + (quote ? `<p class="dim">${Math.round(quote.km)} km, ${Math.round(quote.demand)} passengers a day, $${Math.round(quote.fare)} standard fare</p>`
      + (quote.error ? `<p class="bad">${esc(quote.error)}</p>` : names.length ? `<p class="bad">${esc(names.join(', '))} already fl${names.length > 1 ? 'y' : 'ies'} this. They won’t like it.</p>` : '<p class="good">Nobody flies this yet.</p>') : '')
      + '<h3>Launch with</h3>' + planeChoices('open_route', { a: code(sel.a), b: code(sel.b) });
  }
  if (sel.type === 'route') {
    const r = S.routes.find(q => q.id === sel.id); if (!r) return null;
    const l = S.airlines[r.airline], foes = S.routes.filter(q => q.a === r.a && q.b === r.b && q.airline !== r.airline);
    let h = `<h2>${esc(A[r.a].code)} – ${esc(A[r.b].code)}</h2><p style="color:${esc(l.color)}">${esc(l.name)}</p>`
      + row('How full', `${Math.round(r.load * 100)}%`) + bar(r.load * 100, r.load > 0.6 ? 'var(--good)' : 'var(--bad)') + row('Passengers', `${Math.round(r.pax)} a day`);
    if (r.airline !== me) return h + row('Fare', `$${Math.round(r.price)}`) + row('Planes', r.planes.length)
      + `<div class="acts">${btn('fly_here', S.routes.some(q => q.airline === me && q.a === r.a && q.b === r.b) ? 'Go to your route' : 'Compete here', { a: r.a, b: r.b }, 'go')}${btn('airline', `Talk to ${esc(l.name)}`, { i: r.airline })}</div>`;
    h += row('Profit', gain(r.profit) + '/day')
      + `<h3>Fare: $<span id="fareval">${Math.round(r.price / r.fare * r.set_fare)}</span>${r.fare < r.set_fare ? ` <span class="bad">(war price $${Math.round(r.price)})</span>` : ''}</h3>`
      + `<input type="range" aria-label="Fare" id="fare" min="0.5" max="1.6" step="0.02" value="${r.set_fare}" data-base="${r.price / r.fare}" data-route="${r.id}">`
      + `<div class="row dim"><small>Cheap and full</small><small>Pricey and empty</small></div>`
      + foes.map(q => row(esc(S.airlines[q.airline].name), `$${Math.round(q.price)}, ${Math.round(q.load * 100)}% full`)).join('')
      + (foes.length ? `<div class="acts">${btn('set_match', r.matching ? '✓ Matching cheapest rival' : 'Always match cheapest rival', { route: r.id, on: !r.matching })}</div>` : '')
      + `<h3>${r.planes.length} plane${r.planes.length > 1 ? 's' : ''}: ${r.planes.map(p => model(p.kind).name + (p.ready_in ? ` (in ${p.ready_in}d)` : p.cond < 45 ? ' (worn out)' : '')).join(', ')}</h3>`
      + '<h3>Add a plane</h3>' + planeChoices('add_plane', { route: r.id })
      + `<div class="acts">${r.planes.length > 1 ? btn('remove_plane', 'Park a plane', { route: r.id }) : ''}${btn('close_route', 'Close route', { route: r.id }, 'danger')}</div>`;
    return h;
  }
  if (sel.type === 'airport') {
    const a = A[sel.i], c = S.countries[a.country], here = S.routes.filter(r => r.a === sel.i || r.b === sel.i);
    const count = S.airlines.map((l, i) => [l, here.filter(r => r.airline === i).length]).filter(x => x[1]).sort((x, y) => y[1] - x[1]);
    const q = S.auctions.find(q => q.airport === sel.i), min = q && q.bid * (q.leader === null ? 1 : 1.1);
    return `<h2>${a.code}</h2><p class="dim">${esc(a.city)}, ${esc(c.name)}</p>` + (a.closed ? `<p class="bad">Closed by storms for ${a.closed} days</p>` : '') + (a.festive ? `<p class="good">Festival crowds for ${a.festive} days</p>` : '')
      + row('Slots', `${a.used} of ${a.slots}${a.used >= a.slots ? ' <span class="bad">full</span>' : ''}`) + bar(a.used / a.slots * 100, a.used >= a.slots ? 'var(--bad)' : 'var(--good)')
      + row('Next slot costs you', a.held ? 'nothing, you hold one' : usd(a.fee))
      + (q ? `<h3>Slot auction, ${q.ends_in} days left</h3>${row(q.leader === null ? 'Opening bid' : `${esc(S.airlines[q.leader].name)} leads`, usd(q.bid))}<div class="acts">${btn('bid', q.leader === me ? 'You’re winning' : `Bid ${usd(min)}`, { airport: a.code, amount: min }, 'go', q.leader === me || min > S.self.cash)}</div>` : '')
      + '<h3>Who flies here</h3>' + (count.map(([l, n]) => row(`<span style="color:${esc(l.color)}">${esc(l.name)}</span>`, `${n} route${n > 1 ? 's' : ''}`)).join('') || '<p class="dim">Nobody. Yet.</p>')
      + `<h3>${esc(c.name)} ${mood(c.opinion)}</h3>` + row('Opinion', Math.round(c.opinion)) + bar((c.opinion + 100) / 2, c.opinion < 0 ? 'var(--bad)' : 'var(--good)')
      + row('Monopoly heat', `${Math.round(c.heat)}%`) + bar(c.heat, '#d9691e') + (c.heat > 50 ? '<p class="bad">Regulators are building a case against you.</p>' : '')
      + `<div class="acts">${btn('lobby', c.lobby_in ? `Lobbied, wait ${c.lobby_in} days` : 'Lobby the government, $2.0M', { country: a.country }, '', !!c.lobby_in || S.self.cash < 2e6)}</div>`;
  }
  if (sel.type === 'airline') {
    const l = S.airlines[sel.i], to = sel.i, deal = (key, d, label, what) => l[key]
      ? btn('break_deal', `Tear up ${label}`, { with: to, deal: d }, 'danger') : btn('propose', l.pending.includes(d) ? `${label} offered…` : `Offer ${label}`, { to, deal: d }, '', l.war || l.pending.includes(d));
    return `<h2 style="color:${esc(l.color)}">${esc(l.name)}</h2><p class="dim">${mood(l.relation)}</p>`
      + row('Company value', usd(l.value)) + row('Reputation', Math.round(l.rep)) + bar(l.rep, 'var(--good)') + row('Trustworthiness', Math.round(l.trust)) + bar(l.trust, l.trust < 40 ? 'var(--bad)' : 'var(--good)')
      + row('Feelings about you', Math.round(l.relation)) + bar((l.relation + 100) / 2, l.relation < 0 ? 'var(--bad)' : 'var(--good)')
      + (l.war ? `<h3 class="bad">Fare war</h3><p>Shared routes are stuck at rock-bottom fares. Whoever gives in leaves the best one.</p><div class="acts">${btn('concede', 'Surrender', { to }, 'danger')}</div>` : '')
      + `<h3>Deals</h3><p class="dim">Codeshare: you both draw more passengers.<br>Non-compete: no new routes on top of each other.</p><div class="acts">${deal('codeshare', 'codeshare', 'codeshare')}${deal('non_compete', 'non_compete', 'non-compete')}</div>`
      + (l.codeshare || l.non_compete ? '<p class="dim">Breaking a deal costs you 25 trust with everyone.</p>' : '')
      + (l.war ? '' : `<h3>Hostilities</h3>${l.truce ? '<p class="dim">A truce is in force.</p>' : l.shared ? `<p class="dim">You overlap on ${l.shared} route${l.shared > 1 ? 's' : ''}.</p>` : '<p class="dim">You need a shared route to start a fare war.</p>'}<div class="acts">${btn('declare_war', 'Start a fare war', { on: to }, 'danger', l.truce || !l.shared)}</div>`);
  }
  const s = S.self, my = S.airlines[me], pay = Math.min(10e6, s.debt), loan = Math.min(10e6, s.credit);
  return `<h2 style="color:var(--me)">${esc(my.name)}</h2>` + row('Company value', usd(my.value)) + row('Cash', usd(s.cash)) + row('Debt (10% a year)', usd(s.debt)) + row('Bank will lend', usd(s.credit))
    + `<div class="acts">${btn('borrow', `Borrow ${usd(loan)}`, { amount: loan }, '', loan < 1e5)}${btn('repay', `Repay ${usd(pay)}`, { amount: pay }, '', pay < 1 || s.cash < pay)}</div>`
    + `<h3>Reputation ${Math.round(my.rep)}, trust ${Math.round(my.trust)}</h3>` + bar(my.rep, 'var(--good)')
    + '<h3>Maintenance</h3><p class="dim">Lean saves 30% on upkeep. Then things start falling off.</p><div class="acts">' + ['lean', 'standard', 'premium'].map(l => btn('set_upkeep', l[0].toUpperCase() + l.slice(1), { level: l }, s.upkeep === l ? 'go' : '')).join('') + '</div>'
    + '<h3>Parked planes</h3>' + (s.idle.some(Boolean) ? S.kinds.map((k, i) => s.idle[i] ? `<div class="row"><span>${s.idle[i]} × ${k.name}</span>${btn('sell_plane', 'Sell one', { kind: k.kind })}</div>` : '').join('') : '<p class="dim">None. Everything’s flying.</p>')
    + `<h3>New game</h3><div class="acts">${btn('restart', 'Start over…', {}, 'danger')}</div>`;
}

function render() {
  if (!S) return;
  const html = sel ? panelHtml() : null;
  if (sel && html === null) sel = null;
  $('panel').hidden = !sel;
  if (sel) paint('panel', `<button class="x" data-act="shut" aria-label="Close">×</button>${html}`);
}

function update() {
  const me = S.airlines[S.me], s = S.self;
  document.documentElement.style.setProperty('--me', me.color);
  paint('company', esc(me.name));
  const rank = S.airlines.filter(a => a.value > me.value).length + 1;
  paint('stats', `<div><small>Cash</small><b class="${s.cash < 0 ? 'bad' : ''}">${usd(s.cash)}</b></div><div><small>Per day</small><b>${gain(s.net)}</b></div><div><small>Value</small><b>${usd(me.value)}</b> <span class="dim">#${rank}</span></div><div><small>Fuel</small><b class="${S.fuel > 1.25 ? 'bad' : ''}">${Math.round(S.fuel * 100)}</b>${s.cheap_fuel ? ' <span class="good">−35%</span>' : ''}</div>`
    + (s.red_days ? `<div class="bad"><small>Bankrupt in</small><b>${30 - s.red_days} days</b></div>` : ''));
  $('date').textContent = `Year ${Math.min(3, Math.floor(S.day / 365) + 1)}, day ${S.finished ? 365 : S.day % 365 + 1}`;
  document.querySelectorAll('[data-speed]').forEach(b => b.classList.toggle('on', +b.dataset.speed === S.speed));
  paint('rivals', S.airlines.map((a, i) => i).sort((x, y) => S.airlines[y].value - S.airlines[x].value).map(i => {
    const a = S.airlines[i], note = i === S.me ? 'You' : a.war ? '<span class="bad">Fare war!</span>' : [a.codeshare && 'codeshare', a.non_compete && 'non-compete'].filter(Boolean).join(', ') || mood(a.relation);
    return `<button data-act="${i === S.me ? 'company' : 'airline'}" data-args='{"i":${i}}'><i style="background:${esc(a.color)}"></i><b>${esc(a.name)}</b><span>${usd(a.value)}</span><small>${note}</small></button>`;
  }).join(''));
  paint('inbox', S.offers.map(o => `<div class="mail"><p><b style="color:${esc(S.airlines[o.from].color)}">${esc(S.airlines[o.from].name)}</b> offers a ${o.deal === 'codeshare' ? 'codeshare' : 'non-compete'}. <span class="dim">${o.expires - S.day} days to answer</span></p><div class="acts">${btn('respond', 'Accept', { offer: o.id, accept: true }, 'go')}${btn('respond', 'Refuse', { offer: o.id, accept: false })}</div></div>`).join(''));
  paint('news', S.news.slice(0, 5).map(n => `<p class="${esc(n.kind)}" title="${esc(n.text)}"><time>Day ${n.day}</time>${esc(n.text)}</p>`).join(''));
  const top = S.news[0]?.id || 0;
  if (seenNews !== null) for (const n of S.news.filter(n => n.id > seenNews).reverse())
    if (n.kind === 'war' || n.kind === 'betrayal' ? n.text.includes(me.name) : n.kind === 'incident' || n.kind === 'politics' || n.kind === 'card' ? n.who === S.me : n.kind === 'world') toast(n.text);
  seenNews = top;
  modal(); render();
}

// ---- modals -----------------------------------------------------------------
let modalKey = '';
function modal() {
  const c = S.self.card, key = intro ? 'intro' : S.finished ? 'end' : c ? `card${c.id}-${c.expires}` : '';
  if (key === modalKey) return;
  modalKey = key; $('modal').hidden = !key;
  let h = '';
  if (key === 'intro') h = `<h1>Run an airline. Make enemies.</h1><ul><li><b>Drag from one airport to another</b> to open a route.</li><li>Click a route to change its fare or add planes.</li><li>Click a rival to make deals, or break them.</li></ul><p>Most valuable airline after three years wins.</p>
    <label for="cr">Your airline</label><select id="cr">${S.carriers.map(c => `<option value="${c.code}">${esc(c.name)}, ${esc(S.airports.find(a => a.code === c.home).code)}</option>`).join('')}</select>${btn('begin', 'Take off', {}, 'go')}`;
  else if (key === 'end') { const o = [...S.airlines].sort((a, b) => b.value - a.value); h = `<h1>${o[0] === S.airlines[S.me] ? 'You rule the skies' : `${esc(o[0].name)} wins`}</h1>${o.map((a, i) => row(`${i + 1}. <span style="color:${esc(a.color)}">${esc(a.name)}</span>`, usd(a.value))).join('')}${btn('restart', 'Play again', {}, 'go')}`; }
  else if (key) h = `<h1>${esc(c.title)}</h1><p>${esc(c.text)}</p>` + [0, 1].map(i => btn('choose', `<b>${esc(c.options[i])}</b><small>${esc(c.hints[i])}</small>`, { option: i }, 'pick')).join('');
  $('modal').innerHTML = key ? `<div role="dialog" aria-modal="true">${h}</div>` : '';
  $('modal').querySelector('button,input')?.focus();
}

// ---- input ------------------------------------------------------------------
addEventListener('pointerdown', e => { pressing = e.target !== cv; }, true);
addEventListener('pointerup', () => setTimeout(() => { pressing = false; }, 0), true);
addEventListener('pointercancel', () => { pressing = false; }, true);
document.addEventListener('input', e => { if (e.target.id === 'fare') $('fareval').textContent = Math.round(e.target.value * e.target.dataset.base); });
document.addEventListener('change', e => { if (e.target.id === 'fare') { cmd('set_fare', { route: +e.target.dataset.route, fare: +e.target.value }); e.target.blur(); } });
document.addEventListener('click', async e => {
  const b = e.target.closest('button'); if (!b || !S) return;
  if (b.dataset.speed) return post('/api/speed', { speed: +b.dataset.speed });
  const act = b.dataset.act, args = JSON.parse(b.dataset.args || '{}');
  if (!act) return;
  if (act === 'shut') return select(null);
  if (act === 'all_planes') { allPlanes = !allPlanes; return render(); }
  if (act === 'company') return select({ type: 'company' });
  if (act === 'airline') return select({ type: 'airline', i: args.i });
  if (act === 'fly_here') { const r = S.routes.find(q => q.airline === S.me && q.a === args.a && q.b === args.b); return select(r ? { type: 'route', id: r.id } : { type: 'open', ...args }); }
  if (act === 'restart') { intro = true; await post('/api/speed', { speed: 0 }); return modal(); }
  if (act === 'begin') {
    const body = { carrier: $('cr').value };
    if (await post('/api/new', body)) { intro = false; sel = null; seenNews = null; legs.clear(); await post('/api/speed', { speed: 1 }); }
    return;
  }
  const ok = await cmd(act, args);
  if (ok && act === 'open_route') { const r = [...S.routes].reverse().find(q => q.airline === S.me); if (r) select({ type: 'route', id: r.id }); }
  else if (ok) refreshQuote();
});
addEventListener('keydown', e => {
  if (!S || /INPUT|SELECT/.test(e.target.tagName) || !$('modal').hidden) return;
  if (e.code === 'Space') { e.preventDefault(); if (S.speed) lastSpeed = S.speed; post('/api/speed', { speed: S.speed ? 0 : lastSpeed }); }
  else if ('123'.includes(e.key)) post('/api/speed', { speed: +e.key });
  else if (e.key === 'Escape') select(null);
});

addEventListener('resize', resize);
(async () => {
  resize();
  land = await (await fetch('/land.json')).json();
  landPath = new Path2D();
  for (const poly of land) for (const ring of poly) { ring.forEach((p, i) => landPath[i ? 'lineTo' : 'moveTo'](...merc(...p))); landPath.closePath(); }
  const borders = await (await fetch('/borders.json')).json();
  const lines = list => { const p = new Path2D(); for (const l of list) l.forEach((q, i) => p[i ? 'lineTo' : 'moveTo'](...merc(...q))); return p; };
  borderPath = lines(borders.solid); disputedPath = lines(borders.disputed);
  await poll();
  if (S && S.time === 0 && !S.routes.length) { intro = true; modal(); }
  setInterval(poll, 250); setInterval(refreshQuote, 1500);
  requestAnimationFrame(draw);
})();
