import { execFileSync, spawnSync } from "node:child_process";
import { fileURLToPath } from "node:url";

export const DOCK_KEYS = [
  "tilesize",
  "largesize",
  "magnification",
  "orientation",
  "autohide",
  "autohide-delay",
  "autohide-time-modifier",
  "mineffect",
  "launchanim",
  "show-recents",
];

const SAFE_VALUE = /^[A-Za-z0-9.\-]{1,24}$/;

export function normalizeValue(raw) {
  const value = String(raw).trim();
  return SAFE_VALUE.test(value) ? value : null;
}

export function classifyRead(result) {
  if (result.error) return { kind: "error", reason: result.error.code || "spawn failed" };
  if (result.status === 0) return { kind: "value", raw: result.stdout };
  const stderr = String(result.stderr || "");
  if (result.status === 1 && /does not exist/.test(stderr)) return { kind: "absent" };
  return { kind: "error", reason: `exit ${result.status}` };
}

export function describeKey(key, read) {
  if (read.kind === "absent") {
    return { key, present: false, failed: false, value: "absent = factory default" };
  }
  if (read.kind === "error") {
    return { key, present: null, failed: true, value: `ERROR (${read.reason}), not a default` };
  }
  const value = normalizeValue(read.raw);
  if (value === null) {
    return { key, present: true, failed: false, value: "present, value withheld" };
  }
  return { key, present: true, failed: false, value };
}

export function parseVersion(text) {
  const field = (name) => {
    const match = text.match(new RegExp(`^${name}:\\s*(.+)$`, "m"));
    return match ? match[1].trim() : "unknown";
  };
  return {
    product: field("ProductName"),
    version: field("ProductVersion"),
    build: field("BuildVersion"),
  };
}

export function parseDisplay(text) {
  const match = text.match(/Resolution:\s*(\d+)\s*x\s*(\d+)/i);
  return { panel_pixels: match ? `${match[1]}x${match[2]}` : "unknown" };
}

export function parseScreen(text) {
  let data;
  try {
    data = JSON.parse(text);
  } catch {
    return { points: "unknown", scale: "unknown", max_fps: "unknown" };
  }
  const number = (value) => (Number.isFinite(Number(value)) && Number(value) > 0 ? Number(value) : null);
  const width = number(data.w);
  const height = number(data.h);
  const scale = number(data.scale);
  const fps = number(data.fps);
  return {
    points: width && height ? `${width}x${height}` : "unknown",
    scale: scale ? `${scale}x` : "unknown",
    max_fps: fps ? String(fps) : "unknown",
  };
}

export function renderReport({ system, display, screen, keys }) {
  const lines = [
    `os: ${system.product} ${system.version} (${system.build})`,
    `display_panel_pixels: ${display.panel_pixels}`,
    `main_screen_points: ${screen.points}`,
    `main_screen_backing_scale: ${screen.scale}`,
    `main_screen_max_fps: ${screen.max_fps}`,
  ];
  for (const entry of keys) lines.push(`${entry.key}: ${entry.value}`);
  return lines.join("\n");
}

function readDockKey(key) {
  return classifyRead(
    spawnSync("defaults", ["read", "com.apple.dock", key], { encoding: "utf8", timeout: 10000 }),
  );
}

const SCREEN_SCRIPT =
  'ObjC.import("AppKit"); const s = $.NSScreen.mainScreen; JSON.stringify({ w: s.frame.size.width, h: s.frame.size.height, scale: s.backingScaleFactor, fps: s.maximumFramesPerSecond })';

function readScreen() {
  const result = spawnSync("osascript", ["-l", "JavaScript", "-e", SCREEN_SCRIPT], { encoding: "utf8", timeout: 10000 });
  return parseScreen(result.status === 0 ? result.stdout : "");
}

function run(command, args) {
  return execFileSync(command, args, { encoding: "utf8", stdio: ["ignore", "pipe", "ignore"] });
}

export function collect() {
  return {
    system: parseVersion(run("sw_vers", [])),
    display: parseDisplay(run("system_profiler", ["SPDisplaysDataType"])),
    screen: readScreen(),
    keys: DOCK_KEYS.map((key) => describeKey(key, readDockKey(key))),
  };
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  if (process.platform !== "darwin") {
    process.stderr.write("dock-reference runs on macOS only\n");
    process.exit(1);
  }
  const report = collect();
  process.stdout.write(`${renderReport(report)}\n`);
  if (report.keys.some((entry) => entry.failed)) process.exit(2);
}
