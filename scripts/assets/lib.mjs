export const FONT = "Inter, 'Segoe UI', Roboto, 'Helvetica Neue', Arial, sans-serif";
export const MONO = "'Cascadia Mono', Consolas, 'DejaVu Sans Mono', monospace";

export const PALETTE = {
  light: {
    bg: "#FBFAF4",
    bgEnd: "#E9F1DA",
    ink: "#14201A",
    muted: "#47564C",
    primary: "#1F6B35",
    pear: "#C9DA4A",
    pearEnd: "#5FA83A",
    leaf: "#1F6B35",
    shelf: "#E8912D",
  },
  dark: {
    bg: "#0E1512",
    bgEnd: "#18291E",
    ink: "#EEF3EA",
    muted: "#A9B8AC",
    primary: "#8FD18A",
    pear: "#DDEB7A",
    pearEnd: "#6CC25A",
    leaf: "#3E9B4F",
    shelf: "#F2B35A",
  },
  panel: {
    surface: "#14211A",
    surface2: "#1B2D23",
    border: "#2C4436",
    text: "#EEF3EA",
    muted: "#A9B8AC",
    lime: "#B7DC5A",
    amber: "#F2B35A",
    green: "#58B863",
  },
};

export function esc(text) {
  return String(text).replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;");
}

export function svgDoc({ width, height, title, desc, defs = "", body, viewBox }) {
  const box = viewBox ?? `0 0 ${width} ${height}`;
  return `<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" width="${width}" height="${height}" viewBox="${box}" role="img" aria-labelledby="t d">
<title id="t">${esc(title)}</title>
<desc id="d">${esc(desc ?? title)}</desc>
${defs ? `<defs>\n${defs}\n</defs>\n` : ""}${body}
</svg>
`;
}

export function text(x, y, content, { size = 14, weight = 400, fill = "#fff", anchor = "start", family = FONT, opacity, spacing } = {}) {
  const extra = `${opacity !== undefined ? ` opacity="${opacity}"` : ""}${spacing !== undefined ? ` letter-spacing="${spacing}"` : ""}`;
  return `<text x="${x}" y="${y}" font-family="${family}" font-size="${size}" font-weight="${weight}" fill="${fill}" text-anchor="${anchor}"${extra}>${esc(content)}</text>`;
}

export function linearGradient(id, stops, { x1 = 0, y1 = 0, x2 = 0, y2 = 1 } = {}) {
  const items = stops.map(([offset, color, opacity]) => `<stop offset="${offset}" stop-color="${color}"${opacity !== undefined ? ` stop-opacity="${opacity}"` : ""}/>`).join("");
  return `<linearGradient id="${id}" x1="${x1}" y1="${y1}" x2="${x2}" y2="${y2}">${items}</linearGradient>`;
}

const PEAR_BODY =
  "M304 156 C313 192 338.2 238.1 359.4 288.9 A112 112 0 1 1 152.6 288.9 C173.8 238.1 199 192 208 156 A52 52 0 0 1 304 156 Z";

export const SYMBOL_BOX = { width: 512, height: 512 };

export function symbolDefs(prefix, theme) {
  const t = PALETTE[theme];
  return [
    linearGradient(`${prefix}-pear`, [[0, t.pear], [1, t.pearEnd]]),
    linearGradient(`${prefix}-leaf`, [[0, t.leaf], [1, t.leaf]]),
  ].join("\n");
}

export function symbolShapes(prefix, theme) {
  const t = PALETTE[theme];
  return [
    `<rect x="136" y="452" width="240" height="20" rx="10" fill="${t.shelf}"/>`,
    `<path d="${PEAR_BODY}" fill="url(#${prefix}-pear)"/>`,
    `<path d="M174 326 C174 280 190 246 218 224" fill="none" stroke="#fff" stroke-opacity="0.38" stroke-width="16" stroke-linecap="round"/>`,
    `<path d="M256 128 C256 108 260 92 270 78" fill="none" stroke="${t.leaf}" stroke-width="14" stroke-linecap="round"/>`,
    `<path d="M264 94 C246 54 200 46 168 62 C176 106 224 124 264 94 Z" fill="${t.leaf}"/>`,
    `<path d="M258 98 C232 84 208 78 188 74" fill="none" stroke="${t.pear}" stroke-opacity="0.55" stroke-width="5" stroke-linecap="round"/>`,
  ].join("\n");
}

