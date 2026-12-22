import { svgDoc, text, linearGradient, PALETTE, FONT, MONO, symbolDefs, symbolShapes, iconDefs, animatedDock, staticDock, dockIcon, ICON_KINDS } from "./lib.mjs";

const P = PALETTE.panel;

function lines(x, y, items, options, lineHeight = 20) {
  return items.map((line, index) => text(x, y + index * lineHeight, line, options)).join("\n");
}

export function dividerSvg() {
  const defs = [
    linearGradient("l", [[0, "#58B863", 0], [1, "#58B863", 0.7]], { x1: 0, y1: 0, x2: 1, y2: 0 }),
    linearGradient("r", [[0, "#58B863", 0.7], [1, "#58B863", 0]], { x1: 0, y1: 0, x2: 1, y2: 0 }),
    symbolDefs("d", "light"),
  ].join("\n");
  const body = `<rect x="40" y="13" width="520" height="2" rx="1" fill="url(#l)"/>
<rect x="640" y="13" width="520" height="2" rx="1" fill="url(#r)"/>
<g transform="translate(588 2) scale(0.046)">${symbolShapes("d", "light")}</g>`;
  return svgDoc({ width: 1200, height: 28, title: "Divider", desc: "Section divider with the Pomar pear", defs, body });
}

export function dividerDockSvg() {
  const defs = [
    linearGradient("l", [[0, "#58B863", 0], [1, "#58B863", 0.7]], { x1: 0, y1: 0, x2: 1, y2: 0 }),
    linearGradient("r", [[0, "#58B863", 0.7], [1, "#58B863", 0]], { x1: 0, y1: 0, x2: 1, y2: 0 }),
  ].join("\n");
  const sizes = [5, 7, 10, 14, 10, 7, 5];
  const gap = 12;
  const total = sizes.reduce((sum, s) => sum + s, 0) + gap * (sizes.length - 1);
  let x = 600 - total / 2;
  const colors = ["#58B863", "#7DBA3A", "#B7DC5A", "#F2B35A", "#B7DC5A", "#7DBA3A", "#58B863"];
  let dots = "";
  sizes.forEach((size, index) => {
    dots += `<rect x="${x.toFixed(1)}" y="${(14 - size / 2).toFixed(1)}" width="${size}" height="${size}" rx="${(size * 0.3).toFixed(1)}" fill="${colors[index]}"/>`;
    x += size + gap;
  });
  const body = `<rect x="40" y="13" width="470" height="2" rx="1" fill="url(#l)"/>
<rect x="690" y="13" width="470" height="2" rx="1" fill="url(#r)"/>
${dots}`;
  return svgDoc({ width: 1200, height: 28, title: "Divider", desc: "Section divider shaped like a magnified dock", defs, body });
}

export function badgeSvg({ label, value, valueFill, valueText = "#10241A", glyph }) {
  const charWidth = 7.1;
  const labelWidth = Math.round(label.length * charWidth + 40);
  const valueWidth = Math.round(value.length * charWidth + 24);
  const width = labelWidth + valueWidth;
  const body = `<clipPath id="c"><rect width="${width}" height="28" rx="8"/></clipPath>
<g clip-path="url(#c)">
<rect width="${labelWidth}" height="28" fill="${P.surface}"/>
<rect x="${labelWidth}" width="${valueWidth}" height="28" fill="${valueFill}"/>
</g>
<rect x="0.5" y="0.5" width="${width - 1}" height="27" rx="7.5" fill="none" stroke="${P.border}"/>
<g transform="translate(10 6)" fill="none" stroke="${valueFill}" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round">${glyph}</g>
${text(32, 18.5, label, { size: 12, weight: 600, fill: P.text })}
${text(labelWidth + valueWidth / 2, 18.5, value, { size: 12, weight: 700, fill: valueText, anchor: "middle" })}`;
  return svgDoc({ width, height: 28, title: `${label}: ${value}`, body });
}

