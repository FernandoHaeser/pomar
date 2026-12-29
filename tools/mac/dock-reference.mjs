import { execFileSync } from "node:child_process";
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

export function describeKey(key, raw) {
  if (raw === null || raw === undefined) {
    return { key, present: false, value: "absent = factory default" };
  }
  const value = normalizeValue(raw);
  if (value === null) {
    return { key, present: true, value: "present, value withheld" };
  }
  return { key, present: true, value };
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
  const match = text.match(/Resolution:\s*(\d+)\s*x\s*(\d+)\s*(Retina)?/i);
  if (!match) return { pixels: "unknown", scale: "unknown" };
  return {
    pixels: `${match[1]}x${match[2]}`,
    scale: match[3] ? "2x" : "1x",
  };
}

export function renderReport({ system, display, keys }) {
  const lines = [
    `os: ${system.product} ${system.version} (${system.build})`,
    `display_pixels: ${display.pixels}`,
    `display_scale: ${display.scale}`,
  ];
  for (const entry of keys) lines.push(`${entry.key}: ${entry.value}`);
  return lines.join("\n");
}

function readDockKey(key) {
  try {
    return execFileSync("defaults", ["read", "com.apple.dock", key], {
      encoding: "utf8",
      stdio: ["ignore", "pipe", "ignore"],
    });
  } catch {
    return null;
  }
}

function run(command, args) {
  return execFileSync(command, args, { encoding: "utf8", stdio: ["ignore", "pipe", "ignore"] });
}

export function collect() {
  return {
    system: parseVersion(run("sw_vers", [])),
    display: parseDisplay(run("system_profiler", ["SPDisplaysDataType"])),
    keys: DOCK_KEYS.map((key) => describeKey(key, readDockKey(key))),
  };
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  if (process.platform !== "darwin") {
    process.stderr.write("dock-reference runs on macOS only\n");
    process.exit(1);
  }
  process.stdout.write(`${renderReport(collect())}\n`);
}
