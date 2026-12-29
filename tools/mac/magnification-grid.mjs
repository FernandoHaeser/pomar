import fs from "node:fs";
import { fileURLToPath } from "node:url";

export const REST_PITCH = 48;
export const GRID_HALF_STEPS = 16;
export const GRID_STEPS_PER_TILE = 4;
const AX_WINDOW = 0.3;
const RENDERED_WINDOW = 0.25;
const RENDERED_MIN_POINTS = 6;
const RENDERED_MIN_OFFSET = 0.75;
const AX_MIN_POINTS = 4;
const FAR_SCALE = 1.005;
const FAR_MIN_POINTS = 5;

export function collectObservations(rest, readings) {
  const observations = [];
  let dropped = 0;
  for (const reading of readings) {
    if (reading.tiles.length !== rest.length) {
      dropped++;
      continue;
    }
    const pointer = reading.pointer_x;
    let restPointer = null;
    reading.tiles.forEach((tile, index) => {
      if (restPointer === null && pointer >= tile.x && pointer <= tile.x + tile.w) {
        restPointer = rest[index].x + ((pointer - tile.x) / tile.w) * rest[index].w;
      }
    });
    if (restPointer === null) {
      dropped++;
      continue;
    }
    reading.tiles.forEach((tile, index) => {
      if (tile.sub !== "AXApplicationDockItem") return;
      const scale = tile.w / rest[index].w;
      observations.push({
        index,
        offset: (rest[index].x + rest[index].w / 2 - restPointer) / REST_PITCH,
        axScale: scale,
        height: tile.top === null || tile.top === undefined ? null : tile.y + tile.h - tile.top,
        far: scale < FAR_SCALE,
      });
    });
  }
  return { observations, dropped };
}

export function median(values) {
  const sorted = values.slice().sort((a, b) => a - b);
  const middle = sorted.length >> 1;
  return sorted.length % 2 ? sorted[middle] : (sorted[middle - 1] + sorted[middle]) / 2;
}

export function addRenderedScale(observations, tileCount) {
  const reference = new Map();
  for (let index = 0; index < tileCount; index++) {
    const heights = observations.filter((o) => o.index === index && o.far && o.height !== null).map((o) => o.height);
    if (heights.length >= FAR_MIN_POINTS) reference.set(index, median(heights));
  }
  for (const o of observations) {
    o.renderedScale = o.height !== null && reference.has(o.index) ? o.height / reference.get(o.index) : null;
  }
}

export function localLinear(points, at, half, minPoints) {
  const window = points.filter((p) => Math.abs(p.x - at) <= half);
  if (window.length < minPoints) return null;
  const n = window.length;
  const sx = window.reduce((a, p) => a + p.x, 0);
  const sy = window.reduce((a, p) => a + p.y, 0);
  const sxx = window.reduce((a, p) => a + p.x * p.x, 0);
  const sxy = window.reduce((a, p) => a + p.x * p.y, 0);
  const denominator = n * sxx - sx * sx;
  if (Math.abs(denominator) < 1e-9) return { value: sy / n, count: n };
  const slope = (n * sxy - sx * sy) / denominator;
  const intercept = (sy - slope * sx) / n;
  return { value: intercept + slope * at, count: n };
}

export function buildGrid(observations) {
  const rows = [];
  for (let step = -GRID_HALF_STEPS; step <= GRID_HALF_STEPS; step++) {
    const offset = step / GRID_STEPS_PER_TILE;
    const ax = localLinear(
      observations.map((o) => ({ x: o.offset, y: o.axScale })),
      offset,
      AX_WINDOW,
      AX_MIN_POINTS,
    );
    let rendered = null;
    if (Math.abs(offset) >= RENDERED_MIN_OFFSET) {
      const near = observations
        .filter((o) => o.renderedScale !== null && Math.abs(o.offset - offset) <= RENDERED_WINDOW)
        .map((o) => o.renderedScale);
      if (near.length >= RENDERED_MIN_POINTS) rendered = median(near);
    }
    rows.push({ offset, axScale: ax ? ax.value : null, renderedScale: rendered, samples: ax ? ax.count : 0 });
  }
  return rows;
}

export function formatRow(tilesize, largesize, row) {
  const format = (value) => (value === null ? "" : value.toFixed(4));
  return [tilesize, largesize, row.offset.toFixed(2), format(row.axScale), format(row.renderedScale), row.samples].join(",");
}

export const CSV_HEADER = "tilesize,largesize,offset_tiles,ax_scale,rendered_scale,samples";

function main(args) {
  const [restPath, tilesize, largesize, ...sweepPaths] = args;
  const rest = JSON.parse(fs.readFileSync(restPath, "utf8"));
  const observations = [];
  for (const sweepPath of sweepPaths) {
    const readings = JSON.parse(fs.readFileSync(sweepPath, "utf8"));
    observations.push(...collectObservations(rest, readings).observations);
  }
  addRenderedScale(observations, rest.length);
  for (const row of buildGrid(observations)) console.log(formatRow(tilesize, largesize, row));
}

if (process.argv[1] === fileURLToPath(import.meta.url)) main(process.argv.slice(2));
