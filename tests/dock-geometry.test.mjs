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

test("crossReach measures how far a magnified icon passes the inner edge of the shelf on each edge", () => {
  assert.equal(geometry.crossReach({ top: 100, left: 0, right: 80 }, { top: 87, left: 0, right: 56 }, "bottom"), 13);
  assert.equal(geometry.crossReach({ top: 100, left: 0, right: 80 }, { top: 110, left: 0, right: 56 }, "bottom"), 0);
  assert.equal(geometry.crossReach({ top: 0, left: 0, right: 80 }, { top: 0, left: 0, right: 95 }, "left"), 15);
  assert.equal(geometry.crossReach({ top: 0, left: 20, right: 100 }, { top: 0, left: 5, right: 56 }, "right"), 15);
});

test("reorderTarget rounds the drag offset to whole slots and stays inside the pinned range", () => {
  assert.equal(geometry.reorderTarget(2, 0, 72, 6), 2);
  assert.equal(geometry.reorderTarget(2, 40, 72, 6), 3);
  assert.equal(geometry.reorderTarget(2, -150, 72, 6), 0);
  assert.equal(geometry.reorderTarget(2, 9999, 72, 6), 5);
  assert.equal(geometry.reorderTarget(2, 100, 0, 6), 2);
});

test("reorderShift opens a gap for the dragged item and leaves other slots alone", () => {
  assert.equal(geometry.reorderShift(3, 1, 4, 72), -72);
  assert.equal(geometry.reorderShift(1, 1, 4, 72), 0);
  assert.equal(geometry.reorderShift(5, 1, 4, 72), 0);
  assert.equal(geometry.reorderShift(2, 4, 1, 72), 72);
  assert.equal(geometry.reorderShift(4, 4, 1, 72), 0);
  assert.equal(geometry.reorderShift(0, 4, 1, 72), 0);
});

test("movedOrder moves one id without touching the others", () => {
  assert.deepEqual(geometry.movedOrder(["a", "b", "c", "d"], 0, 2), ["b", "c", "a", "d"]);
  assert.deepEqual(geometry.movedOrder(["a", "b", "c", "d"], 3, 1), ["a", "d", "b", "c"]);
});

test("grip stays centered between the neighbours of a magnified pair", () => {
  const motion = geometry.gripMotion({ shift: -10, scale: 1.5 }, { shift: 10, scale: 1.5 }, 40);
  assert.equal(motion.shift, 0);
  assert.equal(motion.scale, 1.5);
});

test("grip follows the left neighbour edge when only that side grows", () => {
  const motion = geometry.gripMotion({ shift: -4, scale: 1.4 }, { shift: 0, scale: 1 }, 40);
  assert.ok(Math.abs(motion.shift - 2) < 1e-9);
  assert.ok(Math.abs(motion.scale - 1.2) < 1e-9);
});

test("trailing grip follows the last item edge", () => {
  const motion = geometry.gripMotion({ shift: 6, scale: 1.3 }, null, 50);
  assert.equal(motion.shift, 6 + 7.5);
  assert.equal(motion.scale, 1.3);
  assert.deepEqual(geometry.gripMotion(null, null, 50), { shift: 0, scale: 1 });
});

test("grip transform scales across the dock axis only", () => {
  assert.equal(geometry.gripTransform({ shift: 0, scale: 1 }, false), "");
  assert.equal(geometry.gripTransform({ shift: 3, scale: 1.25 }, false), "translateX(3.00px) scaleY(1.2500)");
  assert.equal(geometry.gripTransform({ shift: 3, scale: 1.25 }, true), "translateY(3.00px) scaleX(1.2500)");
});

test("resize limits keep the dock inside the available length", () => {
  const limits = geometry.resizeLimits(14, 16, 40, 1900, 32, 128);
  assert.equal(limits.min, 32);
  assert.equal(limits.max, 116);
  assert.ok(40 + 14 * (limits.max + 16) <= 1900);
  assert.equal(geometry.resizeLimits(4, 16, 40, 1900, 32, 128).max, 128);
  assert.equal(geometry.resizeLimits(60, 16, 40, 1900, 32, 128).max, 32);
  assert.equal(geometry.resizeLimits(4, 16, 40, Infinity, 32, 128).max, 128);
});

test("clamped size stays inside the limits", () => {
  const limits = { min: 32, max: 100 };
  assert.equal(geometry.clampSize(10, limits), 32);
  assert.equal(geometry.clampSize(250, limits), 100);
  assert.equal(geometry.clampSize(60.4, limits), 60);
});

test("removal starts once the item is dragged past the shelf in the outward direction", () => {
  assert.equal(geometry.removalDistance(48), 53);
  assert.equal(geometry.removalDistance(16), 40);
  assert.equal(geometry.isRemoval("bottom", -60, 48), true);
  assert.equal(geometry.isRemoval("bottom", -30, 48), false);
  assert.equal(geometry.isRemoval("bottom", 80, 48), false);
  assert.equal(geometry.isRemoval("left", 60, 48), true);
  assert.equal(geometry.isRemoval("left", -80, 48), false);
  assert.equal(geometry.isRemoval("right", -60, 48), true);
});

test("lift follows the pointer outward only", () => {
  assert.equal(geometry.outwardShift("bottom", -25), -25);
  assert.equal(geometry.outwardShift("bottom", 25), 0);
  assert.equal(geometry.outwardShift("left", 25), 25);
  assert.equal(geometry.outwardShift("left", -25), 0);
  assert.equal(geometry.outwardShift("right", -25), -25);
  assert.equal(geometry.outwardShift("bottom", -300, 48), -57);
  assert.equal(geometry.outwardShift("left", 300, 48), 57);
});

test("item key changes when the icon changes but keeps the same length", () => {
  const svg = (color) => "data:image/svg+xml;base64," + Buffer.from(`<svg xmlns="http://www.w3.org/2000/svg"><path fill="${color}"/></svg>`).toString("base64");
  const red = { id: "a", name: "A", pinned: true, icon: svg("red") };
  const tan = { id: "a", name: "A", pinned: true, icon: svg("tan") };
  assert.equal(red.icon.length, tan.icon.length);
  assert.notEqual(geometry.itemKey(red), geometry.itemKey(tan));
  assert.equal(geometry.itemKey(red), geometry.itemKey({ ...red }));
  assert.notEqual(geometry.itemKey(red), geometry.itemKey({ ...red, icon: null }));
  assert.notEqual(geometry.itemKey({ ...red, icon: undefined }), geometry.itemKey({ ...red, icon: "" + svg("red") + "x" }));
});

test("icon_mode is part of the render key and defaults to raw", () => {
  const item = { id: "a", name: "A", pinned: true, icon: "data:image/png;base64,AAAA" };
  const glyph = { ...item, icon_mode: "glyph" };
  assert.equal(geometry.iconMode(item), "raw");
  assert.equal(geometry.iconMode({ ...item, icon_mode: "raw" }), "raw");
  assert.equal(geometry.iconMode({ ...item, icon_mode: "other" }), "raw");
  assert.equal(geometry.iconMode(glyph), "glyph");
  assert.notEqual(geometry.itemKey(item), geometry.itemKey(glyph));
  assert.equal(geometry.itemKey(item), geometry.itemKey({ ...item, icon_mode: "raw" }));
});
