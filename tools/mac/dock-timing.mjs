import { spawn, execFileSync, spawnSync } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { fileURLToPath } from "node:url";

export const ONSET_FRACTION = 0.05;
export const SETTLED_FRACTION = 0.95;
export const PUSH_SECONDS = 3.0;
const UI_X_FROM = 330;
const UI_X_TO = 1200;
const CROP_POINTS = 140;

export function meanAbsDiff(a, b, width, box) {
  let sum = 0;
  let count = 0;
  for (let y = box.y0; y < box.y1; y++) {
    const base = y * width;
    for (let x = box.x0; x < box.x1; x++) {
      sum += Math.abs(a[base + x] - b[base + x]);
      count++;
    }
  }
  return sum / count;
}

export function median(values) {
  const sorted = values.slice().sort((a, b) => a - b);
  const middle = sorted.length >> 1;
  return sorted.length % 2 ? sorted[middle] : (sorted[middle - 1] + sorted[middle]) / 2;
}

export function firstIndex(times, series, fromTime, predicate) {
  for (let i = 0; i < series.length; i++) if (times[i] >= fromTime && predicate(series[i])) return i;
  return -1;
}

export function bracket(times, index) {
  return { at: times[index], before: index > 0 ? times[index - 1] : null };
}

export function analyzeEdgeVideo(frames, times, width, height, kind) {
  const box = kind === "bottom"
    ? { x0: UI_X_FROM, x1: UI_X_TO, y0: height - 72, y1: height }
    : { x0: UI_X_FROM, x1: UI_X_TO, y0: 0, y1: 40 };
  const series = frames.map((f) => meanAbsDiff(f, frames[0], width, box));
  const peak = Math.max(...series);
  const plateau = median(series.filter((v) => v >= 0.9 * peak));
  const up = (v) => v >= SETTLED_FRACTION * plateau;
  const down = (v) => v <= ONSET_FRACTION * plateau;
  const settled = series.findIndex(up);
  let lastUp = series.length - 1;
  while (lastUp > 0 && !up(series[lastUp])) lastUp--;
  let onset = settled;
  while (onset > 0 && !down(series[onset - 1])) onset--;
  let hideEnd = lastUp + 1;
  while (hideEnd < series.length - 1 && !down(series[hideEnd])) hideEnd++;
  const gap = (i) => (i > 0 ? times[i] - times[i - 1] : 0);
  return {
    plateau,
    reveal_duration_ms: Math.round((times[settled] - times[onset]) * 1000),
    hide_duration_ms: Math.round((times[hideEnd] - times[lastUp + 1]) * 1000),
    frame_gap_max_ms: Math.round(Math.max(gap(settled), gap(onset), gap(hideEnd), gap(lastUp + 1)) * 1000),
  };
}

export function analyzeAx(payload) {
  const { marks, samples } = payload;
  const hidden = samples[0][1];
  const sampleAfter = (from, predicate) => samples.find((s) => s[0] >= from && predicate(s[1]));
  const revealOnset = sampleAfter(marks.jump, (y) => y < hidden - 0.5);
  const shown = samples.filter((s) => s[0] > marks.back - 500 && s[0] <= marks.back).map((s) => s[1]);
  const shownY = median(shown);
  const revealEnd = sampleAfter(marks.jump, (y) => y <= shownY + 0.5);
  const hideOnset = sampleAfter(marks.back, (y) => y > shownY + 0.5);
  const hideEnd = sampleAfter(marks.back, (y) => y >= hidden - 0.5);
  const travel = hidden - shownY;
  const crossing = (from, predicate) => samples.find((x) => x[0] >= from && predicate(x[1]));
  const revealFrom = crossing(marks.jump, (y) => y <= hidden - ONSET_FRACTION * travel);
  const revealTo = crossing(marks.jump, (y) => y <= hidden - SETTLED_FRACTION * travel);
  const hideFrom = crossing(marks.back, (y) => y >= shownY + ONSET_FRACTION * travel);
  const hideTo = crossing(marks.back, (y) => y >= shownY + SETTLED_FRACTION * travel);
  const changes = samples.filter((s, i) => i > 0 && s[1] !== samples[i - 1][1]);
  const steps = [];
  for (let i = 1; i < changes.length; i++) steps.push(changes[i][0] - changes[i - 1][0]);
  return {
    ax_reveal_delay_ms: Math.round(revealOnset[0] - marks.jump),
    ax_reveal_duration_ms: Math.round(revealEnd[0] - revealOnset[0]),
    ax_hide_delay_ms: Math.round(hideOnset[0] - marks.back),
    ax_hide_duration_ms: Math.round(hideEnd[0] - hideOnset[0]),
    ax_reveal_5_95_ms: Math.round(revealTo[0] - revealFrom[0]),
    ax_hide_5_95_ms: Math.round(hideTo[0] - hideFrom[0]),
    ax_sample_step_ms: Math.round(median(steps) * 10) / 10,
    ax_hidden_y: hidden,
    ax_shown_y: shownY,
  };
}