const GLYPHS = {
  license: `<path d="M8 1.5 V14.5 M3 4.5 H13 M3 4.5 L1.2 9.5 H4.8 Z M13 4.5 L11.2 9.5 H14.8 Z M5.5 14.5 H10.5"/>`,
  platform: `<rect x="1.5" y="2" width="13" height="9" rx="1.5"/><path d="M5.5 14 H10.5 M8 11 V14"/>`,
  rust: `<circle cx="8" cy="8" r="4"/><path d="M8 1.2 V3.6 M8 12.4 V14.8 M1.2 8 H3.6 M12.4 8 H14.8 M3.2 3.2 L4.9 4.9 M11.1 11.1 L12.8 12.8 M3.2 12.8 L4.9 11.1 M11.1 4.9 L12.8 3.2"/>`,
  status: `<path d="M8 2 L14 13 H2 Z"/><path d="M8 6.5 V9.5 M8 11.2 V11.4"/>`,
};

export const BADGES = {
  license: { label: "license", value: "Apache-2.0", valueFill: P.lime, glyph: GLYPHS.license },
  platform: { label: "platform", value: "Windows 11", valueFill: "#7DC4F0", glyph: GLYPHS.platform },
  rust: { label: "built with", value: "Rust", valueFill: P.amber, glyph: GLYPHS.rust },
  status: { label: "status", value: "alpha", valueFill: "#F08A6A", glyph: GLYPHS.status },
};

const CARD_W = 400;
const CARD_H = 252;

function chip(label, available) {
  const width = Math.round(label.length * 6.8 + 22);
  const fill = available ? P.lime : "none";
  const stroke = available ? "none" : P.amber;
  const color = available ? "#10241A" : P.amber;
  return `<g transform="translate(${CARD_W - 24 - width} 150)"><rect width="${width}" height="22" rx="11" fill="${fill}" stroke="${stroke}" stroke-width="1.4"/>${text(width / 2, 15, label, { size: 11, weight: 700, fill: color, anchor: "middle", spacing: 0.3 })}</g>`;
}

function tile(prefix, kind, x, y, size) {
  return `<g transform="translate(${x} ${y + size})">${dockIcon(prefix, kind, size, { shadow: false })}</g>`;
}