export function symbolMono(color) {
  return [
    `<rect x="136" y="452" width="240" height="20" rx="10" fill="${color}"/>`,
    `<path d="${PEAR_BODY}" fill="${color}"/>`,
    `<path d="M256 128 C256 108 260 92 270 78" fill="none" stroke="${color}" stroke-width="14" stroke-linecap="round"/>`,
    `<path d="M264 94 C246 54 200 46 168 62 C176 106 224 124 264 94 Z" fill="${color}"/>`,
  ].join("\n");
}

export const WORDMARK_BOX = { width: 373, height: 100 };

export function wordmark(color, strokeWidth = 14) {
  const paths = [
    "M7 7 V93",
    "M7 7 H32 A24 24 0 0 1 32 55 H7",
    "M108 37 A28 28 0 1 1 108 93 A28 28 0 1 1 108 37",
    "M160 37 V93",
    "M160 56 A19 19 0 0 1 198 56 V93",
    "M198 56 A19 19 0 0 1 236 56 V93",
    "M288 37 A28 28 0 1 1 288 93 A28 28 0 1 1 288 37",
    "M316 37 V93",
    "M340 37 V93",
    "M340 62 C340 46 350 37 366 37",
  ];
  const d = paths.join(" ");
  return `<path d="${d}" fill="none" stroke="${color}" stroke-width="${strokeWidth}" stroke-linecap="round" stroke-linejoin="round"/>`;
}

const ICON_GRADIENTS = {
  files: ["#F5BE6A", "#E8912D"],
  web: ["#5DB0EA", "#2D6FB8"],
  terminal: ["#33463C", "#101814"],
  notes: ["#F7E27A", "#E3B72F"],
  photos: ["#9AD98F", "#2E8B4A"],
  music: ["#EE7B9A", "#B53A63"],
  settings: ["#A9B5AE", "#5C6B63"],
  pomar: ["#2B7A45", "#0F2E1E"],
};

export function iconDefs(prefix, kinds) {
  return kinds.map((kind) => linearGradient(`${prefix}-ic-${kind}`, [[0, ICON_GRADIENTS[kind][0]], [1, ICON_GRADIENTS[kind][1]]])).join("\n");
}

const ICON_GLYPHS = {
  files: `<path d="M20 36 H42 L48 44 H80 V74 H20 Z" fill="#fff" fill-opacity="0.95"/><path d="M20 48 H80 V74 H20 Z" fill="#fff"/>`,
  web: `<circle cx="50" cy="50" r="26" fill="none" stroke="#fff" stroke-width="5"/><ellipse cx="50" cy="50" rx="11" ry="26" fill="none" stroke="#fff" stroke-width="4"/><path d="M24 50 H76 M30 36 H70 M30 64 H70" stroke="#fff" stroke-width="4" fill="none"/>`,
  terminal: `<path d="M26 34 L46 50 L26 66" fill="none" stroke="#B7DC5A" stroke-width="8" stroke-linecap="round" stroke-linejoin="round"/><path d="M54 70 H76" stroke="#fff" stroke-width="8" stroke-linecap="round"/>`,
  notes: `<rect x="24" y="22" width="52" height="56" rx="8" fill="#fff" fill-opacity="0.92"/><path d="M34 40 H66 M34 52 H66 M34 64 H54" stroke="#B88A12" stroke-width="5" stroke-linecap="round"/>`,
  photos: `<rect x="20" y="24" width="60" height="52" rx="9" fill="#fff" fill-opacity="0.95"/><circle cx="38" cy="40" r="7" fill="#E8912D"/><path d="M20 68 L40 50 L54 62 L64 54 L80 68 V70 A6 6 0 0 1 74 76 H26 A6 6 0 0 1 20 70 Z" fill="#2E8B4A"/>`,
  music: `<path d="M44 66 V30 L74 24 V60" fill="none" stroke="#fff" stroke-width="6" stroke-linecap="round" stroke-linejoin="round"/><circle cx="38" cy="68" r="9" fill="#fff"/><circle cx="68" cy="62" r="9" fill="#fff"/>`,
  settings: `<path d="M26 36 H74 M26 50 H74 M26 64 H74" stroke="#fff" stroke-width="5" stroke-linecap="round"/><circle cx="40" cy="36" r="7" fill="#fff"/><circle cx="62" cy="50" r="7" fill="#fff"/><circle cx="46" cy="64" r="7" fill="#fff"/>`,
  pomar: `<path d="M50 26 C60 38 72 48 72 61 A22 22 0 0 1 28 61 C28 48 40 38 50 26 Z" fill="#B7DC5A"/><path d="M50 26 C48 18 52 12 58 10 C58 20 56 24 50 26 Z" fill="#58B863"/>`,
};

