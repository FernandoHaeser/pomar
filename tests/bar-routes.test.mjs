import test from "node:test";
import assert from "node:assert/strict";
import { createRequire } from "node:module";

const require = createRequire(import.meta.url);
const routes = require("../ui/bar-routes.js");

test("each status item opens its own view", () => {
  assert.equal(routes.routeFor("st-volume").view, "volume");
  assert.equal(routes.routeFor("st-wifi").view, "wifi");
  assert.equal(routes.routeFor("st-bluetooth").view, "bluetooth");
  assert.equal(routes.routeFor("st-battery").view, "battery");
  assert.equal(routes.routeFor("st-clock").view, "calendar");
});

test("only the control center icon opens the full panel", () => {
  assert.deepEqual(routes.itemsOpening("cc"), ["st-cc"]);
});

test("views are unique per item and aligned right for status items", () => {
  const views = Object.values(routes.ROUTES).map((route) => route.view);
  assert.equal(new Set(views).size, views.length);
  Object.keys(routes.ROUTES)
    .filter((id) => id.startsWith("st-"))
    .forEach((id) => assert.equal(routes.routeFor(id).align, "right"));
  assert.equal(routes.routeFor("unknown"), null);
});
