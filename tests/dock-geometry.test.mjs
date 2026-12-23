import test from "node:test";
import assert from "node:assert/strict";
import { createRequire } from "node:module";

const require = createRequire(import.meta.url);
const geometry = require("../ui/dock-geometry.js");

function seededRandom(seed) {
  let state = seed;
  return () => {
    state = (state * 1664525 + 1013904223) % 4294967296;
    return state / 4294967296;
  };
}

test("dot follows the icon center for every scale and shift", () => {
  const random = seededRandom(7);
  for (let run = 0; run < 500; run++) {
    const count = 3 + Math.floor(random() * 9);
    const extras = Array.from({ length: count }, () => random() * 40);
    const shifts = geometry.layoutShifts(extras, 24);
    shifts.forEach((shift, index) => {
      const slotCenter = 100 + index * 60;
      assert.equal(geometry.dotCenter(slotCenter, shift), geometry.iconCenter(slotCenter, shift));
    });
  }
});

test("dot translate matches the icon translate on both axes", () => {
  assert.equal(geometry.dotTranslate(12.345, 1.4, false), "12.35px 0");
  assert.equal(geometry.dotTranslate(-7, 1.2, true), "0 -7.00px");
  assert.match(geometry.iconTransform(12.345, 1.4, false), /^translateX\(12\.35px\) scale\(1\.4000\)$/);
  assert.match(geometry.iconTransform(-7, 1.2, true), /^translateY\(-7\.00px\) scale\(1\.2000\)$/);
});

test("rest state clears both transforms", () => {
  assert.equal(geometry.iconTransform(0, 1, false), "");
  assert.equal(geometry.dotTranslate(0.01, 1, false), "");
});

test("shifts are symmetric around the row center and bounded by the side margin", () => {
  const extras = [0, 10, 40, 10, 0];
  const shifts = geometry.layoutShifts(extras, 24);
  assert.ok(Math.abs(shifts[0] + shifts[4]) < 1e-9);
  assert.ok(Math.abs(shifts[1] + shifts[3]) < 1e-9);
  shifts.forEach((shift) => assert.ok(Math.abs(shift) <= 22 + 1e-9));
  assert.deepEqual(geometry.layoutShifts([0, 0, 0], 24), [0, 0, 0]);
});

test("glassGrowth is zero while icons keep their margin and grows past it", () => {
  assert.deepEqual(geometry.glassGrowth(0, 400, 14, 386, 10), { before: 0, after: 0 });
  assert.deepEqual(geometry.glassGrowth(0, 400, -9, 412, 10), { before: 19, after: 22 });
});

test("fitIconSize keeps the size while items fit and shrinks proportionally past the limit", () => {
  assert.deepEqual(geometry.fitIconSize(5, 56, 16, 40, 1800, 16), { icon: 56, gap: 16 });
  const fit = geometry.fitIconSize(30, 56, 16, 40, 1700, 16);
  assert.ok(fit.icon < 56 && fit.icon >= 16);
  assert.ok(40 + 30 * (fit.icon + fit.gap) <= 1700);
  assert.ok(Math.abs(fit.gap / fit.icon - 16 / 56) < 0.05);
});

test("fitIconSize never goes below the minimum and ignores missing limits", () => {
  assert.equal(geometry.fitIconSize(200, 56, 16, 40, 500, 16).icon, 16);
  assert.deepEqual(geometry.fitIconSize(30, 56, 16, 40, Infinity, 16), { icon: 56, gap: 16 });
  assert.deepEqual(geometry.fitIconSize(0, 56, 16, 40, 500, 16), { icon: 56, gap: 16 });
});

test("fitIconSize on a narrow monitor still fits every item when the minimum allows", () => {
  for (const count of [3, 8, 15, 30, 45]) {
    const fit = geometry.fitIconSize(count, 56, 16, 40, 900, 16);
    assert.ok(fit.icon === 16 || 40 + count * (fit.icon + fit.gap) <= 900, "count " + count);
  }
});
