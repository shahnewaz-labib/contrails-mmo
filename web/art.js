'use strict';
// Everything drawn as SVG: icons, tail fins, aircraft side views, card scenes.
const ICONS = {
  coin: '<circle cx="12" cy="12" r="9"/><path d="M15 8.6c-.8-1-5.6-1.5-5.6 1.2 0 2.6 5.8 1.7 5.8 4.5 0 2.7-5.2 2.3-6.2 1M12 6v12"/>',
  trend: '<path d="M3 17l6-6 4 4 8-9M15 6h6v6"/>',
  trophy: '<path d="M7 4h10v5a5 5 0 0 1-10 0zM7 6H4c0 3 1 5 3.5 5M17 6h3c0 3-1 5-3.5 5M12 14v4M8 20h8"/>',
  drop: '<path d="M12 3c4 5 6 8 6 11a6 6 0 0 1-12 0c0-3 2-6 6-11z"/>',
  bulb: '<path d="M9 18h6M10 21h4M12 3a6 6 0 0 1 3.5 10.900c-.5.4-.5 1-.5 1.600H9c0-.6 0-1.2-.5-1.600A6 6 0 0 1 12 3z"/>',
  globe: '<circle cx="12" cy="12" r="9"/><path d="M3 12h18M12 3c5 5.5 5 12.5 0 18M12 3c-5 5.5-5 12.5 0 18"/>',
  plane: '<path d="M21 12c0-1-1-1.5-2-1.500h-4.500L9 3.500H7l2.5 7H5.500L4 8.500H2.500l1 3.5-1 3.500H4l1.5-2h4L7 20.500h2l5.5-7H19c1 0 2-.5 2-1.500z"/>',
  flame: '<path d="M12 3c1 4 5 5.5 5 10.500a5 5 0 0 1-10 0c0-2 1-3 2-4 .3 1.5 1 2 1.7 2C11.5 9 10.5 6 12 3z"/>',
  torn: '<path d="M6 3h12v7l-3 1.5 2 2-3 1 1 2.5-4-1.500M6 3v18h6l1-3"/>',
  link: '<path d="M10 14a4 4 0 0 0 6 0l3-3a4 4 0 0 0-6-6l-1 1M14 10a4 4 0 0 0-6 0l-3 3a4 4 0 0 0 6 6l1-1"/>',
  alert: '<path d="M12 4l9 16H3zM12 10v4M12 17v.5"/>',
  capitol: '<path d="M4 20h16M5 10h14L12 4zM7 10v7M12 10v7M17 10v7"/>',
  gavel: '<path d="M4 20h9M13 5l6 6M11 7l6 6M15 9l-9 8"/>',
  chat: '<path d="M4 5h16v11H11l-5 4v-4H4z"/>',
  star: '<path d="M12 3l2.7 5.8 6.3.7-4.7 4.2 1.3 6.3-5.6-3.200L6.4 20l1.3-6.300L3 9.500l6.3-.7z"/>',
  wrench: '<path d="M14 6a4.5 4.5 0 0 1 6-1l-3 3 1 2 2 1 3-3M14 6a4.5 4.5 0 0 0 .5 5L5 20l-2-2 9-9.500a4.5 4.5 0 0 0 2-2.500z"/>',
  crowd: '<circle cx="8" cy="8" r="3"/><circle cx="17" cy="9" r="2.5"/><path d="M2.5 19c0-4 2-6 5.5-6s5.5 2 5.5 6M15 13.500c4-.6 6.5 1.5 6.5 5.5"/>',
  tie: '<circle cx="12" cy="7" r="3.5"/><path d="M5 20c0-5 3-7 7-7s7 2 7 7M12 13l-1.5 2 1.5 5 1.5-5z"/>',
  mail: '<path d="M3 6h18v12H3zM3 7l9 7 9-7"/>',
  video: '<rect x="3" y="6" width="12" height="12" rx="2"/><path d="M15 11l6-3.500v9L15 13z"/>',
  person: '<circle cx="12" cy="8" r="4"/><path d="M4 21c0-5 3-7.5 8-7.500s8 2.5 8 7.5"/>',
};
const icon = (name, cls = '') => `<svg class="ico ${cls}" viewBox="0 0 24 24" aria-hidden="true">${ICONS[name] || ICONS.star}</svg>`;
const NEWS_ICON = { world: 'globe', route: 'plane', war: 'flame', betrayal: 'torn', deal: 'link', incident: 'alert', politics: 'capitol', auction: 'gavel', card: 'star', talk: 'chat' };

/** A tail fin in the airline's colour with its two-letter code. */
const tail = (a, size = 34) => `<svg class="tail" width="${size}" height="${size}" viewBox="0 0 40 40" aria-hidden="true">
  <path d="M3 36 21 6q2-3 5.5-3H34q3 0 2.6 3L33 36z" fill="${a.color}"/><path d="M8.5 27 34.5 21 33.5 30 5.5 32z" fill="#fff" opacity=".22"/>
  <text x="22.5" y="25.5" text-anchor="middle" font-size="12.5" font-weight="800" fill="#fff" font-family="system-ui,sans-serif">${a.code}</text></svg>`;

