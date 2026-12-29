import test from "node:test";
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import {
  DOCK_KEYS,
  classifyRead,
  describeKey,
  normalizeValue,
  parseDisplay,
  parseScreen,
  parseVersion,
  renderReport,
} from "../tools/mac/dock-reference.mjs";

const MISSING_KEY = {
  status: 1,
  stdout: "",
  stderr: "\nThe domain/default pair of (com.apple.dock, largesize) does not exist\n",
};

test("missing key is reported as factory default", () => {
  assert.deepEqual(classifyRead(MISSING_KEY), { kind: "absent" });
  assert.deepEqual(describeKey("largesize", classifyRead(MISSING_KEY)), {
    key: "largesize",
    present: false,
    failed: false,
    value: "absent = factory default",
  });
});

test("command failure is an error, never a default", () => {
  const spawnFailure = classifyRead({ error: Object.assign(new Error("x"), { code: "ENOENT" }), status: null });
  assert.deepEqual(spawnFailure, { kind: "error", reason: "ENOENT" });
  const denied = classifyRead({ status: 126, stdout: "", stderr: "permission denied" });
  assert.equal(denied.kind, "error");
  const otherExit1 = classifyRead({ status: 1, stdout: "", stderr: "some other failure" });
  assert.equal(otherExit1.kind, "error");
  const timedOut = classifyRead({ status: null, signal: "SIGTERM", stdout: "", stderr: "" });
  assert.equal(timedOut.kind, "error");
  const entry = describeKey("tilesize", denied);
  assert.equal(entry.failed, true);
  assert.ok(!entry.value.includes("factory default"));
  assert.match(entry.value, /^ERROR/);
});

test("successful read passes through", () => {
  const entry = describeKey("tilesize", classifyRead({ status: 0, stdout: "46\n", stderr: "" }));
  assert.deepEqual(entry, { key: "tilesize", present: true, failed: false, value: "46" });
});

test("numeric and word values pass through", () => {
  assert.equal(normalizeValue("46\n"), "46");
  assert.equal(normalizeValue("0.5"), "0.5");
  assert.equal(normalizeValue("genie"), "genie");
});

test("values that could carry personal data are withheld", () => {
  assert.equal(normalizeValue("/Users/someone/App.app"), null);
  const entry = describeKey("mineffect", { kind: "value", raw: "/Users/someone" });
  assert.equal(entry.value, "present, value withheld");
});

test("version and panel parsing, scale is never inferred from text", () => {
  const version = parseVersion("ProductName:\t\tmacOS\nProductVersion:\t\t26.6.2\nBuildVersion:\t\t25G83\n");
  assert.deepEqual(version, { product: "macOS", version: "26.6.2", build: "25G83" });
  assert.deepEqual(parseDisplay("Resolution: 3024 x 1964 Retina"), { panel_pixels: "3024x1964" });
  assert.deepEqual(parseDisplay("nothing"), { panel_pixels: "unknown" });
});

test("screen values come from the system or are unknown", () => {
  assert.deepEqual(parseScreen('{"w":1512,"h":982,"scale":2,"fps":"120"}'), {
    points: "1512x982",
    scale: "2x",
    max_fps: "120",
  });
  assert.deepEqual(parseScreen("not json"), { points: "unknown", scale: "unknown", max_fps: "unknown" });
  assert.deepEqual(parseScreen('{"w":0,"h":982,"scale":-1}'), { points: "unknown", scale: "unknown", max_fps: "unknown" });
});

test("report lists every key once and has no home path", () => {
  const keys = DOCK_KEYS.map((key) => describeKey(key, key === "tilesize" ? { kind: "value", raw: "46" } : { kind: "absent" }));
  const text = renderReport({
    system: { product: "macOS", version: "26.6.2", build: "25G83" },
    display: { panel_pixels: "3024x1964" },
    screen: { points: "1512x982", scale: "2x", max_fps: "120" },
    keys,
  });
  for (const key of DOCK_KEYS) assert.equal(text.split("\n").filter((l) => l.startsWith(`${key}:`)).length, 1);
  assert.ok(!text.includes("/Users"));
});

test("script exits non-zero and prints ERROR when defaults cannot run", { skip: process.platform !== "darwin" }, () => {
  const run = spawnSync(process.execPath, ["tools/mac/dock-reference.mjs"], {
    encoding: "utf8",
    env: { PATH: "/nonexistent" },
  });
  assert.notEqual(run.status, 0);
  assert.ok(!run.stdout.includes("factory default"));
});
