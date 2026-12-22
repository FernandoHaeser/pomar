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

  return { ROUTES, routeFor, itemsOpening };
});
