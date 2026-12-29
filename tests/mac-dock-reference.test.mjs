import test from "node:test";
import assert from "node:assert/strict";
import {
  DOCK_KEYS,
  describeKey,
  normalizeValue,
  parseDisplay,
  parseVersion,
  renderReport,
} from "../tools/mac/dock-reference.mjs";

test("absent key is reported as factory default", () => {
  assert.deepEqual(describeKey("largesize", null), {
    key: "largesize",
    present: false,
    value: "absent = factory default",
  });
});

test("numeric and word values pass through", () => {
  assert.equal(normalizeValue("46\n"), "46");
  assert.equal(normalizeValue("0.5"), "0.5");
  assert.equal(normalizeValue("genie"), "genie");
});

test("values that could carry personal data are withheld", () => {
  assert.equal(normalizeValue("/Users/someone/App.app"), null);
  assert.equal(normalizeValue("com.example.app"), "com.example.app");
  assert.equal(describeKey("mineffect", "/Users/someone").value, "present, value withheld");
});

test("version and display parsing", () => {
  const version = parseVersion("ProductName:\t\tmacOS\nProductVersion:\t\t26.6.2\nBuildVersion:\t\t25G83\n");
  assert.deepEqual(version, { product: "macOS", version: "26.6.2", build: "25G83" });
  assert.deepEqual(parseDisplay("Resolution: 3024 x 1964 Retina"), { pixels: "3024x1964", scale: "2x" });
  assert.deepEqual(parseDisplay("nothing"), { pixels: "unknown", scale: "unknown" });
});

test("report lists every key once and has no home path", () => {
  const keys = DOCK_KEYS.map((key) => describeKey(key, key === "tilesize" ? "46" : null));
  const text = renderReport({
    system: { product: "macOS", version: "26.6.2", build: "25G83" },
    display: { pixels: "3024x1964", scale: "2x" },
    keys,
  });
  for (const key of DOCK_KEYS) assert.equal(text.split("\n").filter((l) => l.startsWith(`${key}:`)).length, 1);
  assert.ok(!text.includes("/Users"));
});
