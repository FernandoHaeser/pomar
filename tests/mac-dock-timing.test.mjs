import test from "node:test";
import assert from "node:assert/strict";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { spawnSync } from "node:child_process";
import { fileURLToPath } from "node:url";
import { analyzeAx, analyzeEdgeVideo, median } from "../tools/mac/dock-timing.mjs";
import { buildGrid, collectObservations, localLinear } from "../tools/mac/magnification-grid.mjs";

const WIDTH = 1512;
const HEIGHT = 140;

function flatFrame(level) {
  return new Uint8Array(WIDTH * HEIGHT).fill(level);
}

function stepTimes(count, step) {
  return Array.from({ length: count }, (_, i) => i * step);
}

test("median handles odd and even lengths", () => {
  assert.equal(median([3, 1, 2]), 2);
  assert.equal(median([4, 1, 2, 3]), 2.5);
});

test("video analysis reports reveal and hide durations from the diff series", () => {
  const levels = [0, 0, 0, 20, 40, 60, 80, 100, 100, 100, 100, 80, 60, 40, 20, 0, 0];
  const frames = levels.map(flatFrame);
  const times = stepTimes(levels.length, 0.02);
  const result = analyzeEdgeVideo(frames, times, WIDTH, HEIGHT, "bottom");
  assert.equal(result.reveal_duration_ms, 80);
  assert.equal(result.hide_duration_ms, 80);
});

test("AX analysis reads delays and durations from the position samples", () => {
  const samples = [];
  const jump = 1000;
  const back = 4000;
  for (let t = 0; t <= 6000; t += 10) {
    let y = 982;
    if (t >= jump + 200 && t < jump + 400) y = 982 - (70 * (t - jump - 200)) / 200;
    else if (t >= jump + 400 && t < back + 20) y = 912;
    else if (t >= back + 20 && t < back + 220) y = 912 + (70 * (t - back - 20)) / 200;
    samples.push([t, y]);
  }
  const result = analyzeAx({ marks: { jump, back }, samples });
  assert.equal(result.ax_reveal_delay_ms, 210);
  assert.ok(Math.abs(result.ax_reveal_duration_ms - 190) <= 10);
  assert.equal(result.ax_hide_delay_ms, 30);
  assert.ok(Math.abs(result.ax_hide_duration_ms - 190) <= 10);
  assert.equal(result.ax_hidden_y, 982);
  assert.equal(result.ax_shown_y, 912);
});

test("grid keeps only readings with the same tile count as the rest layout", () => {
  const rest = [{ x: 0, y: 0, w: 48, h: 60, sub: "AXApplicationDockItem" }, { x: 48, y: 0, w: 48, h: 60, sub: "AXApplicationDockItem" }];
  const good = { pointer_x: 48, tiles: [{ x: 0, y: 0, w: 96, h: 120, sub: "AXApplicationDockItem", top: null }, { x: 96, y: 0, w: 48, h: 60, sub: "AXApplicationDockItem", top: null }] };
  const bad = { pointer_x: 48, tiles: [good.tiles[0]] };
  const { observations, dropped } = collectObservations(rest, [good, bad]);
  assert.equal(dropped, 1);
  assert.equal(observations.length, 2);
  assert.equal(observations[0].axScale, 2);
  assert.ok(Math.abs(observations[0].offset) < 1e-9);
  assert.equal(observations[1].axScale, 1);
});

test("local linear fit recovers a line and refuses sparse windows", () => {
  const points = Array.from({ length: 11 }, (_, i) => ({ x: i * 0.1, y: 1 + 2 * i * 0.1 }));
  const fit = localLinear(points, 0.5, 0.3, 4);
  assert.ok(Math.abs(fit.value - 2) < 1e-9);
  assert.equal(localLinear(points, 5, 0.3, 4), null);
});

test("grid has 33 offsets from -4 to +4 tiles", () => {
  const observations = Array.from({ length: 400 }, (_, i) => ({ offset: -5 + (i / 399) * 10, axScale: 1, renderedScale: null }));
  const rows = buildGrid(observations);
  assert.equal(rows.length, 33);
  assert.equal(rows[0].offset, -4);
  assert.equal(rows[32].offset, 4);
});

test("video analysis rejects a recording with no change", () => {
  const frames = Array.from({ length: 10 }, () => flatFrame(7));
  assert.throws(() => analyzeEdgeVideo(frames, stepTimes(10, 0.02), WIDTH, HEIGHT, "bottom"), /no reveal/);
});

test("video analysis rejects a recording that ends before the hide completes", () => {
  const levels = [0, 0, 20, 60, 100, 100, 100, 100];
  const frames = levels.map(flatFrame);
  assert.throws(() => analyzeEdgeVideo(frames, stepTimes(levels.length, 0.02), WIDTH, HEIGHT, "bottom"), /hide/);
});

test("video analysis rejects mismatched, short or misordered recordings", () => {
  const frames = [flatFrame(0), flatFrame(50), flatFrame(0)];
  assert.throws(() => analyzeEdgeVideo(frames, [0, 0.1], WIDTH, HEIGHT, "bottom"), /unreadable/);
  assert.throws(() => analyzeEdgeVideo([flatFrame(0)], [0], WIDTH, HEIGHT, "bottom"), /unreadable/);
  assert.throws(() => analyzeEdgeVideo(frames, [0, 0.2, 0.1], WIDTH, HEIGHT, "bottom"), /timestamps/);
  assert.throws(() => analyzeEdgeVideo(frames, [0, Number.NaN, 0.2], WIDTH, HEIGHT, "bottom"), /timestamps/);
});

test("AX analysis rejects samples with no reveal", () => {
  const samples = Array.from({ length: 50 }, (_, i) => [i * 10, 982]);
  assert.throws(() => analyzeAx({ marks: { jump: 100, back: 300 }, samples }), /no complete reveal/);
  assert.throws(() => analyzeAx({ marks: {}, samples }), /unreadable/);
});

test("CLI exits non-zero and prints no numbers when the recording is unreadable", { skip: process.platform === "win32" }, () => {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), "pomar-timing-test-"));
  try {
    const capture = path.join(dir, "capture.sh");
    const events = path.join(dir, "events.sh");
    fs.writeFileSync(capture, '#!/bin/sh\nfor last; do :; done\necho not a video > "$last"\n', { mode: 0o755 });
    fs.writeFileSync(events, "#!/bin/sh\nexit 0\n", { mode: 0o755 });
    const tool = path.join(path.dirname(fileURLToPath(import.meta.url)), "..", "tools", "mac", "dock-timing.mjs");
    const result = spawnSync(process.execPath, [tool, "edge-top", events, "2", "1512", "982"], {
      encoding: "utf8",
      env: { ...process.env, DOCK_TIMING_SCREENCAPTURE: capture },
    });
    assert.notEqual(result.status, 0);
    assert.equal(result.stdout, "");
    assert.match(result.stderr, /unreadable recording/);
  } finally {
    fs.rmSync(dir, { recursive: true, force: true });
  }
});

test("CLI rejects bad arguments before recording", () => {
  const tool = path.join(path.dirname(fileURLToPath(import.meta.url)), "..", "tools", "mac", "dock-timing.mjs");
  const result = spawnSync(process.execPath, [tool, "bogus", "x", "1", "1512", "982"], { encoding: "utf8" });
  assert.notEqual(result.status, 0);
  assert.equal(result.stdout, "");
});
