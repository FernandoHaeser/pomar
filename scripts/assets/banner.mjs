import { svgDoc, text, linearGradient, PALETTE, symbolDefs, symbolShapes, wordmark, iconDefs, animatedDock, staticDock } from "./lib.mjs";

const KINDS = ["files", "web", "terminal", "notes", "photos", "music", "settings"];

export function bannerSvg(theme) {
  const t = PALETTE[theme];
  const dark = theme === "dark";
  const shelfFill = dark ? "#FFFFFF" : "#14201A";
  const shelfOpacity = dark ? 0.1 : 0.1;
  const defs = [
    linearGradient("bg", [[0, t.bg], [1, t.bgEnd]], { x1: 0, y1: 0, x2: 1, y2: 1 }),
    symbolDefs("b", theme),
    iconDefs("b", KINDS),
  ].join("\n");
  const accent = dark ? "#58B863" : "#7DBA3A";
  const body = `<rect width="1280" height="320" fill="url(#bg)"/>
<circle cx="1180" cy="40" r="150" fill="${accent}" fill-opacity="${dark ? 0.08 : 0.12}"/>
<circle cx="560" cy="330" r="110" fill="${t.shelf}" fill-opacity="${dark ? 0.07 : 0.1}"/>
<circle cx="1240" cy="300" r="70" fill="${accent}" fill-opacity="${dark ? 0.1 : 0.14}"/>
<g transform="translate(56 38) scale(0.4)">${symbolShapes("b", theme)}</g>
<g transform="translate(270 66) scale(0.8)">${wordmark(t.ink)}</g>
${text(272, 200, "O dock livre para o Windows 11.", { size: 27, weight: 600, fill: t.ink })}
${text(272, 232, "Gratuito, aberto e sem injetar nada no Explorer.", { size: 15, weight: 400, fill: t.muted })}
${text(272, 268, "Apache-2.0  ·  Rust  ·  Alpha", { size: 13, weight: 600, fill: t.primary, spacing: 0.5 })}
<g>
<rect x="700" y="36" width="460" height="110" rx="14" fill="${shelfFill}" fill-opacity="${dark ? 0.06 : 0.06}" stroke="${shelfFill}" stroke-opacity="0.12"/>
<circle cx="722" cy="56" r="4.5" fill="${t.shelf}" fill-opacity="0.9"/><circle cx="738" cy="56" r="4.5" fill="${accent}" fill-opacity="0.9"/><circle cx="754" cy="56" r="4.5" fill="${shelfFill}" fill-opacity="0.35"/>
<rect x="722" y="78" width="210" height="8" rx="4" fill="${shelfFill}" fill-opacity="0.16"/>
<rect x="722" y="96" width="300" height="8" rx="4" fill="${shelfFill}" fill-opacity="0.1"/>
<rect x="722" y="114" width="150" height="8" rx="4" fill="${shelfFill}" fill-opacity="0.1"/>
</g>
<rect x="676" y="204" width="540" height="80" rx="26" fill="${shelfFill}" fill-opacity="${shelfOpacity}" stroke="${shelfFill}" stroke-opacity="${dark ? 0.22 : 0.2}"/>
${animatedDock({ prefix: "b", kinds: KINDS, size: 54, gap: 14, centerX: 946, baseY: 262, travel: 40, duration: 7, cursorColor: dark ? "#fff" : "#fff" })}
<g fill="${dark ? "#fff" : "#14201A"}" fill-opacity="0.75"><circle cx="${946 - 3 * 68}" cy="276" r="2.6"/><circle cx="${946 + 68}" cy="276" r="2.6"/></g>`;
  return svgDoc({
    width: 1280,
    height: 320,
    title: "Pomar: o dock livre para o Windows 11",
    desc: "Banner with the Pomar logo, slogan and a vector mock of the dock magnifying its icons.",
    defs,
    body,
  });
}
