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

  const navIcons = {
    appearance: '<circle cx="12" cy="12" r="8"/><path d="M12 4a8 8 0 0 1 0 16z" fill="currentColor"/>',
    dock: '<rect x="3" y="14" width="18" height="6" rx="3"/><rect x="7" y="5" width="4" height="5" rx="1.2"/><rect x="13" y="5" width="4" height="5" rx="1.2"/>',
    bar: '<rect x="3" y="4" width="18" height="5" rx="2"/><path d="M7 14h10M7 18h6"/>',
    launcher: '<circle cx="10.5" cy="10.5" r="6"/><path d="M15 15l5.5 5.5"/>',
    desktop: '<rect x="3" y="4" width="18" height="12" rx="2"/><path d="M9 20h6M12 16v4"/>',
    system: '<path d="M4 7h9M17 7h3M4 17h3M11 17h9"/><circle cx="15" cy="7" r="2"/><circle cx="9" cy="17" r="2"/>',
  };

  const sections = [
    {
      id: "appearance",
      title: "Appearance",
      rows: [
        { kind: "segmented", key: "glass.mode", label: "Appearance", hint: "Automatic follows the Windows theme", words: "light dark theme mode", options: [["auto", "Automatic"], ["light", "Light"], ["dark", "Dark"]] },
        { kind: "range", key: "glass.blur", label: "Blur", words: "glass frosted", min: 0, max: 40, step: 1, unit: "px" },
        { kind: "range", key: "glass.frost", label: "Frost", hint: "How opaque the glass tint is", words: "transparency opacity glass", min: 0.3, max: 1.8, step: 0.05, format: (v) => Math.round(v * 100) + "%" },
        { kind: "range", key: "glass.intensity", label: "Refraction and shine", words: "glass edge highlight", min: 0, max: 1.5, step: 0.05, format: (v) => Math.round(v * 100) + "%" },
      ],
    },
    {
      id: "dock",
      title: "Dock",
      rows: [
        { kind: "range", key: "dock.icon_size", label: "Icon size", min: 32, max: 112, step: 2, unit: "px" },
        { kind: "switch", key: "dock.magnify", label: "Magnification", words: "zoom hover" },
        { kind: "range", key: "dock.max_scale", label: "Magnification amount", words: "zoom intensity", min: 1.1, max: 2.2, step: 0.05, format: (v) => Math.round((v - 1) * 100) + "%" },
        { kind: "segmented", key: "dock.position", label: "Position on screen", words: "edge left right bottom", options: [["bottom", "Bottom"], ["left", "Left"], ["right", "Right"]] },
        { kind: "segmented", key: "dock.icon_style", label: "Icon style", hint: "Glass shows a light glyph on a glass tile", words: "glyph tile glass original icons", options: [["original", "Original"], ["glass", "Glass"]] },
        { kind: "range", key: "dock.margin", label: "Distance from edge", min: 0, max: 60, step: 1, unit: "px" },
        { kind: "switch", key: "dock.auto_hide", label: "Automatically hide and show", hint: "Slides away until the pointer reaches the edge", words: "autohide" },
        { kind: "range", key: "dock.auto_hide_delay_ms", label: "Reveal delay", words: "autohide", min: 0, max: 1000, step: 10, unit: " ms" },
        { kind: "switch", key: "dock.show_indicators", label: "Show indicators for open applications", words: "dot running" },
        { kind: "switch", key: "dock.launch_animation", label: "Animate opening applications", words: "bounce launch" },
        { kind: "switch", key: "show_running_unpinned", label: "Show recent and running applications", words: "unpinned" },
        { kind: "switch", key: "dock.reserve_work_area", label: "Reserve screen space", hint: "Windows maximize without covering the dock" },
      ],
    },
    {
      id: "bar",
      title: "Menu bar",
      rows: [
        { kind: "switch", key: "bar.enabled", label: "Show menu bar" },
        { kind: "range", key: "bar.height", label: "Height", min: 22, max: 40, step: 1, unit: "px" },
        { kind: "range", key: "bar.opacity", label: "Background", words: "transparency opacity", min: 0, max: 1, step: 0.01, format: (v) => Math.round(v * 100) + "%" },
        { kind: "switch", key: "bar.auto_hide", label: "Automatically hide and show", words: "autohide" },
        { kind: "range", key: "bar.auto_hide_delay_ms", label: "Reveal delay", words: "autohide", min: 0, max: 1000, step: 10, unit: " ms" },
        { kind: "switch", key: "bar.clock_24h", label: "24-hour clock", words: "time format 12 24" },
        { kind: "switch", key: "bar.show_date", label: "Show the date", words: "clock" },
        { kind: "switch", key: "bar.show_battery_percent", label: "Show battery percentage" },
      ],
    },
    {
      id: "launcher",
      title: "Launcher",
      rows: [
        { kind: "switch", key: "launcher.enabled", label: "Enable search", hint: "Opens with the shortcut below or the magnifier in the menu bar", words: "spotlight" },
        { kind: "segmented", key: "launcher.hotkey", label: "Shortcut", options: [["alt+space", "Alt Space"], ["ctrl+space", "Ctrl Space"], ["ctrl+alt+space", "Ctrl Alt Space"]] },
        { kind: "switch", key: "launcher.take_over_win_key", label: "Use the Windows key", hint: "A tap of the Windows key, Win+S, Win+Q and Ctrl+Esc open search instead of Start. Win+X and other combinations still work", words: "start menu" },
        { kind: "switch", key: "launcher.search_files", label: "Search files and folders" },
        { kind: "switch", key: "launcher.remember_history", label: "Remember recent items", words: "history" },
      ],
    },
    {
      id: "desktop",
      title: "Desktop",
      rows: [
        { kind: "switch", key: "desktop.reserve_area", label: "Reserve desktop area", hint: "Maximized windows stop at the bar and the dock. Turn off to leave the work area untouched", words: "work area" },
        { kind: "switch", key: "desktop.preserve_icons", label: "Preserve icon layout", hint: "Saves where your desktop icons are and puts them back after the work area changes and on exit" },
      ],
    },
    {
      id: "system",
      title: "System",
      rows: [
        { kind: "switch", key: "hide_windows_taskbar", label: "Hide the Windows taskbar", hint: "Restored automatically when Pomar quits" },
        { kind: "switch", key: "autostart", label: "Start with Windows", action: "autostart", words: "login startup" },
        { kind: "switch", key: "minimize_animation", label: "Animate minimizing windows", hint: "Windows setting: the effect when a window minimizes or restores", action: "minimize_animation", words: "minimise effect" },
        { kind: "button", label: "Config file", text: "Open folder", action: "config_folder", words: "json" },
      ],
    },
  ];

  const specials = ["autostart", "minimize_animation"];

  function readValue(key) {
    if (specials.includes(key)) return model[key];
    const parts = key.split(".");
    return parts.reduce((node, part) => (node == null ? node : node[part]), model.config);
  }

  function writeValue(key, value) {
    if (specials.includes(key)) {
      model[key] = value;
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

  const searchInput = document.getElementById("search");
  const sidebar = document.getElementById("sidebar");
  const searchIcon = document.getElementById("search-icon");
  let activeSection = sections[0].id;
  const rowElements = [];

  function matches(section, row, query) {
    const haystack = [section.title, row.label, row.hint || "", row.words || ""].join(" ").toLowerCase();
    return query.split(/\s+/).every((word) => haystack.includes(word));
  }

  function showSections() {
    const query = searchInput.value.trim().toLowerCase();
    sidebar.classList.toggle("searching", query !== "");
    sidebar.querySelectorAll("button").forEach((button) => button.classList.toggle("on", button.dataset.id === activeSection));
    let shown = 0;
    document.querySelectorAll("#content h2, #content .group").forEach((node) => {
      const sectionId = node.dataset.section;
      const visibleRows = rowElements.filter((entry) => entry.section.id === sectionId && (query === "" ? sectionId === activeSection : matches(entry.section, entry.row, query)));
      rowElements.filter((entry) => entry.section.id === sectionId).forEach((entry) => {
        entry.element.hidden = !visibleRows.includes(entry);
      });
      node.hidden = visibleRows.length === 0;
      if (node.tagName === "H2") shown += visibleRows.length;
    });
    empty.hidden = shown > 0;
    content.scrollTop = 0;
  }

  const empty = document.createElement("div");
  empty.className = "empty";
  empty.textContent = "No settings match your search";

  function build() {
    content.textContent = "";
    sidebar.textContent = "";
    refreshers.length = 0;
    rowElements.length = 0;
    searchIcon.innerHTML = Icons.svg("search");
    sections.forEach((section) => {
      const nav = document.createElement("button");
      nav.dataset.id = section.id;
      nav.innerHTML = '<svg viewBox="0 0 24 24" aria-hidden="true">' + navIcons[section.id] + "</svg><span></span>";
      nav.lastChild.textContent = section.title;
      nav.addEventListener("click", () => {
        activeSection = section.id;
        showSections();
      });
      sidebar.appendChild(nav);
      const heading = document.createElement("h2");
      heading.textContent = section.title;
      heading.dataset.section = section.id;
      const group = document.createElement("div");
      group.className = "group";
      group.dataset.section = section.id;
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
        rowElements.push({ section, row, element });
      });
      content.append(heading, group);
    });
    content.appendChild(empty);
    refreshAll();
    showSections();
  }

  searchInput.addEventListener("input", showSections);

  titlebar.addEventListener("pointerdown", (event) => {
    if (event.target.closest("button") || event.button !== 0) return;
    send({ type: "drag" });
  });
  closeButton.innerHTML = Icons.svg("close");
  closeButton.addEventListener("click", () => send({ type: "close" }));
  document.addEventListener("keydown", (event) => {
    if (event.key === "Escape") {
      if (searchInput.value) {
        searchInput.value = "";
        showSections();
      } else {
        send({ type: "close" });
      }
    } else if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === "f") {
      event.preventDefault();
      searchInput.focus();
    }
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
      searchInput.value = "";
      if (model) showSections();
    },
    hidden() {
      windowEl.classList.remove("open");
    },
  };

  send({ type: "ready" });
})();
