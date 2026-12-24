// Draws the map with WebGL: pictures (tiles and planes) and smooth lines, all in one pass over the screen.
// Pen has the few canvas calls the map needs, so code that draws a route works on it as it does on a canvas.
const PIC = [`attribute vec2 p; attribute vec3 t; uniform vec2 s; varying vec3 v; void main() { v = t; gl_Position = vec4(p.x / s.x * 2. - 1., 1. - p.y / s.y * 2., 0, 1); }`,
  `precision mediump float; uniform sampler2D i; varying vec3 v; void main() { gl_FragColor = texture2D(i, v.xy) * v.z; }`];
// A line is a strip of triangles. Each point knows how far it is from the middle and along the line, which gives soft
// edges, round ends and dashes. a: across, along, whole length, half width. h: dash, dash and gap, offset.
const LINE = [`attribute vec2 p; attribute vec4 a; attribute vec3 h; attribute vec4 c; uniform vec2 s; varying vec4 va; varying vec3 vh; varying vec4 vc; void main() { va = a; vh = h; vc = c; gl_Position = vec4(p.x / s.x * 2. - 1., 1. - p.y / s.y * 2., 0, 1); }`,
  `precision highp float; varying vec4 va; varying vec3 vh; varying vec4 vc; void main() {
    float past = max(max(-va.y, va.y - va.z), 0.);
    if (vh.y > 0.) { float m = mod(va.y + vh.z, vh.y); if (m > vh.x) past = max(past, min(m - vh.x, vh.y - m)); }
    gl_FragColor = vc * clamp(va.w + .5 - length(vec2(past, va.x)), 0., 1.);
  }`];