const ILLUSTRATIONS = {
  dock: (prefix) => {
    const kinds = ["files", "web", "terminal", "notes", "photos", "settings"];
    return `<rect x="46" y="60" width="268" height="42" rx="15" fill="#fff" fill-opacity="0.09" stroke="#fff" stroke-opacity="0.18"/>
${staticDock({ prefix, kinds, size: 30, gap: 10, centerX: 180, baseY: 94, activeIndex: 2, maxScale: 1.5, radius: 90, dots: [0, 3] })}`;
  },
  config: () => `<g font-family="${MONO}" font-size="12">
<text x="60" y="30" fill="${P.muted}">{</text>
<text x="76" y="48" fill="#7DC4F0">"icon_size"<tspan fill="${P.muted}">: </tspan><tspan fill="${P.lime}">48</tspan><tspan fill="${P.muted}">,</tspan></text>
<text x="76" y="66" fill="#7DC4F0">"max_scale"<tspan fill="${P.muted}">: </tspan><tspan fill="${P.lime}">1.5</tspan><tspan fill="${P.muted}">,</tspan></text>
<text x="76" y="84" fill="#7DC4F0">"auto_hide"<tspan fill="${P.muted}">: </tspan><tspan fill="${P.amber}">false</tspan></text>
<text x="60" y="102" fill="${P.muted}">}</text>
</g>
<g transform="translate(270 46)" fill="none" stroke="${P.lime}" stroke-width="3" stroke-linecap="round" stroke-linejoin="round"><path d="M0 22 A18 18 0 0 1 30 8"/><path d="M26 0 L31 8 L22 11"/><path d="M36 22 A18 18 0 0 1 6 36"/><path d="M10 44 L5 36 L14 33"/></g>`,
  menubar: (prefix) => `<rect x="14" y="14" width="332" height="22" rx="6" fill="#fff" fill-opacity="0.12"/>
<g transform="translate(22 17) scale(0.032)">${symbolShapes(prefix, "dark")}</g>
<rect x="46" y="22" width="34" height="6" rx="3" fill="#fff" fill-opacity="0.6"/>
<rect x="90" y="22" width="22" height="6" rx="3" fill="#fff" fill-opacity="0.3"/>
<rect x="122" y="22" width="26" height="6" rx="3" fill="#fff" fill-opacity="0.3"/>
<circle cx="268" cy="25" r="3.4" fill="#fff" fill-opacity="0.6"/>
<rect x="276" y="21" width="14" height="8" rx="2" fill="none" stroke="#fff" stroke-opacity="0.6"/>
${text(330, 29, "12:30", { size: 10.5, weight: 600, fill: "#fff", anchor: "end", opacity: 0.85 })}
<rect x="70" y="52" width="220" height="48" rx="10" fill="#fff" fill-opacity="0.06" stroke="#fff" stroke-opacity="0.12"/>
<rect x="84" y="66" width="120" height="6" rx="3" fill="#fff" fill-opacity="0.2"/>
<rect x="84" y="80" width="170" height="6" rx="3" fill="#fff" fill-opacity="0.12"/>`,
  launcher: (prefix) => `<rect x="60" y="12" width="240" height="38" rx="13" fill="#fff" fill-opacity="0.13" stroke="#fff" stroke-opacity="0.24"/>
<circle cx="82" cy="30" r="6" fill="none" stroke="#fff" stroke-opacity="0.75" stroke-width="2"/><path d="M87 35 L92 40" stroke="#fff" stroke-opacity="0.75" stroke-width="2" stroke-linecap="round"/>
${text(104, 35, "pomar", { size: 15, weight: 500, fill: "#fff" })}
<rect x="60" y="56" width="240" height="44" rx="11" fill="#fff" fill-opacity="0.07"/>
${tile(prefix, "files", 70, 62, 14)}${tile(prefix, "terminal", 70, 80, 14)}
<rect x="94" y="66" width="90" height="6" rx="3" fill="#fff" fill-opacity="0.5"/><rect x="94" y="84" width="130" height="6" rx="3" fill="#fff" fill-opacity="0.28"/>
${text(288, 92, "= 42", { size: 11, weight: 600, fill: P.lime, anchor: "end", family: MONO })}`,
  overview: () => {
    const windows = [[44, 14, false], [188, 14, true], [44, 58, false], [188, 58, false]];
    return windows.map(([x, y, active]) => `<g><rect x="${x}" y="${y}" width="128" height="38" rx="7" fill="#fff" fill-opacity="${active ? 0.16 : 0.07}" stroke="${active ? P.lime : "#fff"}" stroke-opacity="${active ? 1 : 0.18}" stroke-width="${active ? 1.8 : 1}"/><rect x="${x + 8}" y="${y + 8}" width="50" height="5" rx="2.5" fill="#fff" fill-opacity="0.4"/><rect x="${x + 8}" y="${y + 19}" width="84" height="5" rx="2.5" fill="#fff" fill-opacity="0.2"/></g>`).join("\n");
  },
  theme: () => `<rect x="36" y="22" width="116" height="70" rx="3" fill="#fff" fill-opacity="0.05" stroke="#fff" stroke-opacity="0.28" stroke-dasharray="4 4"/>
<rect x="46" y="34" width="60" height="5" rx="2.5" fill="#fff" fill-opacity="0.25"/><rect x="46" y="46" width="90" height="5" rx="2.5" fill="#fff" fill-opacity="0.15"/>
<path d="M164 57 H196" stroke="${P.lime}" stroke-width="2.4" stroke-linecap="round" marker-end="url(#arrow)"/>
<rect x="208" y="22" width="116" height="70" rx="20" fill="#fff" fill-opacity="0.14" stroke="${P.lime}" stroke-width="1.8"/>
<circle cx="228" cy="40" r="4" fill="${P.amber}"/><circle cx="241" cy="40" r="4" fill="${P.green}"/><circle cx="254" cy="40" r="4" fill="#fff" fill-opacity="0.4"/>
<rect x="224" y="56" width="70" height="5" rx="2.5" fill="#fff" fill-opacity="0.4"/><rect x="224" y="68" width="48" height="5" rx="2.5" fill="#fff" fill-opacity="0.22"/>`,
};

