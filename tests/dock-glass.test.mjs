import test from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import path from "node:path";

const uiDirectory = path.join(path.dirname(fileURLToPath(import.meta.url)), "..", "ui");
const css = readFileSync(path.join(uiDirectory, "dock.css"), "utf8");
const script = readFileSync(path.join(uiDirectory, "dock.js"), "utf8");
const mock = readFileSync(path.join(uiDirectory, "dev", "mock.js"), "utf8");

const GLASS_VARIABLES = ["--tile-top", "--tile-bottom", "--tile-rim", "--tile-spec", "--tile-drop", "--glyph-filter"];

function block(selector) {
  const start = css.indexOf(selector + " {");
  assert.notEqual(start, -1, "missing rule " + selector);
  return css.slice(start, css.indexOf("}", start));
}

test("dark and light modes define every glass variable", () => {
  const dark = block(":root");
  const light = block('html[data-mode="light"]');
  for (const name of GLASS_VARIABLES) {
    assert.ok(dark.includes(name + ":"), "dark misses " + name);
    assert.ok(light.includes(name + ":"), "light misses " + name);
  }
});

test("light mode inverts the glyph and dark mode keeps it", () => {
  assert.ok(block('html[data-mode="light"]').includes("--glyph-filter: invert(1)"));
  assert.ok(!block(":root").includes("invert("));
});

test("glass tile drops the raw icon drop shadow and uses the tile variables", () => {
  const tile = block(".icon.glass");
  assert.ok(tile.includes("filter: none"));
  assert.ok(tile.includes("var(--tile-top)") && tile.includes("var(--tile-bottom)"));
  assert.ok(tile.includes("var(--tile-rim)") && tile.includes("var(--tile-spec)") && tile.includes("var(--tile-drop)"));
  assert.ok(tile.includes("border-radius: 22.5%"));
});

test("glyph sits inside the tile with the relief filter", () => {
  const glyph = block(".icon.glass .glyph");
  assert.ok(glyph.includes("inset: 19%"));
  assert.ok(glyph.includes("filter: var(--glyph-filter)"));
});

test("dock script renders glyph items as a tile wrapper and keeps raw items as images", () => {
  assert.ok(script.includes('DockGeometry.iconMode(item) === "glyph"'));
  assert.ok(script.includes('tile.className = "icon glass"'));
  assert.ok(script.includes('glyph.className = "glyph"'));
  assert.ok(script.includes('image.className = "icon"'));
  assert.ok(script.includes("const image = buildIcon(item);"));
});

test("glass styling lives in the stylesheet, not in script strings", () => {
  assert.ok(!/style\.(cssText|filter|boxShadow|background)/.test(script));
  assert.ok(!/setAttribute\("style"/.test(script));
});

test("dev mock exposes one glyph item and keeps the others raw", () => {
  assert.ok(mock.includes('icon_mode = "glyph"'));
  assert.equal(mock.split('icon_mode').length - 1, 1);
});

test("dock sources use no emoji", () => {
  const emoji = /\p{Extended_Pictographic}/u;
  for (const source of [css, script, mock]) assert.ok(!emoji.test(source));
});
