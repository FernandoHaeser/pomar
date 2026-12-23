(function (root, factory) {
  const api = factory();
  if (typeof module === "object" && module.exports) module.exports = api;
  else root.BarRoutes = api;
})(typeof self !== "undefined" ? self : this, function () {
  const ROUTES = {
    "menu-logo": { view: "menu-logo", align: "left" },
    "menu-app": { view: "menu-app", align: "left" },
    "menu-window": { view: "menu-window", align: "left" },
    "st-wifi": { view: "wifi", align: "right" },
    "st-bluetooth": { view: "bluetooth", align: "right" },
    "st-battery": { view: "battery", align: "right" },
    "st-volume": { view: "volume", align: "right" },
    "st-clock": { view: "calendar", align: "right" },
    "st-cc": { view: "cc", align: "right" },
  };

  function routeFor(itemId) {
    return ROUTES[itemId] || null;
  }

  function itemsOpening(view) {
    return Object.keys(ROUTES).filter((id) => ROUTES[id].view === view);
  }

  function networkView(network, wifiAvailable) {
    const primary = network && network.primary;
    if (primary && primary.kind === "ethernet") return "network";
    if (primary && primary.kind === "wifi") return "wifi";
    return wifiAvailable ? "wifi" : "network";
  }

  function networkIcon(network, wifi) {
    const state = network ? network.state : "disconnected";
    if (state !== "disconnected") return network.icon;
    if (wifi.available && !wifi.on) return "wifi-off";
    return "network-off";
  }

  function tileIcon(network, wifi) {
    const primary = network && network.primary;
    if (primary && primary.kind === "ethernet") return networkIcon(network, wifi);
    return "wifi";
  }

  function networkVisible(network, wifi) {
    return !!(wifi.available || (network && (network.primary || network.vpn)));
  }

  return { ROUTES, routeFor, itemsOpening, networkView, networkIcon, tileIcon, networkVisible };
});
