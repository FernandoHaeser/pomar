import test from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { createRequire } from "node:module";
import { fileURLToPath } from "node:url";
import path from "node:path";

const require = createRequire(import.meta.url);
const { loadDock, loadMock } = require("./support/fake-dom.cjs");

const uiDirectory = path.join(path.dirname(fileURLToPath(import.meta.url)), "..", "ui");
const css = readFileSync(path.join(uiDirectory, "dock.css"), "utf8");

const PNG_URI = "data:image/png;base64,iVBORw0KGgo=";
const GLYPH_URI = "data:image/svg+xml;base64,PHN2Zz48L3N2Zz4=";
const FALLBACK_PREFIX = "data:image/svg+xml;utf8,";
const GLASS_VARIABLES = ["--tile-top", "--tile-bottom", "--tile-rim", "--tile-spec", "--tile-drop", "--glyph-filter"];

function item(id, extra = {}) {
  return { id, name: id.toUpperCase(), icon: PNG_URI, running: false, pinned: true, ...extra };
}

function block(selector) {
  const start = css.indexOf(selector + " {");
  assert.notEqual(start, -1, "missing rule " + selector);
  return css.slice(start, css.indexOf("}", start));
}

test("original mode renders a bare img.icon with the app icon and no tile", () => {
  const dock = loadDock();
  dock.update([item("calc")]);
  const icon = dock.iconOf(dock.slots()[0]);
  assert.equal(icon.tagName, "IMG");
  assert.ok(icon.classes.has("icon"));
  assert.ok(!icon.classes.has("glass"));
  assert.equal(icon.src, PNG_URI);
  assert.equal(icon.children.length, 0);
});

test("explicit raw mode behaves exactly like the absent mode", () => {
  const dock = loadDock();
  dock.update([item("a"), item("b", { icon_mode: "raw" })]);
  const [first, second] = dock.slots().map(dock.iconOf);
  assert.equal(first.tagName, second.tagName);
  assert.equal(first.className, second.className);
  assert.ok(!second.classes.has("glass"));
});

test("glass mode renders a tile wrapper holding one img.glyph with the glyph source", () => {
  const dock = loadDock();
  dock.update([item("calc", { icon: GLYPH_URI, icon_mode: "glyph" })]);
  const tile = dock.iconOf(dock.slots()[0]);
  assert.equal(tile.tagName, "DIV");
  assert.ok(tile.classes.has("icon") && tile.classes.has("glass"));
  assert.equal(tile.children.length, 1);
  const glyph = tile.children[0];
  assert.equal(glyph.tagName, "IMG");
  assert.ok(glyph.classes.has("glyph"));
  assert.equal(glyph.src, GLYPH_URI);
  assert.equal(glyph.alt, "");
  assert.equal(glyph.draggable, false);
});

test("an override shows as a raw img without a tile even when its neighbours are glass", () => {
  const dock = loadDock();
  dock.update([
    item("system", { icon: GLYPH_URI, icon_mode: "glyph" }),
    item("overridden", { icon: PNG_URI }),
    item("other", { icon: GLYPH_URI, icon_mode: "glyph" }),
  ]);
  const [system, overridden, other] = dock.slots().map(dock.iconOf);
  assert.ok(system.classes.has("glass"));
  assert.equal(overridden.tagName, "IMG");
  assert.ok(!overridden.classes.has("glass"));
  assert.equal(overridden.src, PNG_URI);
  assert.ok(other.classes.has("glass"));
});

test("a missing icon falls back in both modes without dropping the tile", () => {
  const dock = loadDock();
  dock.update([item("raw", { icon: null }), item("glass", { icon: null, icon_mode: "glyph" })]);
  const [raw, tile] = dock.slots().map(dock.iconOf);
  assert.ok(raw.src.startsWith(FALLBACK_PREFIX));
  assert.ok(tile.classes.has("glass"));
  assert.ok(tile.children[0].src.startsWith(FALLBACK_PREFIX));
});

test("a failing raw image swaps to the fallback and a failing glyph hides itself inside the tile", () => {
  const dock = loadDock();
  dock.update([item("raw"), item("glass", { icon: GLYPH_URI, icon_mode: "glyph" })]);
  const [raw, tile] = dock.slots().map(dock.iconOf);
  raw.dispatch("error");
  assert.ok(raw.src.startsWith(FALLBACK_PREFIX));
  assert.ok(!tile.classes.has("broken"));
  tile.children[0].dispatch("error");
  assert.ok(tile.classes.has("broken"));
  assert.ok(tile.classes.has("glass"));
});