export function cardSvg({ key, title, descLines, available }) {
  const defs = [iconDefs("k", ICON_KINDS), symbolDefs("k", "dark"), `<marker id="arrow" viewBox="0 0 10 10" refX="8" refY="5" markerWidth="6" markerHeight="6" orient="auto"><path d="M0 0 L10 5 L0 10 Z" fill="${P.lime}"/></marker>`].join("\n");
  const body = `<rect x="0.5" y="0.5" width="${CARD_W - 1}" height="${CARD_H - 1}" rx="20" fill="${P.surface}" stroke="${P.border}"/>
<g transform="translate(20 20)">
<rect width="360" height="110" rx="14" fill="${P.surface2}"/>
${ILLUSTRATIONS[key]("k")}
</g>
${chip(available ? "DISPONÍVEL" : "ROADMAP", available)}
${text(24, 168, title, { size: 20, weight: 700, fill: P.text })}
${lines(24, 194, descLines, { size: 13.5, fill: P.muted }, 20)}`;
  return svgDoc({
    width: CARD_W,
    height: CARD_H,
    title: `${title} (${available ? "disponível" : "roadmap"})`,
    desc: descLines.join(" "),
    defs,
    body,
  });
}

export const CARDS = [
  { key: "dock", file: "card-dock", title: "Dock", descLines: ["Ícones ampliados ao passar o mouse, indicador de", "app aberto, blur do sistema e cantos redondos."], available: true },
  { key: "config", file: "card-config", title: "Config em JSON", descLines: ["Tamanho, ampliação, tinta e apps fixados num", "arquivo. Recarrega sozinho ao salvar."], available: true },
  { key: "menubar", file: "card-menubar", title: "Barra de menu", descLines: ["Barra no topo com app em foco, relógio,", "bateria e rede, reservando a área de trabalho."], available: false },
  { key: "launcher", file: "card-launcher", title: "Launcher", descLines: ["Atalho global para abrir apps e arquivos e", "fazer contas rápidas, sem tirar a mão do teclado."], available: false },
  { key: "overview", file: "card-overview", title: "Visão de janelas", descLines: ["Todas as janelas abertas numa grade, com", "miniaturas ao vivo e troca de área de trabalho."], available: false },
  { key: "theme", file: "card-theme", title: "Tema de janelas", descLines: ["Cantos arredondados e fundo translúcido em", "janelas de outros apps. Módulo opcional."], available: false },
];

