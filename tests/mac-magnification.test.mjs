import test from "node:test";
import assert from "node:assert/strict";
import fs from "node:fs";
import { fileURLToPath } from "node:url";
import path from "node:path";

const root = path.join(path.dirname(fileURLToPath(import.meta.url)), "..");
const dockSource = fs.readFileSync(path.join(root, "ui", "dock.js"), "utf8");
const schemaSource = fs.readFileSync(path.join(root, "src", "config_schema.rs"), "utf8");
const csvText = fs.readFileSync(path.join(root, "docs", "mac-reference", "magnification.csv"), "utf8");

const TOLERANCE = 0.05;
const REFERENCE = { tilesize: 46, largesize: 90 };
const PROPOSED = { max_scale: 1.94, magnify_radius: 273 };
const POMAR_MAX_SCALE_LIMIT = 2.5;
const MIN_SAMPLES = 30;

const falloffSource = dockSource.match(/function falloff\(distance, radius\) \{[\s\S]*?\n  \}/);
const targetExpression = dockSource.match(/const target = state\.active \? (.+?) : 1;/);
const gapMatch = dockSource.match(/const FULL_GAP = (\d+);/);
const defaultsMatch = schemaSource.match(/icon_size: (\d+),\s*max_scale: ([\d.]+),\s*magnify_radius: ([\d.]+),/);

test("dock.js still exposes the magnification curve this test reads", () => {
  assert.ok(falloffSource, "falloff function not found in ui/dock.js");
  assert.ok(targetExpression, "target scale expression not found in ui/dock.js");
  assert.ok(gapMatch, "FULL_GAP not found in ui/dock.js");
  assert.ok(defaultsMatch, "dock defaults not found in src/config_schema.rs");
});

const pomarScaleAt = new Function("max_scale", "magnify_radius", "distance", `${falloffSource[0]}\nreturn ${targetExpression[1]};`);
const pitchPx = Number(defaultsMatch[1]) + Number(gapMatch[1]);
const pomarDefaults = { max_scale: Number(defaultsMatch[2]), magnify_radius: Number(defaultsMatch[3]) };

function parseRows(text) {
  const [header, ...lines] = text.trim().split(/\r?\n/);
  const columns = header.split(",").map((name) => name.trim());
  return lines.map((line) => {
    const cells = line.split(",");
    const row = {};
    columns.forEach((name, index) => {
      row[name] = cells[index] === "" ? null : Number(cells[index]);
    });
    return row;
  });
}

const allRows = parseRows(csvText);
const rowsFor = (largesize) => allRows.filter((row) => row.tilesize === REFERENCE.tilesize && row.largesize === largesize);

function maxError(settings, rows, column) {
  let worst = { error: 0, offset: 0 };
  for (const row of rows) {
    if (row[column] === null) continue;
    const predicted = pomarScaleAt(settings.max_scale, settings.magnify_radius, Math.abs(row.offset_tiles) * pitchPx);
    const error = Math.abs(predicted - row[column]);
    if (error > worst.error) worst = { error, offset: row.offset_tiles };
  }
  return worst;
}

function bestFit(rows, column, maxScaleLimit) {
  let best = null;
  for (let maxScale = 1; maxScale <= maxScaleLimit + 1e-9; maxScale += 0.01) {
    for (let radiusTiles = 1; radiusTiles <= 6; radiusTiles += 0.02) {
      const settings = { max_scale: maxScale, magnify_radius: radiusTiles * pitchPx };
      const { error } = maxError(settings, rows, column);
      if (!best || error < best.error) best = { error, max_scale: maxScale, magnify_radius: settings.magnify_radius };
    }
  }
  return best;
}

test("CSV holds normalized samples from -4 to +4 tiles for each recorded setting", () => {
  for (const largesize of [90, 128]) {
    const rows = rowsFor(largesize);
    const offsets = rows.map((row) => row.offset_tiles);
    assert.ok(rows.length >= MIN_SAMPLES, `largesize ${largesize}: ${rows.length} samples`);
    assert.equal(Math.min(...offsets), -4);
    assert.equal(Math.max(...offsets), 4);
    for (const row of rows) {
      assert.ok(row.ax_scale !== null && row.ax_scale >= 0.99, `ax_scale at ${row.offset_tiles}`);
      assert.ok(row.samples >= 4, `samples at ${row.offset_tiles}`);
    }
  }
});

test("measured curve is symmetric around the pointer within 0.02 of scale", () => {
  for (const largesize of [90, 128]) {
    const rows = rowsFor(largesize);
    for (const row of rows.filter((r) => r.offset_tiles > 0)) {
      const mirror = rows.find((r) => r.offset_tiles === -row.offset_tiles);
      assert.ok(Math.abs(row.ax_scale - mirror.ax_scale) <= 0.02, `asymmetry at ${row.offset_tiles}`);
    }
  }
});

test("proposed max_scale and magnify_radius follow the measured curve within tolerance", () => {
  const rows = rowsFor(REFERENCE.largesize);
  const proposed = maxError(PROPOSED, rows, "ax_scale");
  const defaults = maxError(pomarDefaults, rows, "ax_scale");
  const fit = bestFit(rows, "ax_scale", POMAR_MAX_SCALE_LIMIT);
  console.log(`largesize ${REFERENCE.largesize}: max error proposed ${proposed.error.toFixed(4)} at ${proposed.offset} tiles, tolerance ${TOLERANCE}`);
  console.log(`largesize ${REFERENCE.largesize}: max error with current defaults ${JSON.stringify(pomarDefaults)} ${defaults.error.toFixed(4)} at ${defaults.offset} tiles`);
  console.log(`largesize ${REFERENCE.largesize}: best fit max_scale ${fit.max_scale.toFixed(2)} magnify_radius ${fit.magnify_radius.toFixed(0)} error ${fit.error.toFixed(4)}`);
  assert.ok(proposed.error <= TOLERANCE, `max error ${proposed.error} above ${TOLERANCE}`);
  assert.ok(fit.error <= proposed.error + 0.005, "a clearly better pair exists than the proposal");
  assert.ok(proposed.error < defaults.error, "proposal must beat the current defaults");
});

test("larger largesize is reported, not gated: Pomar cosine falloff cannot reach it", () => {
  const rows = rowsFor(128);
  const peak = Math.max(...rows.map((row) => row.ax_scale));
  const limited = bestFit(rows, "ax_scale", POMAR_MAX_SCALE_LIMIT);
  console.log(`largesize 128: measured peak ${peak.toFixed(3)}, best fit inside Pomar max_scale limit ${POMAR_MAX_SCALE_LIMIT} has error ${limited.error.toFixed(4)}`);
  assert.ok(peak > POMAR_MAX_SCALE_LIMIT, "measured peak should exceed the Pomar max_scale limit");
  assert.ok(limited.error > TOLERANCE, "expected the limit to be visible as an error above tolerance");
});

test("rendered scale column agrees with the AX scale where both exist", () => {
  const rows = rowsFor(REFERENCE.largesize).filter((row) => row.rendered_scale !== null);
  const differences = rows.map((row) => Math.abs(row.rendered_scale - row.ax_scale));
  const worst = Math.max(...differences);
  console.log(`largesize ${REFERENCE.largesize}: rendered vs AX max difference ${worst.toFixed(4)} over ${rows.length} samples`);
  assert.ok(rows.length >= 20);
  assert.ok(worst <= 0.06);
});
