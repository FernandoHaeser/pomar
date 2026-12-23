(() => {
  const root = document.documentElement;
  const windowEl = document.getElementById("window");
  const content = document.getElementById("content");
  const titlebar = document.getElementById("titlebar");
  const closeButton = document.getElementById("close");
  let model = null;
  const controls = {};
  const pending = {};
  let flushTimer = 0;

  function send(message) {
    if (window.ipc && window.ipc.postMessage) window.ipc.postMessage(JSON.stringify(message));
  }

  function queue(key, value) {
    pending[key] = value;
    if (flushTimer) return;
    flushTimer = setTimeout(flush, 45);
  }

  function flush() {
    flushTimer = 0;
    Object.keys(pending).forEach((key) => {
      send({ type: "set", key, value: pending[key] });
      delete pending[key];
    });
  }

  const sections = [
    {
      title: "Appearance",
      rows: [
        { kind: "segmented", key: "glass.mode", label: "Appearance", hint: "Automatic follows the Windows theme", options: [["auto", "Automatic"], ["light", "Light"], ["dark", "Dark"]] },
        { kind: "range", key: "glass.blur", label: "Blur", min: 0, max: 40, step: 1, unit: "px" },
        { kind: "range", key: "glass.frost", label: "Frost", min: 0.3, max: 1.8, step: 0.05, format: (v) => Math.round(v * 100) + "%" },
        { kind: "range", key: "glass.intensity", label: "Refraction and shine", min: 0, max: 1.5, step: 0.05, format: (v) => Math.round(v * 100) + "%" },
      ],
    },
    {
      title: "Dock",
      rows: [
        { kind: "range", key: "dock.icon_size", label: "Icon size", min: 32, max: 112, step: 2, unit: "px" },
        { kind: "range", key: "dock.max_scale", label: "Magnification", min: 1, max: 2.2, step: 0.05, format: (v) => Math.round((v - 1) * 100) + "%" },
        { kind: "segmented", key: "dock.position", label: "Position", options: [["bottom", "Bottom"], ["left", "Left"], ["right", "Right"]] },
        { kind: "range", key: "dock.margin", label: "Distance from edge", min: 0, max: 60, step: 1, unit: "px" },
        { kind: "switch", key: "dock.auto_hide", label: "Auto-hide", hint: "Slides away until the pointer reaches the edge" },
        { kind: "switch", key: "dock.reserve_work_area", label: "Reserve screen space", hint: "Windows maximize without covering the dock" },
        { kind: "switch", key: "show_running_unpinned", label: "Show running apps" },
      ],
    },
    {
      title: "Menu bar",
      rows: [
        { kind: "switch", key: "bar.enabled", label: "Show menu bar" },
        { kind: "range", key: "bar.height", label: "Height", min: 22, max: 40, step: 1, unit: "px" },
        { kind: "range", key: "bar.opacity", label: "Background", min: 0, max: 1, step: 0.01, format: (v) => Math.round(v * 100) + "%" },
        { kind: "switch", key: "bar.show_battery_percent", label: "Battery percentage" },
        { kind: "switch", key: "bar.auto_hide", label: "Auto-hide" },
      ],
    },
    {
      title: "Desktop",
      rows: [
        { kind: "switch", key: "desktop.reserve_area", label: "Reserve desktop area", hint: "Maximized windows stop at the bar and the dock. Turn off to leave the work area untouched" },
        { kind: "switch", key: "desktop.preserve_icons", label: "Preserve icon layout", hint: "Saves where your desktop icons are and puts them back after the work area changes and on exit" },
      ],
    },
    {
      title: "Search",
      rows: [
        { kind: "switch", key: "launcher.enabled", label: "Enable search", hint: "Opens with the shortcut below or the magnifier in the menu bar" },
        { kind: "segmented", key: "launcher.hotkey", label: "Shortcut", options: [["alt+space", "Alt Space"], ["ctrl+space", "Ctrl Space"], ["ctrl+alt+space", "Ctrl Alt Space"]] },
        { kind: "switch", key: "launcher.take_over_win_key", label: "Use the Windows key", hint: "A tap of the Windows key, Win+S, Win+Q and Ctrl+Esc open search instead of Start. Win+X and other combinations still work" },
        { kind: "switch", key: "launcher.search_files", label: "Search files and folders" },
        { kind: "switch", key: "launcher.remember_history", label: "Remember recent items" },
      ],
    },
    {
      title: "System",
      rows: [
        { kind: "switch", key: "hide_windows_taskbar", label: "Hide the Windows taskbar", hint: "Restored automatically when Pomar quits" },
        { kind: "switch", key: "autostart", label: "Start with Windows", action: "autostart" },
        { kind: "button", label: "Config file", text: "Open folder", action: "config_folder" },
      ],
    },
  ];

  function readValue(key) {
    if (key === "autostart") return model.autostart;
    const parts = key.split(".");
    return parts.reduce((node, part) => (node == null ? node : node[part]), model.config);
  }

  function writeValue(key, value) {
    if (key === "autostart") {
      model.autostart = value;
      return;
    }
    const parts = key.split(".");
    const last = parts.pop();
    const holder = parts.reduce((node, part) => node[part], model.config);
    holder[last] = value;
  }

  function buildRange(row, host) {
    const range = document.createElement("div");
    range.className = "range";
    const input = document.createElement("input");
    input.type = "range";
    input.min = row.min;
    input.max = row.max;
    input.step = row.step;
    const output = document.createElement("output");
    const paint = () => {
      const value = Number(input.value);
      input.style.setProperty("--p", ((value - row.min) / (row.max - row.min)) * 100 + "%");
      output.textContent = row.format ? row.format(value) : value + (row.unit || "");
    };
    input.addEventListener("input", () => {
      paint();
      writeValue(row.key, Number(input.value));
      queue(row.key, Number(input.value));
    });
    range.append(input, output);
    host.appendChild(range);
    return () => {
      input.value = readValue(row.key);
      paint();
    };
  }

  function buildSwitch(row, host) {
    const button = document.createElement("button");
    button.className = "switch";
    button.setAttribute("role", "switch");
    button.addEventListener("click", () => {
      const next = !readValue(row.key);
      writeValue(row.key, next);
      refreshAll();
      if (row.action) send({ type: "action", name: row.action, value: next });
      else queue(row.key, next);
    });
    host.appendChild(button);
    return () => {
      const on = !!readValue(row.key);
      button.classList.toggle("on", on);
      button.setAttribute("aria-checked", on);
    };
  }

  function buildSegmented(row, host) {
    const box = document.createElement("div");
    box.className = "segmented";
    const buttons = row.options.map(([value, text]) => {
      const button = document.createElement("button");
      button.textContent = text;
      button.addEventListener("click", () => {
        writeValue(row.key, value);
        refreshAll();
        queue(row.key, value);
      });
      box.appendChild(button);
      return [value, button];
    });
    host.appendChild(box);
    return () => {
      const current = readValue(row.key);
      buttons.forEach(([value, button]) => button.classList.toggle("on", value === current));
    };
  }

  function buildButton(row, host) {
    const button = document.createElement("button");
    button.className = "link";
    button.textContent = row.text;
    button.addEventListener("click", () => send({ type: "action", name: row.action }));
    host.appendChild(button);
    return () => {};
  }

  const builders = { range: buildRange, switch: buildSwitch, segmented: buildSegmented, button: buildButton };
  const refreshers = [];

  function refreshAll() {
    refreshers.forEach((refresh) => refresh());
  }

  function build() {
    content.textContent = "";
    refreshers.length = 0;
    sections.forEach((section) => {
      const heading = document.createElement("h2");
      heading.textContent = section.title;
      const group = document.createElement("div");
      group.className = "group";
      section.rows.forEach((row) => {
        const element = document.createElement("div");
        element.className = "row";
        const label = document.createElement("div");
        label.className = "label";
        label.textContent = row.label;
        if (row.hint) {
          const hint = document.createElement("span");
          hint.className = "hint";
          hint.textContent = row.hint;
          label.appendChild(hint);
        }
        element.appendChild(label);
        refreshers.push(builders[row.kind](row, element));
        group.appendChild(element);
      });
      content.append(heading, group);
    });
    refreshAll();
  }

  titlebar.addEventListener("pointerdown", (event) => {
    if (event.target.closest("button") || event.button !== 0) return;
    send({ type: "drag" });
  });
  closeButton.innerHTML = Icons.svg("close");
  closeButton.addEventListener("click", () => send({ type: "close" }));
  document.addEventListener("keydown", (event) => {
    if (event.key === "Escape") send({ type: "close" });
  });

  window.pomar = {
    setMode(mode) {
      root.dataset.mode = mode;
    },
    load(next) {
      model = next;
      build();
    },
    shown() {
      windowEl.classList.add("open");
    },
    hidden() {
      windowEl.classList.remove("open");
    },
  };

  send({ type: "ready" });
})();
