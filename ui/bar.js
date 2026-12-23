(() => {
  const root = document.documentElement;
  const el = (id) => document.getElementById(id);
  const settings = { battery_percent: true, clock_24h: false, show_date: true };
  let system = null;
  let activeView = "";
  let lastClicked = "";

  function send(message) {
    if (window.ipc && window.ipc.postMessage) window.ipc.postMessage(JSON.stringify(message));
  }

  function open(view, button, align) {
    const rect = button.getBoundingClientRect();
    const x = align === "right" ? window.innerWidth : rect.left;
    send({ type: "open", view, align, x });
  }

  el("st-search").addEventListener("click", () => send({ type: "launcher" }));
  const ids = {};
  Object.keys(BarRoutes.ROUTES).forEach((id) => {
    const route = BarRoutes.routeFor(id);
    ids[id] = route.view;
    el(id).addEventListener("click", () => {
      lastClicked = id;
      const view =
        id === "st-wifi" && system ? BarRoutes.networkView(system.network, system.wifi.available) : route.view;
      ids[id] = view;
      open(view, el(id), route.align);
    });
  });

  function renderStatus() {
    const s = system;
    if (!s) return;
    const wifi = el("st-wifi");
    wifi.innerHTML = Icons.svg(BarRoutes.networkIcon(s.network, s.wifi));
    wifi.classList.toggle("hidden", !BarRoutes.networkVisible(s.network, s.wifi));
    wifi.classList.toggle("dim", !s.network.primary && !s.wifi.on);
    wifi.classList.toggle("vpn", !!s.network.vpn);
    wifi.title = s.network.text + (s.network.vpn ? " · VPN " + s.network.vpn.name : "");
    const bt = el("st-bluetooth");
    bt.innerHTML = Icons.svg(s.bluetooth.on ? "bluetooth" : "bluetooth-off");
    bt.classList.toggle("hidden", !s.bluetooth.available);
    bt.classList.toggle("dim", !s.bluetooth.on);
    const battery = el("st-battery");
    battery.classList.toggle("hidden", !s.battery.present);
    if (s.battery.present) {
      const charging = s.battery.charging || (s.battery.plugged && s.battery.percent < 100);
      battery.innerHTML =
        (settings.battery_percent ? '<span class="pct">' + s.battery.percent + "%</span>" : "") +
        Icons.battery(s.battery.percent, charging);
    }
    const volume = el("st-volume");
    const level = s.volume.level;
    const name = s.volume.muted || level === 0 ? "volume-mute" : level < 0.4 ? "volume-low" : "volume";
    volume.innerHTML = Icons.svg(name);
    volume.classList.toggle("hidden", !s.volume.available);
    el("st-cc").innerHTML = Icons.svg("cc");
    el("st-search").innerHTML = Icons.svg("search");
    el("app-name").textContent = s.app.name || "Desktop";
  }

  function renderClock() {
    const now = new Date();
    const locale = navigator.language || "en-US";
    el("clock-date").textContent = now.toLocaleDateString(locale, { weekday: "short", day: "numeric", month: "short" });
    el("clock-date").hidden = !settings.show_date;
    el("clock-time").textContent = now.toLocaleTimeString(locale, {
      hour: "2-digit",
      minute: "2-digit",
      hour12: !settings.clock_24h,
    });
    const wait = 60000 - (now.getSeconds() * 1000 + now.getMilliseconds()) + 50;
    clearTimeout(renderClock.timer);
    renderClock.timer = setTimeout(renderClock, wait);
  }

  function markActive() {
    Object.keys(ids).forEach((id) => {
      el(id).classList.toggle("active", activeView !== "" && id === lastClicked);
    });
  }

  window.pomar = {
    system(next) {
      system = next;
      renderStatus();
    },
    setMode(mode) {
      root.dataset.mode = mode;
    },
    config(next) {
      Object.assign(settings, next);
      renderStatus();
      renderClock();
    },
    setPopover(view) {
      activeView = view;
      markActive();
    },
  };

  renderClock();
  send({ type: "ready" });
})();