export function dockMagnifySvg() {
  const kinds = ["files", "web", "terminal", "notes", "photos", "music", "settings", "pomar"];
  const defs = [
    linearGradient("bg", [[0, "#1F3B2B"], [1, "#0E1D15"]], { x1: 0, y1: 0, x2: 1, y2: 1 }),
    iconDefs("m", ICON_KINDS),
  ].join("\n");
  const body = `<rect width="1000" height="300" rx="22" fill="url(#bg)"/>
<rect x="0.5" y="0.5" width="999" height="299" rx="21.5" fill="none" stroke="${P.border}"/>
<circle cx="900" cy="50" r="120" fill="#58B863" fill-opacity="0.1"/>
<circle cx="90" cy="290" r="90" fill="${P.amber}" fill-opacity="0.08"/>
${text(40, 52, "Ampliação ao passar o mouse", { size: 22, weight: 700, fill: P.text })}
${text(40, 78, "Cada ícone cresce conforme a distância até o cursor, e volta ao tamanho normal ao sair.", { size: 14, fill: P.muted })}
<g font-family="${MONO}" font-size="13">
<text x="40" y="126" fill="${P.muted}"><tspan fill="#7DC4F0">"icon_size"</tspan>: <tspan fill="${P.lime}">48</tspan></text>
<text x="40" y="148" fill="${P.muted}"><tspan fill="#7DC4F0">"max_scale"</tspan>: <tspan fill="${P.lime}">1.5</tspan></text>
<text x="40" y="170" fill="${P.muted}"><tspan fill="#7DC4F0">"magnify_radius"</tspan>: <tspan fill="${P.lime}">130</tspan></text>
</g>
<rect x="190" y="196" width="620" height="74" rx="24" fill="#fff" fill-opacity="0.1" stroke="#fff" stroke-opacity="0.22"/>
<g transform="translate(0 0)">
${animatedDock({ prefix: "m", kinds, size: 48, gap: 14, centerX: 500, baseY: 252, travel: 50, duration: 8 })}
</g>
<g fill="#fff" fill-opacity="0.8"><circle cx="${500 - 3.5 * 62}" cy="262" r="2.5"/><circle cx="${500 + 62 * 0.5}" cy="262" r="2.5"/></g>`;
  return svgDoc({
    width: 1000,
    height: 300,
    title: "Ampliação do dock",
    desc: "Animated vector mock of the Pomar dock: icons grow as a cursor sweeps over them.",
    defs,
    body,
  });
}

function arrow(x1, y1, x2, y2, color = P.lime) {
  return `<path d="M${x1} ${y1} L${x2} ${y2}" stroke="${color}" stroke-width="2.2" stroke-linecap="round" fill="none" marker-end="url(#arrow)"/>`;
}