const mixed = new Map();
const channels = h => { let c = mixed.get(h); if (!c) { const f = h.length === 4 ? [...h.slice(1)].map(x => x + x).join('') : h.slice(1); mixed.set(h, c = [0, 2, 4].map(i => parseInt(f.slice(i, i + 2), 16) / 255)); } return c; };
class Pen {
  globalAlpha = 1; lineWidth = 1; strokeStyle = '#000'; lineDashOffset = 0; dash = []; paths = []; spare = new Map(); makes = new Map();
  constructor(cv) {
    const g = this.g = cv.getContext('webgl', { alpha: false, antialias: false, depth: false, stencil: false, powerPreference: 'high-performance' });
    if (!g) { document.body.innerHTML = '<p style="padding:40px">This browser can’t draw the map. Turn on WebGL or hardware acceleration in its settings, then reload.</p>'; throw Error('WebGL is off'); }
    this.cv = cv; cv.addEventListener('webglcontextlost', e => e.preventDefault()); cv.addEventListener('webglcontextrestored', () => location.reload());
    const make = ([vs, fs], parts) => {
      const p = g.createProgram(); [[g.VERTEX_SHADER, vs], [g.FRAGMENT_SHADER, fs]].forEach(([k, src]) => { const s = g.createShader(k); g.shaderSource(s, src); g.compileShader(s); g.attachShader(p, s); });
      let size = 0; const at = parts.map(([n, c], i) => { g.bindAttribLocation(p, i, n); const o = size; size += c; return [i, c, o]; });
      g.linkProgram(p); if (!g.getProgramParameter(p, g.LINK_STATUS)) throw Error(g.getProgramInfoLog(p));
      return { p, at, size, s: g.getUniformLocation(p, 's'), buf: g.createBuffer(), v: new Float32Array(size * 6000), n: 0 };
    };
    this.pics = make(PIC, [['p', 2], ['t', 3]]); this.lines = make(LINE, [['p', 2], ['a', 4], ['h', 3], ['c', 4]]);
    g.enable(g.BLEND); g.blendFunc(g.ONE, g.ONE_MINUS_SRC_ALPHA); g.clearColor(0.3, 0.62, 0.87, 1);
    this.sheet = this.picture(null, 2048, 2048);
    this.clearSheet();
  }
  /** Put an image on the graphics card. Space is reused, since asking for new space can hold up a frame. */
  picture(src, w = src.width, h = src.height) {
    const g = this.g, size = `${w},${h}`, spare = this.spare.get(size) || []; this.spare.set(size, spare); this.flush(); this.bound = null;
    let t = spare.length > 12 ? spare.shift() : null; // the card may still be busy with the latest ones
    const used = !!t; g.bindTexture(g.TEXTURE_2D, t ||= g.createTexture()); g.pixelStorei(g.UNPACK_PREMULTIPLY_ALPHA_WEBGL, true);
    if (!used) {
      if (src) g.texImage2D(g.TEXTURE_2D, 0, g.RGBA, g.RGBA, g.UNSIGNED_BYTE, src); else g.texImage2D(g.TEXTURE_2D, 0, g.RGBA, w, h, 0, g.RGBA, g.UNSIGNED_BYTE, null);
      for (const [k, v] of [[g.TEXTURE_MIN_FILTER, g.LINEAR], [g.TEXTURE_MAG_FILTER, g.LINEAR], [g.TEXTURE_WRAP_S, g.CLAMP_TO_EDGE], [g.TEXTURE_WRAP_T, g.CLAMP_TO_EDGE]]) g.texParameteri(g.TEXTURE_2D, k, v);
    } else if (src) g.texSubImage2D(g.TEXTURE_2D, 0, 0, 0, g.RGBA, g.UNSIGNED_BYTE, src);
    src?.close?.(); return { t, w, h, uses: 1, close() { if (--this.uses) return; if (spare.length < 200) spare.push(t); else g.deleteTexture(t); } };
  }
  /** Use the same picture in one more place. It goes once every place has closed it. */
  share(p) { if (p) p.uses++; return p || null; }
  begin(d) { const g = this.g; this.d = d; g.viewport(0, 0, this.cv.width, this.cv.height); g.clear(g.COLOR_BUFFER_BIT); }
  flush() {
    const b = this.on, g = this.g; this.on = null; if (!b?.n) return;
    g.useProgram(b.p); g.uniform2f(b.s, this.cv.width, this.cv.height); g.bindBuffer(g.ARRAY_BUFFER, b.buf); g.bufferData(g.ARRAY_BUFFER, b.v.subarray(0, b.n * b.size), g.STREAM_DRAW);
    for (let i = 0; i < 4; i++) if (i < b.at.length) { const [k, c, o] = b.at[i]; g.enableVertexAttribArray(k); g.vertexAttribPointer(k, c, g.FLOAT, false, b.size * 4, o * 4); } else g.disableVertexAttribArray(i);
    if (b === this.pics) g.bindTexture(g.TEXTURE_2D, this.bound);
    g.drawArrays(g.TRIANGLES, 0, b.n); b.n = 0;
  }
  /** Room for n more points of one sort. Things are drawn in the order they come. */
  room(b, n) { if (this.on !== b || (b.n + n) * b.size > b.v.length) { this.flush(); this.on = b; } }
  quad(t, ax, ay, bx, by, cx, cy, dx, dy, u0, v0, u1, v1, a) {
    const b = this.pics; if (this.bound !== t) { this.flush(); this.bound = t; } this.room(b, 6);
    const v = b.v; let o = b.n * 5; b.n += 6;
    v[o++] = ax; v[o++] = ay; v[o++] = u0; v[o++] = v0; v[o++] = a; v[o++] = bx; v[o++] = by; v[o++] = u1; v[o++] = v0; v[o++] = a; v[o++] = cx; v[o++] = cy; v[o++] = u1; v[o++] = v1; v[o++] = a;
    v[o++] = ax; v[o++] = ay; v[o++] = u0; v[o++] = v0; v[o++] = a; v[o++] = cx; v[o++] = cy; v[o++] = u1; v[o++] = v1; v[o++] = a; v[o++] = dx; v[o++] = dy; v[o++] = u0; v[o++] = v1; v[o++] = a;
  }
  drawImage(p, x, y, w, h) { const d = this.d, l = x * d, t = y * d, r = l + w * d, b = t + h * d; this.quad(p.t, l, t, r, t, r, b, l, b, 0, 0, 1, 1, 1); }
  clearSheet() { this.flush(); this.spots = new Map(); this.sx = this.sy = this.sh = 0; }
  /** Find room on the sheet for a small picture and draw it, with its function in `makes`. */
  place(key) {
    const c = this.makes.get(key)(), n = c.width; if (this.sx + n > 2048) { this.sx = 0; this.sy += this.sh + 1; this.sh = 0; } if (this.sy + n > 2048) this.clearSheet();
    const s = { x: this.sx, y: this.sy, n }; this.spots.set(key, s); this.sx += n + 1; this.sh = Math.max(this.sh, n); return [c, s];
  }
  use() { const g = this.g; this.flush(); this.bound = null; g.bindTexture(g.TEXTURE_2D, this.sheet.t); g.pixelStorei(g.UNPACK_PREMULTIPLY_ALPHA_WEBGL, true); return g; }
  /** Put many small pictures on an empty sheet and send it over in one go. */
  stock(keys) {
    this.clearSheet(); const all = Object.assign(document.createElement('canvas'), { width: 2048, height: 2048 }), d = all.getContext('2d', { willReadFrequently: true });
    for (const k of new Set(keys)) { const [c, s] = this.place(k); d.drawImage(c, s.x, s.y); }
    const g = this.use(); g.texImage2D(g.TEXTURE_2D, 0, g.RGBA, g.RGBA, g.UNSIGNED_BYTE, all);
  }
  /** Add one. */
  add(key) { const [c, s] = this.place(key), g = this.use(); g.texSubImage2D(g.TEXTURE_2D, 0, s.x, s.y, g.RGBA, g.UNSIGNED_BYTE, c); return s; }
  /** Stamp a small picture at (x, y), turned to face (cos, sin) and scaled by how long that is. */
  stamp(key, x, y, cos, sin) {
    const s = this.spots.get(key) || this.add(key), d = this.d, h = s.n / 2, a = cos * h, b = sin * h, X = x * d, Y = y * d;
    this.quad(this.sheet.t, X - a + b, Y - b - a, X + a + b, Y + b - a, X + a - b, Y + b + a, X - a - b, Y - b + a, s.x / 2048, s.y / 2048, (s.x + s.n) / 2048, (s.y + s.n) / 2048, this.globalAlpha);
  }
  setLineDash(d) { this.dash = d; }
  beginPath() { this.paths = []; }
  moveTo(x, y) { this.paths.push([[x, y]]); }
  lineTo(x, y) { this.paths.at(-1).push([x, y]); }
  quadraticCurveTo(bx, by, cx, cy) { const p = this.paths.at(-1), [ax, ay] = p.at(-1), n = Math.max(8, Math.min(48, Math.ceil(Math.hypot(cx - ax, cy - ay) / 40))); for (let i = 1; i <= n; i++) { const t = i / n, u = 1 - t; p.push([u * u * ax + 2 * t * u * bx + t * t * cx, u * u * ay + 2 * t * u * by + t * t * cy]); } }
  arc(x, y, r) { const p = Array.from({ length: 49 }, (_, i) => [x + r * Math.cos(i * Math.PI / 24), y + r * Math.sin(i * Math.PI / 24)]); p.round = true; this.paths.push(p); }
  stroke() {
    const d = this.d, hw = this.lineWidth * d / 2, out = hw + 1, [on = 0, gap = 0] = this.dash, A = this.globalAlpha, [r, g, bl] = channels(this.strokeStyle), b = this.lines, v = b.v;
    const dash = on * d, cycle = (on + gap) * d, shift = this.lineDashOffset * d;
    for (const p of this.paths) {
      const n = p.length; if (n < 2) continue;
      let all = 0; for (let i = 1; i < n; i++) all += Math.hypot(p[i][0] - p[i - 1][0], p[i][1] - p[i - 1][1]) * d;
      if (!all) continue;
      this.room(b, 6 * (n - 1)); let o = b.n * 13, s = 0, ex, ey, ea, eb, es; b.n += 6 * (n - 1);
      const put = (x, y, side, along) => { v[o] = x; v[o + 1] = y; v[o + 2] = side; v[o + 3] = along; v[o + 4] = all; v[o + 5] = hw; v[o + 6] = dash; v[o + 7] = cycle; v[o + 8] = shift; v[o + 9] = r * A; v[o + 10] = g * A; v[o + 11] = bl * A; v[o + 12] = A; o += 13; };
      for (let i = 0; i < n; i++) {
        const q = p[i], e = p[i + 1] || (p.round ? p[1] : q), f = p[i - 1] || (p.round ? p[n - 2] : q), l = Math.hypot(e[0] - f[0], e[1] - f[1]) || 1, c = (e[0] - f[0]) / l, k = (e[1] - f[1]) / l;
        if (i) s += Math.hypot(q[0] - p[i - 1][0], q[1] - p[i - 1][1]) * d;
        const more = p.round ? 0 : i === 0 ? -out : i === n - 1 ? out : 0, x = q[0] * d + c * more, y = q[1] * d + k * more, a = -k * out, h = c * out, t = s + more;
        if (i) { put(ex - ea, ey - eb, -out, es); put(ex + ea, ey + eb, out, es); put(x - a, y - h, -out, t); put(x - a, y - h, -out, t); put(ex + ea, ey + eb, out, es); put(x + a, y + h, out, t); }
        ex = x; ey = y; ea = a; eb = h; es = t;
      }
    }
  }
}
