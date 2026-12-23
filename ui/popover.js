(() => {
  const root = document.documentElement;
  const panel = document.getElementById("panel");
  const state = {
    view: "",
    system: null,
    wifi: null,
    bluetooth: null,
    audio: null,
    month: null,
    loading: "",
    overrides: {},
    dragging: "",
    lastSent: {},
  };

  function send(message) {
    if (window.ipc && window.ipc.postMessage) window.ipc.postMessage(JSON.stringify(message));
  }

  function act(action, value, extra) {
    send(Object.assign({ type: "action", action, value }, extra || {}));
  }

  function esc(text) {
    return String(text).replace(/[&<>"']/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" })[c]);
  }

  function override(key, value, ms) {
    state.overrides[key] = { value, until: Date.now() + (ms || 2500) };
  }

  function effective(key, real) {
    const o = state.overrides[key];
    if (o && o.until > Date.now()) {
      if (o.value === real) {
        delete state.overrides[key];
        return real;
      }
      return o.value;
    }
    return real;
  }

  function reportSize() {
    send({ type: "size", width: panel.offsetWidth, height: panel.offsetHeight });
  }

  function tile(key, icon, title, subtitle, on, options) {
    const o = options || {};
    return (
      '<button class="tile' + (on ? " on" : "") + (o.disabled ? " disabled" : "") + (o.round ? " round" : "") + '" data-tile="' + key + '" title="' + esc(title) + '" aria-label="' + esc(title) + '">' +
      '<span class="orb" data-orb="' + key + '">' + Icons.svg(icon) + "</span>" +
      (o.round ? "" : '<span class="txt"><b>' + esc(title) + "</b><small>" + esc(subtitle) + "</small></span>") +
      (o.more ? '<span class="more" data-more="' + key + '">' + Icons.svg("chevron") + "</span>" : "") +
      "</button>"
    );
  }

  function slider(key, icon, label, available) {
    const low = key === "brightness" ? "sun" : "volume-low";
    const high = key === "brightness" ? "sun" : "volume";
    return (
      '<div class="card"><div class="label">' + label + "</div>" +
      '<div class="slider' + (available ? "" : " disabled") + '" data-slider="' + key + '">' +
      '<span class="end">' + Icons.svg(low, 14) + '</span><div class="rail"><div class="fill"></div><div class="knob"></div></div>' +
      '<span class="end" data-glyph="' + key + '">' + Icons.svg(high, 16) + "</span></div>" +
      (available ? "" : '<div class="note">' + (key === "brightness" ? "Not adjustable on this display." : "No audio device.") + "</div>") +
      "</div>"
    );
  }

  function renderCc() {
    panel.classList.remove("menu");
    panel.innerHTML =
      '<div class="grid">' +
      tile("wifi", "wifi", "Wi-Fi", "", false, { more: true }) +
      tile("bluetooth", "bluetooth", "Bluetooth", "", false, { more: true }) +
      tile("dnd", "moon", "Do Not Disturb", "", false) +
      tile("airplane", "airplane", "Airplane Mode", "", false, { round: true }) +
      tile("dark", "theme", "Dark Mode", "", false, { round: true }) +
      "</div>" +
      slider("brightness", "sun", "Display", true) +
      slider("volume", "volume", "Sound", true) +
      '<div id="error"></div>' +
      '<div class="foot"><span id="battery-line"></span><button data-open="power">Power &amp; battery</button></div>';
    patch();
  }

  function renderMenu(items) {
    panel.classList.add("menu");
    panel.innerHTML = items
      .map((item) => {
        if (item === "-") return '<div class="menu-sep"></div>';
        const attrs = item.disabled ? " disabled" : "";
        return '<button class="menu-item' + attrs + '" data-command="' + item.command + '"' + (item.page ? ' data-page="' + item.page + '"' : "") + (item.disabled ? " disabled" : "") + ">" + esc(item.label) + "</button>";
      })
      .join("");
  }

  function menuItems(view) {
    const app = (state.system && state.system.app && state.system.app.name) || "";
    const hasApp = app !== "" && app !== "Desktop";
    if (view === "menu-logo") {
      return [
        { label: "About Pomar", command: "about" },
        "-",
        { label: "Pomar Settings…", command: "pomar_settings" },
        { label: "Windows Settings…", command: "settings", page: "home" },
        "-",
        { label: "Show or Hide Dock", command: "toggle_dock" },
        { label: "Reload Config", command: "reload" },
        { label: "Open Config Folder", command: "config_folder" },
        "-",
        { label: "Quit Pomar", command: "quit" },
      ];
    }
    if (view === "menu-app") {
      return [
        { label: hasApp ? "Hide " + app : "Hide", command: "window_minimize", disabled: !hasApp },
        { label: hasApp ? "Quit " + app : "Quit", command: "window_close", disabled: !hasApp },
      ];
    }
    return [
      { label: "Minimize", command: "window_minimize", disabled: !hasApp },
      { label: "Zoom", command: "window_maximize", disabled: !hasApp },
      { label: "Restore", command: "window_restore", disabled: !hasApp },
      "-",
      { label: "Close Window", command: "window_close", disabled: !hasApp },
    ];
  }

  function signalIcon(signal) {
    return Icons.svg("wifi", 15);
  }

  function linkRows(link, label) {
    const rows = [];
    rows.push('<div class="kv"><span>' + label + '</span><b>' + esc(link.name) + "</b></div>");
    if (link.ipv4) rows.push('<div class="kv"><span>IP address</span><b>' + esc(link.ipv4) + "</b></div>");
    if (link.speed_mbps) rows.push('<div class="kv"><span>Link speed</span><b>' + esc(link.speed) + "</b></div>");
    return rows.join("");
  }

  function renderNetwork() {
    panel.classList.remove("menu");
    const net = state.system && state.system.network;
    if (!net) {
      panel.innerHTML = '<div class="head"><span class="title">Network</span></div>';
      return;
    }
    const kindLabel = { ethernet: "Ethernet", wifi: "Wi-Fi" };
    let body = "";
    if (net.primary) {
      body += '<div class="net-state">' + Icons.svg(net.icon, 30) + "<div><b>" + esc(net.text) + "</b></div></div>";
      body += '<div class="card">' + linkRows(net.primary, kindLabel[net.primary.kind] || "Adapter") + "</div>";
    } else {
      body += '<div class="net-state">' + Icons.svg(net.icon, 30) + "<div><b>" + esc(net.text) + "</b></div></div>";
    }
    if (net.others.length) {
      body += '<div class="card">' + net.others.map((o) => linkRows(o, "Also connected: " + (kindLabel[o.kind] || "Adapter"))).join("") + "</div>";
    }
    if (net.vpn) body += '<div class="card"><div class="kv"><span>VPN</span><b>' + esc(net.vpn.name) + "</b></div></div>";
    const wifiAvailable = state.system.wifi.available;
    panel.innerHTML =
      '<div class="head"><span class="title">Network</span></div>' +
      body +
      (wifiAvailable ? '<button class="link" data-goto="wifi">Wi-Fi networks…</button>' : "") +
      '<button class="link" data-page="network">Network settings…</button>';
  }

  function renderWifi() {
    panel.classList.remove("menu");
    const s = state.system;
    const on = s ? effective("wifi", s.wifi.on) : false;
    let body = "";
    const data = state.wifi;
    if (!on) {
      body = '<div class="note">Wi-Fi is off.</div>';
    } else if (!data || state.loading === "wifi") {
      body = '<div class="list"><div class="row"><span class="meta spinner">' + Icons.svg("refresh") + '</span><span class="name">Looking for networks…</span></div></div>';
    } else if (data.networks.length === 0) {
      body =
        '<div class="note">No networks found.' +
        (data.unnamed > 0 ? " Windows hides network names until Location access is allowed for desktop apps." : "") +
        "</div>" +
        (data.unnamed > 0 ? '<button class="link" data-page="location">Open Location settings</button>' : "");
    } else {
      body =
        '<div class="list">' +
        data.networks
          .map((n, i) => {
            const status = n.connected ? "Connected" : n.known ? "Saved" : "";
            return (
              '<button class="row" data-network="' + i + '">' +
              '<span class="name' + (n.connected ? " strong" : "") + '">' + esc(n.ssid) + "</span>" +
              (status ? '<span class="status">' + status + "</span>" : "") +
              '<span class="meta">' + (n.secured ? Icons.svg("lock", 14) : "") + signalIcon(n.signal) + (n.connected ? Icons.svg("check", 15) : "") + "</span></button>"
            );
          })
          .join("") +
        "</div>" +
        '<div class="note">Saved networks connect directly. New networks open Wi-Fi settings, where Windows asks for the password.</div>';
    }
    panel.innerHTML =
      '<div class="head"><button class="back" data-back>' + Icons.svg("back") + '</button><span class="title">Wi-Fi</span>' +
      '<button class="switch' + (on ? " on" : "") + '" data-switch="wifi" aria-label="Wi-Fi"></button></div>' +
      body +
      '<div id="error"></div><button class="link" data-page="wifi">Wi-Fi settings…</button>';
    patchError();
  }

  function renderBluetooth() {
    panel.classList.remove("menu");
    const s = state.system;
    const on = s ? effective("bluetooth", s.bluetooth.on) : false;
    const data = state.bluetooth;
    let body = "";
    if (!on) {
      body = '<div class="note">Bluetooth is off.</div>';
    } else if (!data || state.loading === "bluetooth") {
      body = '<div class="list"><div class="row"><span class="meta spinner">' + Icons.svg("refresh") + '</span><span class="name">Loading devices…</span></div></div>';
    } else if (data.devices.length === 0) {
      body = '<div class="note">No paired devices.</div>';
    } else {
      body =
        '<div class="list">' +
        data.devices
          .map(
            (d) =>
              '<button class="row" data-page="bluetooth"><span class="meta">' + Icons.svg("headset", 16) + '</span><span class="name' + (d.connected ? " strong" : "") + '">' + esc(d.name) + "</span>" +
              '<span class="status">' + (d.connected ? "Connected" : "Not connected") + "</span></button>"
          )
          .join("") +
        "</div>" +
        '<div class="note">Windows has no public way to connect a device from another app. Selecting one opens Bluetooth settings.</div>';
    }
    panel.innerHTML =
      '<div class="head"><button class="back" data-back>' + Icons.svg("back") + '</button><span class="title">Bluetooth</span>' +
      '<button class="switch' + (on ? " on" : "") + '" data-switch="bluetooth" aria-label="Bluetooth"></button></div>' +
      body +
      '<div id="error"></div><button class="link" data-page="bluetooth">Bluetooth settings…</button>';
    patchError();
  }

  function renderBattery() {
    panel.classList.remove("menu");
    const b = state.system && state.system.battery;
    if (!b || !b.present) {
      panel.innerHTML = '<div class="head"><span class="title">Battery</span></div><div class="note">No battery detected.</div><button class="link" data-page="power">Power settings…</button>';
      return;
    }
    const line = b.charging ? "Charging" : b.plugged ? "Plugged in, not charging" : "On battery";
    panel.innerHTML =
      '<div class="head"><span class="title">Battery</span></div>' +
      '<div class="battery-big"><span style="font-size:36px">' + Icons.battery(b.percent, b.charging) + '</span><div><div class="pct">' + b.percent + '%</div><div class="state">' + line + "</div></div></div>" +
      '<button class="link" data-page="power">Power &amp; battery settings…</button>';
  }

  function patchError() {
    const holder = document.getElementById("error");
    if (!holder) return;
    const message = state.system && state.system.error;
    holder.innerHTML = message ? '<div class="error">' + esc(message) + "</div>" : "";
  }

  function patchTile(key, on, subtitle, disabled, title, icon) {
    const node = panel.querySelector('[data-tile="' + key + '"]');
    if (!node) return;
    if (icon) {
      const orb = node.querySelector(".orb");
      if (orb && orb.dataset.icon !== icon) {
        orb.dataset.icon = icon;
        orb.innerHTML = Icons.svg(icon);
      }
    }
    const heading = node.querySelector("b");
    if (heading && title) heading.textContent = title;
    node.classList.toggle("on", !!on);
    node.classList.toggle("disabled", !!disabled);
    const small = node.querySelector("small");
    if (small && subtitle !== null) small.textContent = subtitle;
  }

  function patchSlider(key, value, glyph) {
    const node = panel.querySelector('[data-slider="' + key + '"]');
    if (!node) return;
    const percent = Math.max(0, Math.min(1, value)) * 100 + "%";
    if (state.dragging !== key) {
      node.querySelector(".fill").style.width = percent;
      node.querySelector(".knob").style.left = percent;
    }
    if (glyph) node.querySelector("[data-glyph]").innerHTML = Icons.svg(glyph, 16);
  }

  function renderVolume() {
    panel.classList.remove("menu");
    const s = state.system;
    const outputs = state.audio && state.audio.outputs ? state.audio.outputs : [];
    const list = outputs.length
      ? '<div class="label">Output</div><div class="list">' +
        outputs
          .map(
            (o) =>
              '<button class="row" data-page="sound"><span class="meta">' + (o.default ? Icons.svg("check", 14) : "") + '</span><span class="name' + (o.default ? " strong" : "") + '">' + esc(o.name) + "</span></button>"
          )
          .join("") +
        "</div>"
      : "";
    panel.innerHTML =
      '<div class="head"><span class="title">Sound</span></div>' +
      slider("volume", "volume", "Volume", !!(s && s.volume.available)) +
      list +
      '<button class="link" data-page="sound">Sound settings…</button>';
    patch();
  }

  function monthGrid(year, month, firstDay) {
    const first = new Date(year, month, 1);
    const lead = (first.getDay() - firstDay + 7) % 7;
    const days = new Date(year, month + 1, 0).getDate();
    const cells = [];
    for (let i = 0; i < lead; i++) cells.push(null);
    for (let day = 1; day <= days; day++) cells.push(day);
    while (cells.length % 7 !== 0) cells.push(null);
    return cells;
  }

  function renderCalendar() {
    panel.classList.remove("menu");
    const locale = navigator.language || "en-US";
    const today = new Date();
    if (!state.month) state.month = { year: today.getFullYear(), month: today.getMonth() };
    const { year, month } = state.month;
    let firstDay = 0;
    try {
      const info = new Intl.Locale(locale).weekInfo || (new Intl.Locale(locale).getWeekInfo && new Intl.Locale(locale).getWeekInfo());
      if (info && info.firstDay) firstDay = info.firstDay % 7;
    } catch (e) {
      firstDay = 0;
    }
    const title = new Date(year, month, 1).toLocaleDateString(locale, { month: "long", year: "numeric" });
    const names = [];
    for (let i = 0; i < 7; i++) {
      const date = new Date(2024, 0, 7 + ((firstDay + i) % 7));
      names.push(date.toLocaleDateString(locale, { weekday: "narrow" }));
    }
    const isCurrent = today.getFullYear() === year && today.getMonth() === month;
    const cells = monthGrid(year, month, firstDay)
      .map((day) =>
        day === null
          ? '<span class="day empty"></span>'
          : '<span class="day' + (isCurrent && day === today.getDate() ? " today" : "") + '">' + day + "</span>"
      )
      .join("");
    panel.innerHTML =
      '<div class="head cal-head"><span class="title">' + esc(title) + '</span><span class="cal-nav">' +
      '<button class="nav" data-month="-1" aria-label="Previous month">' + Icons.svg("back", 14) + "</button>" +
      '<button class="nav" data-month="0" aria-label="Today">•</button>' +
      '<button class="nav next" data-month="1" aria-label="Next month">' + Icons.svg("back", 14) + "</button></span></div>" +
      '<div class="cal-grid">' + names.map((n) => '<span class="dow">' + esc(n) + "</span>").join("") + cells + "</div>" +
      '<button class="link" data-page="datetime">Date &amp; time settings…</button>';
  }

  function patch() {
    const s = state.system;
    if (!s) return;
    if (state.view === "cc") {
      const wifiOn = effective("wifi", s.wifi.on);
      const net = s.network;
      const wired = net && net.primary && net.primary.kind === "ethernet";
      if (wired) {
        patchTile("wifi", true, net.state === "no_internet" ? "Ethernet, no internet" : "Ethernet", false, "Network", BarRoutes.tileIcon(net, s.wifi));
      } else {
        patchTile("wifi", wifiOn, !s.wifi.available ? "Unavailable" : wifiOn ? s.wifi.ssid || "Not connected" : "Off", !s.wifi.available, "Wi-Fi", "wifi");
      }
      const btOn = effective("bluetooth", s.bluetooth.on);
      patchTile("bluetooth", btOn, !s.bluetooth.available ? "Unavailable" : btOn ? "On" : "Off", !s.bluetooth.available);
      const air = effective("airplane", s.airplane);
      patchTile("airplane", air, air ? "On" : "Off", !s.wifi.available && !s.bluetooth.available);
      const dnd = effective("dnd", s.dnd);
      patchTile("dnd", dnd, dnd ? "Notifications muted" : "Off", false);
      const dark = effective("dark", s.dark_theme);
      patchTile("dark", dark, dark ? "Dark" : "Light", false);
      patchSlider("brightness", effective("brightness", (s.brightness.level || 0) / 100));
      const slider = panel.querySelector('[data-slider="brightness"]');
      if (slider) slider.classList.toggle("disabled", !s.brightness.available);
      const level = effective("volume", s.volume.level);
      const muted = s.volume.muted || level === 0;
      patchSlider("volume", muted ? 0 : level, muted ? "volume-mute" : level < 0.4 ? "volume-low" : "volume");
      const battery = document.getElementById("battery-line");
      if (battery) {
        battery.textContent = s.battery.present
          ? "Battery " + s.battery.percent + "%" + (s.battery.charging ? ", charging" : s.battery.plugged ? ", plugged in" : "")
          : "No battery";
      }
      patchError();
    } else if (state.view === "wifi") {
      renderWifi();
    } else if (state.view === "bluetooth") {
      renderBluetooth();
    } else if (state.view === "battery") {
      renderBattery();
    } else if (state.view === "network") {
      renderNetwork();
    } else if (state.view === "volume") {
      const level = effective("volume", s.volume.level);
      const muted = s.volume.muted || level === 0;
      patchSlider("volume", muted ? 0 : level, muted ? "volume-mute" : level < 0.4 ? "volume-low" : "volume");
    } else if (state.view.indexOf("menu-") === 0) {
      renderMenu(menuItems(state.view));
    }
  }

  function render() {
    const view = state.view;
    if (view === "cc") renderCc();
    else if (view === "wifi") {
      renderWifi();
    } else if (view === "bluetooth") renderBluetooth();
    else if (view === "battery") renderBattery();
    else if (view === "volume") renderVolume();
    else if (view === "network") renderNetwork();
    else if (view === "calendar") renderCalendar();
    else renderMenu(menuItems(view));
    root.dataset.view = view;
  }

  function enter(view) {
    state.view = view;
    if (view === "calendar") state.month = null;
    if (view === "volume") {
      state.audio = null;
      act("audio_list");
    }
    if (view === "wifi") {
      state.wifi = null;
      state.loading = "wifi";
      act("wifi_list");
    } else if (view === "bluetooth") {
      state.bluetooth = null;
      state.loading = "bluetooth";
      act("bluetooth_list");
    }
    render();
    setTimeout(reportSize, 0);
  }

  function setSliderFromEvent(node, event, key) {
    const rect = node.querySelector(".rail").getBoundingClientRect();
    const value = Math.max(0, Math.min(1, (event.clientX - rect.left) / rect.width));
    node.querySelector(".fill").style.width = value * 100 + "%";
    node.querySelector(".knob").style.left = value * 100 + "%";
    const now = Date.now();
    const interval = key === "brightness" ? 350 : 50;
    if (event.type === "pointerup" || now - (state.lastSent[key] || 0) > interval) {
      state.lastSent[key] = now;
      if (key === "volume") {
        override("volume", value, 1500);
        act("volume", value);
      } else {
        override("brightness", Math.round(value * 100) / 100, 2500);
        act("brightness", Math.round(value * 100));
      }
    }
  }

  panel.addEventListener("pointerdown", (event) => {
    const node = event.target.closest("[data-slider]");
    if (!node || node.classList.contains("disabled")) return;
    const key = node.dataset.slider;
    state.dragging = key;
    node.setPointerCapture(event.pointerId);
    setSliderFromEvent(node, event, key);
    const move = (e) => setSliderFromEvent(node, e, key);
    const up = (e) => {
      setSliderFromEvent(node, e, key);
      state.dragging = "";
      node.removeEventListener("pointermove", move);
      node.removeEventListener("pointerup", up);
      node.removeEventListener("pointercancel", up);
    };
    node.addEventListener("pointermove", move);
    node.addEventListener("pointerup", up);
    node.addEventListener("pointercancel", up);
  });

  panel.addEventListener("click", (event) => {
    const target = event.target;
    const back = target.closest("[data-back]");
    if (back) return enter("cc");
    const goto = target.closest("[data-goto]");
    if (goto) return enter(goto.dataset.goto);
    const monthButton = target.closest("[data-month]");
    if (monthButton && state.month) {
      const step = Number(monthButton.dataset.month);
      const now = new Date();
      const base = step === 0 ? new Date(now.getFullYear(), now.getMonth(), 1) : new Date(state.month.year, state.month.month + step, 1);
      state.month = { year: base.getFullYear(), month: base.getMonth() };
      renderCalendar();
      return;
    }
    const toggle = target.closest("[data-switch]");
    if (toggle) {
      const key = toggle.dataset.switch;
      const next = !toggle.classList.contains("on");
      override(key, next, 4000);
      toggle.classList.toggle("on", next);
      act(key, next);
      if (next) {
        state.loading = key;
        state.view === "wifi" ? (state.wifi = null) : (state.bluetooth = null);
        setTimeout(() => act(key === "wifi" ? "wifi_list" : "bluetooth_list"), 1800);
      }
      return;
    }
    const net = target.closest("[data-network]");
    if (net && state.wifi) {
      const n = state.wifi.networks[Number(net.dataset.network)];
      if (n.connected || n.known) {
        if (n.connected) act("wifi_disconnect");
        else act("wifi_connect", true, { profile: n.profile });
        setTimeout(() => act("wifi_list"), 3000);
      } else {
        send({ type: "settings", page: "wifi" });
      }
      return;
    }
    const page = target.closest("[data-page]");
    if (page && !page.closest(".menu-item")) return send({ type: "settings", page: page.dataset.page });
    const open = target.closest("[data-open]");
    if (open) return send({ type: "settings", page: open.dataset.open });
    const command = target.closest("[data-command]");
    if (command && !command.disabled) {
      if (command.dataset.command === "settings") return send({ type: "settings", page: command.dataset.page || "home" });
      return send({ type: "command", command: command.dataset.command });
    }
    const tileNode = target.closest("[data-tile]");
    if (!tileNode || !state.system) return;
    const key = tileNode.dataset.tile;
    const more = target.closest("[data-more]");
    if ((key === "wifi" || key === "bluetooth") && (more || !target.closest("[data-orb]"))) return enter(key);
    if (tileNode.classList.contains("disabled")) return;
    if (key === "settings") return send({ type: "settings", page: "home" });
    const next = !tileNode.classList.contains("on");
    override(key, next, 4000);
    patch();
    act(key, next);
  });

  window.pomar = {
    setMode(mode) {
      root.dataset.mode = mode;
    },
    open(view, system) {
      state.system = system;
      const wasOpen = panel.classList.contains("open");
      panel.classList.remove("open", "swap");
      enter(view);
      if (wasOpen) {
        panel.classList.add("open");
        void panel.offsetWidth;
        panel.classList.add("swap");
      }
    },
    system(next) {
      state.system = next;
      if (state.view === "wifi" || state.view === "bluetooth") {
        const active = document.querySelector(".head .switch");
        const key = state.view;
        const real = next[key].on;
        const wanted = effective(key, real);
        if (active && active.classList.contains("on") !== wanted) {
          if (real && !state.overrides[key]) act(key + "_list");
          patch();
          setTimeout(reportSize, 0);
        } else {
          patchError();
        }
        return;
      }
      patch();
    },
    lists(kind, data) {
      if (kind === "wifi") state.wifi = data;
      if (kind === "bluetooth") state.bluetooth = data;
      if (kind === "audio") state.audio = data;
      if (state.loading === kind) state.loading = "";
      if (state.view === kind || (kind === "audio" && state.view === "volume")) {
        render();
        setTimeout(reportSize, 0);
      }
    },
    shown() {
      panel.classList.add("open");
    },
    close() {
      panel.classList.remove("open");
    },
  };

  const observer = new ResizeObserver(() => {
    if (state.view) reportSize();
  });
  observer.observe(panel);
  send({ type: "ready" });
})();