export function architectureSvg() {
  const defs = `<marker id="arrow" viewBox="0 0 10 10" refX="8" refY="5" markerWidth="7" markerHeight="7" orient="auto-start-reverse"><path d="M0 0 L10 5 L0 10 Z" fill="${P.lime}"/></marker>`;
  const modules = ["config", "apps", "icons", "running", "launch", "menu", "autohide", "appbar", "shelf"];
  let chips = "";
  modules.forEach((name, index) => {
    const col = index % 3;
    const row = Math.floor(index / 3);
    const x = 372 + col * 128;
    const y = 150 + row * 44;
    chips += `<rect x="${x}" y="${y}" width="116" height="32" rx="9" fill="${P.surface}" stroke="${P.border}"/>${text(x + 58, y + 21, `${name}.rs`, { size: 13, fill: P.text, anchor: "middle", family: MONO })}\n`;
  });
  const body = `<rect width="1100" height="470" rx="22" fill="${P.surface}"/>
<rect x="0.5" y="0.5" width="1099" height="469" rx="21.5" fill="none" stroke="${P.border}"/>
${text(40, 52, "Um processo só, nenhuma injeção", { size: 22, weight: 700, fill: P.text })}
${text(40, 78, "Tudo roda em pomar.exe, usando só APIs públicas do Windows. A interface é HTML embutido no executável.", { size: 14, fill: P.muted })}
<g>
<rect x="40" y="136" width="230" height="170" rx="16" fill="${P.surface2}" stroke="${P.border}"/>
${text(60, 168, "Seus arquivos", { size: 15, weight: 700, fill: P.text })}
<rect x="60" y="186" width="190" height="34" rx="9" fill="${P.surface}" stroke="${P.border}"/>${text(76, 208, "config.json", { size: 13, fill: P.lime, family: MONO })}
<rect x="60" y="230" width="190" height="34" rx="9" fill="${P.surface}" stroke="${P.border}"/>${text(76, 252, "Pinned\\*.lnk", { size: 13, fill: P.amber, family: MONO })}
${text(60, 290, "recarrega ao salvar", { size: 12, fill: P.muted })}
</g>
<rect x="340" y="104" width="420" height="206" rx="18" fill="${P.surface2}" stroke="${P.lime}" stroke-opacity="0.6" stroke-width="1.6"/>
${text(372, 134, "pomar.exe", { size: 16, weight: 700, fill: P.lime })}${text(468, 134, "Rust", { size: 13, fill: P.muted })}
${chips}
<g>
<rect x="830" y="136" width="230" height="78" rx="16" fill="${P.surface2}" stroke="${P.border}"/>
${text(850, 168, "Face (WebView2)", { size: 15, weight: 700, fill: P.text })}
${text(850, 192, "ícones, indicadores, animação", { size: 12.5, fill: P.muted })}
<rect x="830" y="228" width="230" height="78" rx="16" fill="${P.surface2}" stroke="${P.border}"/>
${text(850, 260, "Shelf (janela Win32)", { size: 15, weight: 700, fill: P.text })}
${text(850, 284, "blur do DWM, cantos redondos", { size: 12.5, fill: P.muted })}
</g>
${arrow(272, 205, 336, 205)}
${text(304, 192, "JSON", { size: 11, weight: 700, fill: P.muted, anchor: "middle" })}
${arrow(762, 175, 826, 175)}
${text(794, 162, "IPC JSON", { size: 11, weight: 700, fill: P.muted, anchor: "middle" })}
${arrow(762, 268, 826, 268)}
${text(794, 255, "Win32", { size: 11, weight: 700, fill: P.muted, anchor: "middle" })}
<rect x="40" y="346" width="1020" height="84" rx="16" fill="${P.surface2}" stroke="${P.border}"/>
${text(60, 378, "Windows 11: Win32, Shell, DWM (APIs públicas)", { size: 15, weight: 700, fill: P.text })}
<g font-family="${FONT}" font-size="12.5" fill="${P.muted}">
<text x="60" y="404">SHAppBarMessage (appbar)</text>
<text x="300" y="404">DwmEnableBlurBehindWindow</text>
<text x="560" y="404">ShellExecute, EnumWindows</text>
<text x="820" y="404">ícones do Shell</text>
</g>
<path d="M550 316 V340" stroke="${P.lime}" stroke-width="2.2" stroke-linecap="round" fill="none" marker-start="url(#arrow)" marker-end="url(#arrow)"/>
${text(40, 456, "Sem rede, sem serviço com privilégio, sem DLL no Explorer.", { size: 12.5, fill: P.muted })}`;
  return svgDoc({
    width: 1100,
    height: 470,
    title: "Arquitetura do Pomar",
    desc: "Diagram: config files feed pomar.exe (Rust), which drives a WebView2 face and a Win32 shelf window, on top of public Windows APIs.",
    defs,
    body,
  });
}