function frameTimes(file) {
  const out = execFileSync("ffprobe", ["-v", "error", "-select_streams", "v", "-show_entries", "frame=pts_time", "-of", "csv=p=0", file], { encoding: "utf8" });
  return out.split("\n").map((l) => l.replace(",", "").trim()).filter(Boolean).map(Number);
}

function frameData(file, width, height) {
  const result = spawnSync("ffmpeg", ["-v", "error", "-i", file, "-fps_mode", "passthrough", "-vf", `scale=${width}:${height},format=gray`, "-f", "rawvideo", "pipe:1"], { maxBuffer: 1 << 30 });
  const bytes = width * height;
  const frames = [];
  for (let offset = 0; offset + bytes <= result.stdout.length; offset += bytes) frames.push(new Uint8Array(result.stdout.subarray(offset, offset + bytes)));
  return frames;
}

function runEvents(eventsBinary, name) {
  return new Promise((resolve) => {
    const child = spawn(eventsBinary, [name], { stdio: ["ignore", "pipe", "ignore"] });
    let out = "";
    child.stdout.on("data", (chunk) => (out += chunk));
    child.on("close", () => resolve(out));
  });
}

async function record(scenario, eventsBinary, screen) {
  const kind = scenario === "edge-top" ? "top" : "bottom";
  await runEvents(eventsBinary, kind === "top" ? "park-top" : "park-bottom");
  const total = 12;
  const file = path.join(os.tmpdir(), `pomar-dock-timing-${process.pid}.mov`);
  const y = kind === "bottom" ? screen.height - CROP_POINTS : 0;
  const capture = spawn("/usr/sbin/screencapture", ["-x", "-C", "-v", "-V", String(total), `-R${0},${y},${screen.width},${CROP_POINTS}`, file], { stdio: "ignore" });
  const done = new Promise((resolve) => capture.on("close", resolve));
  await new Promise((resolve) => setTimeout(resolve, 1500));
  const eventsOutput = await runEvents(eventsBinary, scenario);
  await done;
  const times = frameTimes(file);
  const frames = frameData(file, screen.width, CROP_POINTS);
  fs.rmSync(file, { force: true });
  return { frames, times, kind, width: screen.width, height: CROP_POINTS, eventsOutput };
}

async function main(args) {
  const [scenario, eventsBinary, runs, widthArg, heightArg] = args;
  const screen = { width: Number(widthArg), height: Number(heightArg) };
  for (let run = 0; run < Number(runs || 3); run++) {
    const { frames, times, kind, width, height, eventsOutput } = await record(scenario, eventsBinary, screen);
    let summary = analyzeEdgeVideo(frames, times, width, height, kind);
    if (scenario === "edge-bottom") summary = { ...analyzeAx(JSON.parse(eventsOutput)), ...summary };
    console.log(JSON.stringify({ run, frames: frames.length, ...summary }));
    execFileSync("sleep", ["3"]);
  }
}

if (process.argv[1] === fileURLToPath(import.meta.url)) main(process.argv.slice(2));