test("switching the style rebuilds the element even when the icon string is unchanged", () => {
  const dock = loadDock();
  dock.update([item("calc", { icon: GLYPH_URI })]);
  const before = dock.iconOf(dock.slots()[0]);
  assert.equal(before.tagName, "IMG");
  dock.update([item("calc", { icon: GLYPH_URI, icon_mode: "glyph" })]);
  const tile = dock.iconOf(dock.slots()[0]);
  assert.notEqual(tile, before);
  assert.ok(tile.classes.has("glass"));
  dock.update([item("calc", { icon: GLYPH_URI })]);
  const after = dock.iconOf(dock.slots()[0]);
  assert.equal(after.tagName, "IMG");
  assert.ok(!after.classes.has("glass"));
});

test("an unchanged payload keeps the same elements instead of rebuilding", () => {
  const dock = loadDock();
  const items = [item("a", { icon: GLYPH_URI, icon_mode: "glyph" }), item("b")];
  dock.update(items);
  const before = dock.slots().map(dock.iconOf);
  dock.update(items.map((entry) => ({ ...entry })));
  const after = dock.slots().map(dock.iconOf);
  assert.deepEqual(after.map((element) => element), before);
});

test("the launch bounce lands on the tile wrapper and the activate message is sent", () => {
  const dock = loadDock();
  dock.update([item("calc", { icon: GLYPH_URI, icon_mode: "glyph" })]);
  const slot = dock.slots()[0];
  dock.buttonOf(slot).dispatch("click");
  const tile = dock.iconOf(slot);
  assert.ok(tile.classes.has("bouncing"));
  assert.ok(!tile.children[0].classes.has("bouncing"));
  assert.ok(dock.messages().some((message) => message.type === "activate" && message.id === "calc"));
  tile.dispatch("animationend");
  assert.ok(!tile.classes.has("bouncing"));
});

test("the raw image receives the launch bounce directly", () => {
  const dock = loadDock();
  dock.update([item("calc")]);
  const slot = dock.slots()[0];
  dock.buttonOf(slot).dispatch("click");
  assert.ok(dock.iconOf(slot).classes.has("bouncing"));
});

test("rendering never writes inline styles on the icon elements", () => {
  const dock = loadDock();
  dock.update([item("raw"), item("glass", { icon: GLYPH_URI, icon_mode: "glyph" })]);
  dock.slots().forEach((slot) => {
    const icon = dock.iconOf(slot);
    assert.deepEqual(icon.styleWrites, []);
    assert.equal(icon.getAttribute("style"), null);
    icon.children.forEach((child) => assert.deepEqual(child.styleWrites, []));
  });
});

test("dev mock sends exactly one glyph item and keeps the rest raw", () => {
  const [payload] = loadMock();
  const glyphs = payload.items.filter((entry) => entry.icon_mode === "glyph");
  assert.equal(glyphs.length, 1);
  assert.ok(glyphs[0].icon.startsWith("data:image/svg+xml"));
  assert.ok(payload.items.filter((entry) => entry.icon_mode === undefined).length === payload.items.length - 1);
});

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

test("the stylesheet gives the tile its variables, drops the raw shadow and insets the glyph", () => {
  const tile = block(".icon.glass");
  assert.ok(tile.includes("filter: none"));
  for (const name of ["--tile-top", "--tile-bottom", "--tile-rim", "--tile-spec", "--tile-drop"]) {
    assert.ok(tile.includes("var(" + name + ")"), name);
  }
  assert.ok(tile.includes("border-radius: 22.5%"));
  const glyph = block(".icon.glass .glyph");
  assert.ok(glyph.includes("inset: 19%"));
  assert.ok(glyph.includes("filter: var(--glyph-filter)"));
});

test("dock sources use no emoji", () => {
  const emoji = /\p{Extended_Pictographic}/u;
  for (const file of ["dock.css", "dock.js", "dev/mock.js"]) {
    assert.ok(!emoji.test(readFileSync(path.join(uiDirectory, file), "utf8")), file);
  }
});