const SHAPES = { atr72: [80, 5, 0], e195: [96, 5.2, 1], b38m: [102, 5.8, 1], a320: [100, 6, 1], a321: [116, 6, 1], a339: [134, 7.5, 1], b789: [132, 7.5, 1], b77w: [146, 8, 1], a388: [142, 11, 2] };
/** Side view of an aircraft, nose to the right. */
function sideview(kind, color, width = 132) {
  const [L, H, engines] = SHAPES[kind], x = (160 - L) / 2 + 2, y = 27, X = f => (x + L * f).toFixed(1), Y = f => (y + H * f).toFixed(1);
  const engine = f => `<rect x="${X(f)}" y="${Y(0.95)}" width="${(L * 0.095).toFixed(1)}" height="${(H * 0.85).toFixed(1)}" rx="${(H * 0.4).toFixed(1)}" fill="${color}" stroke="#4b6472" stroke-width=".7"/>`;
  const row = (f, a, b) => `<path d="M${X(a)} ${Y(f)}H${X(b)}" stroke="#3f6073" stroke-width="1.5" stroke-dasharray="1.5 2.2"/>`;
  return `<svg class="side" width="${width}" height="${width * 0.31}" viewBox="0 0 160 50" aria-hidden="true">
    <path d="M${X(0.02)} ${Y(-0.5)}L${X(-0.035)} ${(y - H - 15).toFixed(1)}H${X(0.045)}L${X(0.2)} ${Y(-0.9)}z" fill="${color}"/>
    <path d="M${X(0)} ${Y(-0.5)}Q${X(0.12)} ${Y(-1)} ${X(0.28)} ${Y(-1)}H${X(0.86)}Q${X(1)} ${Y(-0.7)} ${X(1)} ${Y(0.2)}Q${X(0.97)} ${Y(1)} ${X(0.82)} ${Y(1)}H${X(0.34)}Q${X(0.14)} ${Y(0.75)} ${X(0)} ${Y(-0.25)}z" fill="#fff" stroke="#4b6472" stroke-width=".9"/>
    <path d="M${X(0.13)} ${Y(0.62)}Q${X(0.2)} ${Y(0.98)} ${X(0.34)} ${Y(1)}H${X(0.82)}Q${X(0.95)} ${Y(0.98)} ${X(0.985)} ${Y(0.55)}z" fill="${color}" opacity=".85"/>
    ${row(kind === 'a388' ? 0.1 : -0.2, 0.2, 0.88)}${kind === 'a388' ? row(-0.5, 0.24, 0.84) : ''}
    <path d="M${X(0.925)} ${Y(-0.55)}L${X(0.965)} ${Y(-0.25)}H${X(0.915)}z" fill="#33505f"/>
    ${engines ? `<path d="M${X(0.6)} ${Y(0.35)}L${X(0.37)} ${Y(1.7)}H${X(0.31)}L${X(0.42)} ${Y(0.35)}z" fill="#c3d0d7" stroke="#4b6472" stroke-width=".7"/>${engine(0.52)}${engines > 1 ? engine(0.38) : ''}`
      : `<path d="M${X(0.36)} ${Y(-1)}H${X(0.62)}L${X(0.6)} ${Y(-1.350)}H${X(0.4)}z" fill="#c3d0d7" stroke="#4b6472" stroke-width=".7"/><rect x="${X(0.44)}" y="${Y(-1.2)}" width="20" height="4.5" rx="2" fill="${color}"/><path d="M${X(0.7)} ${Y(-2.5)}V${Y(0.9)}" stroke="#4b6472" stroke-width="1.3"/>`}
  </svg>`;
}

const SCENES = [['wrench', '#b4540a', '#f0a04b'], ['crowd', '#8a1f3d', '#e0708a'], ['tie', '#374a7a', '#8fa5dd'], ['mail', '#5b4520', '#c9a45c'], ['drop', '#1f5b52', '#5fc0a8'], ['globe', '#1c5a86', '#6cb6e4'], ['video', '#5f2c70', '#c07fd6'], ['capitol', '#7a5a12', '#e3bd55']];
/** Banner art for a dilemma card. */
const scene = id => {
  const [name, dark, light] = SCENES[id] || SCENES[0];
  return `<div class="scene" style="background:linear-gradient(120deg,${dark},${light})"><svg viewBox="0 0 400 110" preserveAspectRatio="xMidYMid slice" aria-hidden="true">
    <g fill="#fff" opacity=".13"><circle cx="330" cy="20" r="80"/><circle cx="330" cy="20" r="50"/><path d="M0 95q50-26 100 0t100 0 100 0 100 0v30H0z"/></g></svg>${icon(name)}</div>`;
};