export const ICON_KINDS = Object.keys(ICON_GLYPHS);

export function dockIcon(prefix, kind, size, { shadow = true } = {}) {
  const k = size / 100;
  const shade = shadow ? `<rect x="3" y="6" width="94" height="94" rx="22" fill="#000" fill-opacity="0.28"/>` : "";
  return `<g transform="translate(${-size / 2} ${-size}) scale(${k})">${shade}<rect x="0" y="0" width="100" height="100" rx="23" fill="url(#${prefix}-ic-${kind})"/><rect x="0.75" y="0.75" width="98.5" height="98.5" rx="22.4" fill="none" stroke="#fff" stroke-opacity="0.28" stroke-width="1.5"/>${ICON_GLYPHS[kind]}</g>`;
}

export function magnification(distance, { radius = 130, maxScale = 1.5 } = {}) {
  const d = Math.min(Math.abs(distance) / radius, 1);
  const falloff = (Math.cos(d * Math.PI) + 1) / 2;
  return 1 + (maxScale - 1) * falloff;
}

export function animatedDock({ prefix, kinds, size, gap, centerX, baseY, travel, duration, maxScale = 1.5, radius = 130, withCursor = true, samples = 40, cursorColor = "#fff" }) {
  const count = kinds.length;
  const pitch = size + gap;
  const totalWidth = count * size + (count - 1) * gap;
  const startX = centerX - totalWidth / 2 + size / 2;
  const cursorStart = startX - travel;
  const cursorEnd = startX + (count - 1) * pitch + travel;
  const cursorAt = (u) => cursorStart + (cursorEnd - cursorStart) * (0.5 - 0.5 * Math.cos(u * 2 * Math.PI));
  const times = Array.from({ length: samples + 1 }, (_, i) => i / samples);
  const keyTimes = times.map((u) => u.toFixed(4)).join(";");
  let out = "";
  kinds.forEach((kind, index) => {
    const x = startX + index * pitch;
    const values = times.map((u) => {
      const s = magnification(cursorAt(u) - x, { radius, maxScale });
      return `${s.toFixed(3)} ${s.toFixed(3)}`;
    }).join(";");
    out += `<g transform="translate(${x.toFixed(1)} ${baseY})"><g><animateTransform attributeName="transform" type="scale" values="${values}" keyTimes="${keyTimes}" dur="${duration}s" repeatCount="indefinite"/>${dockIcon(prefix, kind, size)}</g></g>\n`;
  });
  if (withCursor) {
    const values = times.map((u) => `${cursorAt(u).toFixed(1)} ${baseY - size * 0.35}`).join(";");
    out += `<g><animateTransform attributeName="transform" type="translate" values="${values}" keyTimes="${keyTimes}" dur="${duration}s" repeatCount="indefinite"/><path d="M0 0 L0 22 L5.5 17.5 L9.2 25.5 L12.6 24 L9 16.2 L16 16 Z" fill="${cursorColor}" stroke="#101814" stroke-width="1.6" stroke-linejoin="round"/></g>\n`;
  }
  return out;
}

export function staticDock({ prefix, kinds, size, gap, centerX, baseY, activeIndex = -1, maxScale = 1.5, radius = 130, dots = [] }) {
  const count = kinds.length;
  const pitch = size + gap;
  const totalWidth = count * size + (count - 1) * gap;
  const startX = centerX - totalWidth / 2 + size / 2;
  let out = "";
  kinds.forEach((kind, index) => {
    const x = startX + index * pitch;
    const s = activeIndex >= 0 ? magnification((index - activeIndex) * pitch, { radius, maxScale }) : 1;
    out += `<g transform="translate(${x.toFixed(1)} ${baseY}) scale(${s.toFixed(3)})">${dockIcon(prefix, kind, size)}</g>\n`;
    if (dots.includes(index)) {
      out += `<circle cx="${x.toFixed(1)}" cy="${baseY + 11}" r="2.6" fill="#fff" fill-opacity="0.9"/>\n`;
    }
  });
  return out;
}
