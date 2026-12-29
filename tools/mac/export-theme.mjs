import { spawnSync } from "node:child_process";
import { existsSync, mkdirSync, readFileSync, readdirSync, writeFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

export const FORMAT_VERSION = 1;
export const MAX_APPS = 64;
export const MAX_LABEL_CHARS = 64;
export const DEFAULT_NAME = "Mac Dock";
export const MAC_DEFAULT_TILE_SIZE = 64;
export const FINDER = { label: "Finder", source_id: "com.apple.finder" };

const NAME_PATTERN = /^[A-Za-z0-9][A-Za-z0-9 ._-]{0,47}$/;
const SOURCE_ID_PATTERN = /^[A-Za-z0-9][A-Za-z0-9._-]{0,127}$/;
const FORBIDDEN_LABEL_CHARS =
  /[\u0000-\u001f\u007f-\u009f\u2028\u2029\u061c\u200e\u200f\u202a-\u202e\u2066-\u2069/\\<>]/g;
const POSITIONS = new Set(["bottom", "left", "right"]);

export class ExportError extends Error {}

function repoRoot() {
  return resolve(dirname(fileURLToPath(import.meta.url)), "..", "..");
}

const clamp = (value, low, high) => Math.min(high, Math.max(low, value));
const isNumber = (value) => typeof value === "number" && Number.isFinite(value);

function toBoolean(value) {
  if (typeof value === "boolean") return value;
  if (value === 0 || value === 1) return value === 1;
  return null;
}

export function validateName(name) {
  if (typeof name !== "string" || !NAME_PATTERN.test(name)) {
    throw new ExportError(
      "name must be 1 to 48 characters: start with a letter or digit, then letters, digits, space, '.', '_' or '-'",
    );
  }
  return name;
}

export function slugify(name) {
  return validateName(name).toLowerCase().replace(/ +/g, "-");
}

export function buildDock(prefs) {
  const dock = {};
  const notes = [];
  const tilesize = prefs.tilesize;
  if (isNumber(tilesize)) dock.icon_size = clamp(Math.round(tilesize), 24, 128);
  const magnification = toBoolean(prefs.magnification);
  if (magnification !== null) dock.magnify = magnification;
  if (magnification === true && isNumber(prefs.largesize)) {
    const base = isNumber(tilesize) && tilesize > 0 ? tilesize : MAC_DEFAULT_TILE_SIZE;
    dock.max_scale = clamp(Math.round((prefs.largesize / base) * 100) / 100, 1, 2.5);
  }
  if (prefs.orientation !== undefined) {
    if (POSITIONS.has(prefs.orientation)) dock.position = prefs.orientation;
    else notes.push("orientation not exported: unsupported value");
  }
  const autoHide = toBoolean(prefs.autohide);
  if (autoHide !== null) dock.auto_hide = autoHide;
  if (isNumber(prefs["autohide-delay"])) {
    dock.auto_hide_delay_ms = clamp(Math.round(prefs["autohide-delay"] * 1000), 0, 2000);
  }
  const indicators = toBoolean(prefs["show-process-indicators"]);
  if (indicators !== null) dock.show_indicators = indicators;
  return { dock, notes };
}

export function cleanLabel(raw) {
  if (typeof raw !== "string") return "";
  return [...raw.replace(FORBIDDEN_LABEL_CHARS, "").trim()].slice(0, MAX_LABEL_CHARS).join("").trim();
}

export function buildApps(persistentApps, { includeFinder = true } = {}) {
  const candidates = [];
  if (includeFinder) candidates.push({ ...FINDER });
  const skipped = [];
  for (const entry of Array.isArray(persistentApps) ? persistentApps : []) {
    if (entry && typeof entry === "object" && entry["tile-type"] !== undefined && entry["tile-type"] !== "file-tile") continue;
    const tile = entry && typeof entry === "object" ? entry["tile-data"] : null;
    const sourceId = tile ? tile["bundle-identifier"] : undefined;
    const label = tile ? cleanLabel(tile["file-label"]) : "";
    if (typeof sourceId !== "string" || !SOURCE_ID_PATTERN.test(sourceId)) {
      skipped.push({ label: label || "(unnamed)", reason: "no_valid_bundle_identifier" });
      continue;
    }
    if (!label) {
      skipped.push({ label: sourceId, reason: "no_valid_label" });
      continue;
    }
    candidates.push({ label, source_id: sourceId });
  }
  const apps = [];
  const seen = new Set();
  for (const candidate of candidates) {
    const key = candidate.source_id.toLowerCase();
    if (seen.has(key)) {
      skipped.push({ label: candidate.label, reason: "duplicate_source_id" });
      continue;
    }
    if (apps.length >= MAX_APPS) {
      skipped.push({ label: candidate.label, reason: "too_many_apps" });
      continue;
    }
    seen.add(key);
    apps.push({ label: candidate.label, source_id: candidate.source_id, order: apps.length });
  }
  return { apps, skipped };
}

export function buildTheme({ name = DEFAULT_NAME, prefs = {}, persistentApps = [], includeFinder = true } = {}) {
  validateName(name);
  const { dock, notes } = buildDock(prefs);
  const { apps, skipped } = buildApps(persistentApps, { includeFinder });
  const theme = { format_version: FORMAT_VERSION, name };
  if (Object.keys(dock).length > 0) theme.dock = dock;
  theme.apps = apps;
  return { theme, skipped, notes };
}

export function serializeTheme(theme) {
  return `${JSON.stringify(theme, null, 2)}\n`;
}

export function writeBundle(outDir, theme) {
  if (existsSync(outDir)) {
    if (readdirSync(outDir).length > 0) throw new ExportError(`output folder is not empty: ${outDir}`);
  } else {
    mkdirSync(outDir, { recursive: true });
  }
  writeFileSync(join(outDir, "theme.json"), serializeTheme(theme), { flag: "wx" });
}

export const PREF_KEYS = [
  "tilesize",
  "largesize",
  "magnification",
  "orientation",
  "autohide",
  "autohide-delay",
  "show-process-indicators",
];

export function parseRaw(text) {
  const value = String(text).trim();
  if (value === "true") return true;
  if (value === "false") return false;
  if (/^-?\d+(\.\d+)?$/.test(value)) return Number(value);
  return value;
}

const ABSENT_KEY = /No value at that key path/;
const COMMAND_TIMEOUT_MS = 10000;
const VALIDATOR_TIMEOUT_MS = 600000;

export function classifyRun(result, label) {
  if (result.error) {
    throw new ExportError(`${label} could not run: ${result.error.code || result.error.message}`);
  }
  if (result.signal) throw new ExportError(`${label} was stopped (${result.signal}, possibly a timeout)`);
  if (result.status === 0) return { kind: "value", stdout: String(result.stdout ?? "") };
  const stderr = String(result.stderr ?? "");
  if (result.status === 1 && ABSENT_KEY.test(stderr)) return { kind: "absent" };
  const firstLine = stderr.split("\n").find((line) => line.trim()) ?? "no message";
  throw new ExportError(`${label} failed (exit ${result.status}): ${firstLine.trim()}`);
}

function extractRaw(spawn, plistText, keyPath) {
  const result = spawn("plutil", ["-extract", keyPath, "raw", "-o", "-", "-"], {
    input: plistText,
    encoding: "utf8",
    timeout: COMMAND_TIMEOUT_MS,
  });
  const outcome = classifyRun(result, `plutil -extract ${keyPath}`);
  return outcome.kind === "absent" ? null : outcome.stdout;
}

export function collect({ spawn = spawnSync } = {}) {
  const exported = classifyRun(
    spawn("defaults", ["export", "com.apple.dock", "-"], { encoding: "utf8", timeout: COMMAND_TIMEOUT_MS }),
    "defaults export com.apple.dock",
  );
  if (exported.kind !== "value" || !exported.stdout.trim()) {
    throw new ExportError("defaults export com.apple.dock returned no data");
  }
  const plistText = exported.stdout;
  const prefs = {};
  for (const key of PREF_KEYS) {
    const raw = extractRaw(spawn, plistText, key);
    if (raw !== null) prefs[key] = parseRaw(raw);
  }
  const countText = extractRaw(spawn, plistText, "persistent-apps");
  if (countText === null) return { prefs, persistentApps: [] };
  const count = Number(countText.trim());
  if (!Number.isInteger(count) || count < 0) throw new ExportError("persistent-apps is not a list");
  const persistentApps = [];
  for (let index = 0; index < Math.min(count, 256); index += 1) {
    const base = `persistent-apps.${index}`;
    const tileType = extractRaw(spawn, plistText, `${base}.tile-type`);
    const bundleIdentifier = extractRaw(spawn, plistText, `${base}.tile-data.bundle-identifier`);
    const label = extractRaw(spawn, plistText, `${base}.tile-data.file-label`);
    const tile = {};
    if (bundleIdentifier !== null) tile["bundle-identifier"] = bundleIdentifier.trim();
    if (label !== null) tile["file-label"] = label.trim();
    persistentApps.push({ "tile-type": tileType === null ? undefined : tileType.trim(), "tile-data": tile });
  }
  return { prefs, persistentApps };
}

export function validateWithCore(text, { spawn = spawnSync, cwd = repoRoot() } = {}) {
  const env = { ...process.env, PATH: `${process.env.HOME ?? ""}/.cargo/bin:${process.env.PATH ?? ""}` };
  const result = spawn("cargo", ["run", "--quiet", "--locked", "-p", "pomar-core", "--bin", "validate_theme"], {
    input: text,
    encoding: "utf8",
    timeout: VALIDATOR_TIMEOUT_MS,
    cwd,
    env,
  });
  if (result.error || result.signal || (result.status !== 0 && result.status !== 1)) {
    const reason = result.error ? result.error.code || result.error.message : result.signal || `exit ${result.status}`;
    throw new ExportError(`could not run the pomar-core validator (${reason}); nothing was written`);
  }
  if (result.status === 1) {
    throw new ExportError(`pomar-core rejected the bundle: ${String(result.stderr).trim()}; nothing was written`);
  }
}

export function parseArgs(argv) {
  const options = { name: DEFAULT_NAME, out: null, input: null, includeFinder: true };
  for (let index = 0; index < argv.length; index += 1) {
    const arg = argv[index];
    const value = () => {
      index += 1;
      if (index >= argv.length) throw new ExportError(`${arg} needs a value`);
      return argv[index];
    };
    if (arg === "--name") options.name = value();
    else if (arg === "--out") options.out = value();
    else if (arg === "--input") options.input = value();
    else if (arg === "--no-finder") options.includeFinder = false;
    else throw new ExportError(`unknown option ${arg}`);
  }
  return options;
}

export function renderReport({ outDir, theme, skipped, notes }) {
  const lines = [
    `bundle: ${outDir}`,
    `name: ${theme.name}`,
    `dock fields: ${Object.keys(theme.dock ?? {}).length}`,
    `apps exported: ${theme.apps.length}`,
    `apps skipped: ${skipped.length}`,
  ];
  for (const entry of skipped) lines.push(`  skipped ${entry.label}: ${entry.reason}`);
  for (const note of notes) lines.push(`  note: ${note}`);
  lines.push("icons are not exported: Pomar takes them from each app exe on Windows or uses the glass glyph");
  return lines.join("\n");
}

export function run(argv, deps = {}) {
  const { collect: collectData = collect, buildTheme: build = buildTheme, validate = validateWithCore } = deps;
  const options = parseArgs(argv);
  const outDir = resolve(options.out ?? join(repoRoot(), "themes", "local", slugify(options.name)));
  const source = options.input ? JSON.parse(readFileSync(options.input, "utf8")) : collectData();
  const built = build({
    name: options.name,
    prefs: source.prefs,
    persistentApps: source.persistentApps,
    includeFinder: options.includeFinder,
  });
  validate(serializeTheme(built.theme));
  writeBundle(outDir, built.theme);
  return renderReport({ outDir, ...built });
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  if (process.platform !== "darwin" && !process.argv.includes("--input")) {
    process.stderr.write("export-theme reads the macOS Dock: run it on a Mac, or pass --input <file>\n");
    process.exit(1);
  }
  try {
    process.stdout.write(`${run(process.argv.slice(2))}\n`);
  } catch (error) {
    if (!(error instanceof ExportError)) throw error;
    process.stderr.write(`${error.message}\n`);
    process.exit(2);
  }
}