export function timelineSvg() {
  const stages = [
    { name: "MVP", sub: "Dock", note: ["blur, ampliação, indicador,", "appbar, auto-ocultar"], state: "done", phase: "Pronto" },
    { name: "v1", sub: "Dock completo", note: ["arrastar para reordenar,", "pilhas, vários monitores,", "instalador"], state: "next", phase: "Próximo" },
    { name: "Barra de menu", sub: "", note: ["app em foco, relógio,", "bateria e rede"], state: "later", phase: "Depois" },
    { name: "Launcher", sub: "", note: ["atalho global,", "apps, arquivos, contas"], state: "later", phase: "Depois" },
    { name: "Visão de janelas", sub: "", note: ["grade com miniaturas", "ao vivo (DWM)"], state: "later", phase: "Depois" },
    { name: "Tema de janelas", sub: "", note: ["cantos redondos e Mica", "em outros apps"], state: "later", phase: "Depois" },
  ];
  const left = 110;
  const step = 196;
  const lineY = 118;
  let nodes = "";
  stages.forEach((stage, index) => {
    const x = left + index * step;
    let node;
    if (stage.state === "done") {
      node = `<circle cx="${x}" cy="${lineY}" r="16" fill="${P.lime}"/><path d="M${x - 7} ${lineY} l5 5.5 l9 -10.5" stroke="#10241A" stroke-width="3.2" fill="none" stroke-linecap="round" stroke-linejoin="round"/>`;
    } else if (stage.state === "next") {
      node = `<circle cx="${x}" cy="${lineY}" r="16" fill="none" stroke="${P.lime}" stroke-width="2"><animate attributeName="r" values="16;24;16" dur="2.4s" repeatCount="indefinite"/><animate attributeName="stroke-opacity" values="0.9;0;0.9" dur="2.4s" repeatCount="indefinite"/></circle><circle cx="${x}" cy="${lineY}" r="16" fill="${P.surface}" stroke="${P.lime}" stroke-width="3"/><circle cx="${x}" cy="${lineY}" r="6" fill="${P.lime}"/>`;
    } else {
      node = `<circle cx="${x}" cy="${lineY}" r="14" fill="${P.surface}" stroke="${P.amber}" stroke-width="2.4" stroke-dasharray="4 4"/>`;
    }
    const color = stage.state === "done" ? P.lime : stage.state === "next" ? P.lime : P.amber;
    nodes += `${node}
${text(x, 72, stage.phase.toUpperCase(), { size: 11, weight: 700, fill: color, anchor: "middle", spacing: 1.2 })}
${text(x, 168, stage.name, { size: 16, weight: 700, fill: P.text, anchor: "middle" })}
${stage.sub ? text(x, 188, stage.sub, { size: 13, weight: 600, fill: color, anchor: "middle" }) : ""}
${lines(x, stage.sub ? 212 : 194, stage.note, { size: 12.5, fill: P.muted, anchor: "middle" }, 17)}`;
  });
  const lastX = left + 5 * step;
  const body = `<rect width="1200" height="290" rx="22" fill="${P.surface}"/>
<rect x="0.5" y="0.5" width="1199" height="289" rx="21.5" fill="none" stroke="${P.border}"/>
<path d="M${left} ${lineY} H${left + step}" stroke="${P.lime}" stroke-width="4" stroke-linecap="round"/>
<path d="M${left + step} ${lineY} H${lastX}" stroke="${P.amber}" stroke-opacity="0.7" stroke-width="3" stroke-linecap="round" stroke-dasharray="2 9"/>
${nodes}
${text(40, 36, "Roadmap", { size: 20, weight: 700, fill: P.text })}`;
  return svgDoc({
    width: 1200,
    height: 290,
    title: "Roadmap do Pomar",
    desc: "Timeline: MVP dock is done, v1 is next, then menu bar, launcher, window overview and window theme.",
    body,
  });
}

