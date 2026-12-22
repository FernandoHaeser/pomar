import { svgDoc, symbolDefs, symbolShapes, symbolMono, wordmark, WORDMARK_BOX, PALETTE, linearGradient, iconDefs, dockIcon } from "./lib.mjs";

export function symbolSvg(theme) {
  return svgDoc({
    width: 512,
    height: 512,
    title: "Pomar",
    desc: "Pomar symbol: a pear resting on a shelf",
    defs: symbolDefs("s", theme),
    body: symbolShapes("s", theme),
  });
}

export function monoSvg(color, name) {
  return svgDoc({ width: 512, height: 512, title: `Pomar (${name})`, body: symbolMono(color) });
}

export function horizontalSvg(theme) {
  const t = PALETTE[theme];
  const scale = 0.5;
  const symbolSize = 512 * scale;
  const gap = 20;
  const wordScale = 0.78;
  const wordWidth = WORDMARK_BOX.width * wordScale;
  const width = Math.round(symbolSize + gap + wordWidth + 8);
  const height = symbolSize;
  const wordY = (height - WORDMARK_BOX.height * wordScale) / 2 + 6;
  const body = `<g transform="scale(${scale})">${symbolShapes("h", theme)}</g>
<g transform="translate(${symbolSize + gap} ${wordY.toFixed(1)}) scale(${wordScale})">${wordmark(t.ink)}</g>`;
  return svgDoc({
    width,
    height,
    title: "Pomar",
    desc: "Pomar horizontal logo",
    defs: symbolDefs("h", theme),
    body,
  });
}

export function horizontalMonoSvg(color) {
  const scale = 0.5;
  const symbolSize = 512 * scale;
  const gap = 20;
  const wordScale = 0.78;
  const wordWidth = WORDMARK_BOX.width * wordScale;
  const width = Math.round(symbolSize + gap + wordWidth + 8);
  const wordY = (symbolSize - WORDMARK_BOX.height * wordScale) / 2 + 6;
  return svgDoc({
    width,
    height: symbolSize,
    title: "Pomar",
    desc: "Pomar horizontal logo, single color",
    body: `<g transform="scale(${scale})">${symbolMono(color)}</g>
<g transform="translate(${symbolSize + gap} ${wordY.toFixed(1)}) scale(${wordScale})">${wordmark(color)}</g>`,
  });
}

export function faviconSvg() {
  return svgDoc({
    width: 64,
    height: 64,
    title: "Pomar",
    desc: "Pomar favicon",
    viewBox: "40 30 432 460",
    defs: symbolDefs("f", "light"),
    body: symbolShapes("f", "light"),
  });
}

export function iconSvg() {
  const defs = [
    linearGradient("bg", [[0, "#2B7A45"], [1, "#0F2E1E"]], { x1: 0.2, y1: 0, x2: 0.8, y2: 1 }),
    linearGradient("gloss", [[0, "#fff", 0.16], [1, "#fff", 0]]),
    `<clipPath id="tile"><rect width="1024" height="1024" rx="228"/></clipPath>`,
    symbolDefs("i", "dark"),
  ].join("\n");
  const body = `<rect width="1024" height="1024" rx="228" fill="url(#bg)"/>
<rect width="1024" height="520" fill="url(#gloss)" clip-path="url(#tile)"/>
<g transform="translate(152 135) scale(1.4)">${symbolShapes("i", "dark")}</g>`;
  return svgDoc({ width: 1024, height: 1024, title: "Pomar app icon", body, defs });
}
