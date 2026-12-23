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

const ethernet = { state: "ethernet", icon: "ethernet", text: "Ethernet connected", primary: { kind: "ethernet" }, vpn: null };
const wifiNet = { state: "wifi", icon: "wifi", text: "Wi-Fi connected", primary: { kind: "wifi" }, vpn: null };
const offline = { state: "disconnected", icon: "network-off", text: "Not connected", primary: null, vpn: null };
const noInternet = { state: "no_internet", icon: "ethernet-alert", text: "x", primary: { kind: "ethernet" }, vpn: null };

test("network item opens the popover that matches the active connection", () => {
  assert.equal(routes.networkView(ethernet, true), "network");
  assert.equal(routes.networkView(noInternet, true), "network");
  assert.equal(routes.networkView(wifiNet, true), "wifi");
  assert.equal(routes.networkView(offline, true), "wifi");
  assert.equal(routes.networkView(offline, false), "network");
});

test("network icon follows the state and wifi radio", () => {
  assert.equal(routes.networkIcon(ethernet, { available: true, on: true }), "ethernet");
  assert.equal(routes.networkIcon(offline, { available: true, on: false }), "wifi-off");
  assert.equal(routes.networkIcon(offline, { available: false, on: false }), "network-off");
  assert.equal(routes.networkIcon(noInternet, { available: true, on: true }), "ethernet-alert");
});

test("network item is visible on wired-only machines and hidden with nothing", () => {
  assert.equal(routes.networkVisible(ethernet, { available: false }), true);
  assert.equal(routes.networkVisible(offline, { available: false }), false);
  assert.equal(routes.networkVisible(offline, { available: true }), true);
});

test("control center tile shows the wired icon with ethernet and the wifi glyph otherwise", () => {
  assert.equal(routes.tileIcon(ethernet, { available: true, on: true }), "ethernet");
  assert.equal(routes.tileIcon(noInternet, { available: true, on: true }), "ethernet-alert");
  assert.equal(routes.tileIcon(offline, { available: true, on: false }), "wifi");
});