export function installSvg() {
  const steps = [
    {
      title: "Compile",
      lines: ["Rust 1.85+ e Build Tools", "do Visual Studio (C++)."],
      art: `<rect x="14" y="10" width="206" height="62" rx="9" fill="#0A130E" stroke="${P.border}"/><circle cx="28" cy="22" r="3.4" fill="${P.amber}"/><circle cx="40" cy="22" r="3.4" fill="${P.green}"/><circle cx="52" cy="22" r="3.4" fill="#fff" fill-opacity="0.35"/>${text(24, 46, "$ cargo build --release", { size: 12, fill: P.lime, family: MONO })}${text(24, 62, "Finished release", { size: 11.5, fill: P.muted, family: MONO })}`,
    },
    {
      title: "Execute",
      lines: ["Rode pomar.exe. O dock aparece", "e o config nasce em %APPDATA%."],
      art: `<rect x="40" y="38" width="154" height="34" rx="13" fill="#fff" fill-opacity="0.1" stroke="#fff" stroke-opacity="0.22"/>
${staticDock({ prefix: "i", kinds: ["files", "web", "pomar", "terminal"], size: 24, gap: 10, centerX: 117, baseY: 66, activeIndex: 2, maxScale: 1.4, radius: 70, dots: [2] })}`,
    },
    {
      title: "Libere a barra",
      lines: ["Opcional: ative ocultar a barra de", "tarefas do Windows automaticamente."],
      art: `<rect x="14" y="48" width="206" height="24" rx="7" fill="#fff" fill-opacity="0.1" stroke="#fff" stroke-opacity="0.2"/>
<rect x="74" y="20" width="86" height="22" rx="11" fill="${P.lime}"/><circle cx="148" cy="31" r="8" fill="#10241A"/>
${text(117, 64, "barra de tarefas", { size: 11, fill: P.muted, anchor: "middle" })}`,
    },
    {
      title: "Personalize",
      lines: ["Edite config.json. As mudanças", "valem assim que você salvar."],
      art: `<g font-family="${MONO}" font-size="11.5"><text x="32" y="26" fill="${P.muted}">{</text><text x="44" y="42" fill="#7DC4F0">"max_scale"<tspan fill="${P.muted}">: </tspan><tspan fill="${P.lime}">1.6</tspan></text><text x="44" y="58" fill="#7DC4F0">"auto_hide"<tspan fill="${P.muted}">: </tspan><tspan fill="${P.amber}">true</tspan></text><text x="32" y="74" fill="${P.muted}">}</text></g>`,
    },
  ];
  const cardW = 270;
  const gap = 40;
  const left = 30;
  let content = "";
  steps.forEach((step, index) => {
    const x = left + index * (cardW + gap);
    content += `<g transform="translate(${x} 70)">
<rect width="${cardW}" height="196" rx="18" fill="${P.surface2}" fill-opacity="0.55" stroke="${P.border}"/>
<rect x="18" y="18" width="234" height="84" rx="12" fill="#0E1912"/>
<g transform="translate(18 18)">${step.art}</g>
<circle cx="34" cy="132" r="14" fill="${P.lime}"/>${text(34, 137.5, String(index + 1), { size: 15, weight: 800, fill: "#10241A", anchor: "middle" })}
${text(58, 138, step.title, { size: 18, weight: 700, fill: P.text })}
${lines(20, 164, step.lines, { size: 12.5, fill: P.muted }, 17)}
</g>`;
    if (index < steps.length - 1) {
      const ax = x + cardW + 6;
      content += `<path d="M${ax} 168 H${ax + gap - 12}" stroke="${P.lime}" stroke-width="2.4" stroke-linecap="round" marker-end="url(#arrow)"/>`;
    }
  });
  const defs = [
    `<marker id="arrow" viewBox="0 0 10 10" refX="8" refY="5" markerWidth="6" markerHeight="6" orient="auto"><path d="M0 0 L10 5 L0 10 Z" fill="${P.lime}"/></marker>`,
    iconDefs("i", ICON_KINDS),
  ].join("\n");
  const width = left * 2 + 4 * cardW + 3 * gap;
  const body = `<rect width="${width}" height="296" rx="22" fill="${P.surface}"/>
<rect x="0.5" y="0.5" width="${width - 1}" height="295" rx="21.5" fill="none" stroke="${P.border}"/>
${text(30, 40, "Do código ao dock em quatro passos", { size: 20, weight: 700, fill: P.text })}
${content}`;
  return svgDoc({
    width,
    height: 296,
    title: "Instalação em quatro passos",
    desc: "Compile, run, free the taskbar area, customize config.json.",
    defs,
    body,
  });
}
