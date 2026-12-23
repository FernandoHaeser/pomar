(() => {
  const FALLBACK_ICON =
    "data:image/svg+xml;utf8," +
    encodeURIComponent(
      '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64">' +
        '<defs><linearGradient id="g" x1="0" y1="0" x2="0" y2="1">' +
        '<stop offset="0" stop-color="#8e9aaf"/><stop offset="1" stop-color="#4a5568"/>' +
        "</linearGradient></defs>" +
        '<rect x="4" y="4" width="56" height="56" rx="14" fill="url(#g)"/>' +
        '<rect x="14" y="18" width="36" height="28" rx="4" fill="none" stroke="#fff" stroke-width="3"/>' +
        '<line x1="14" y1="25" x2="50" y2="25" stroke="#fff" stroke-width="3"/>' +
        "</svg>"
    );

  const EXTENT_MARGIN = 10;
  const FULL_GAP = 16;
  const FIT_CHROME = 40;
  const MIN_ICON = 16;
  const SPRING_STIFFNESS = 320;
  const SPRING_DAMPING = 24;
  const root = document.documentElement;
  const face = document.getElementById("face");
  const shelf = document.getElementById("shelf");
  const row = document.getElementById("row");
  const label = document.getElementById("label");

  const state = {
    settings: { icon_size: 56, max_scale: 1.6, magnify_radius: 140, shelf_height: 84, position: "bottom" },
    vertical: false,
    resizing: false,
    shift: [],
    pointerAxis: 0,
    items: [],
    key: "",
    slots: [],
    current: [],
    pointerX: 0,
    pointerY: 0,
    active: false,
    frame: 0,
    reportedLength: 0,
    reportedIcon: 0,
    extent: { before: 0, after: 0 },
    fit: { icon: 56, gap: 16 },
    velocity: [],
    lastTime: 0,
  };

  function send(message) {
    if (window.ipc && window.ipc.postMessage) {
      window.ipc.postMessage(JSON.stringify(message));
    }
  }

  function applySettings(settings) {
    state.settings = settings;
    state.vertical = settings.position === "left" || settings.position === "right";
    root.dataset.edge = settings.position;
    root.dataset.indicators = settings.show_indicators === false ? "off" : "on";
    applyFit();
    state.reportedLength = 0;
    reportLayout();
    schedule();
  }

  function applyFit() {
    const { icon_size, shelf_height, max_length } = state.settings;
    const count = state.items.length + 1;
    const fit = DockGeometry.fitIconSize(count, icon_size, FULL_GAP, FIT_CHROME, max_length || Infinity, MIN_ICON);
    state.fit = fit;
    root.style.setProperty("--icon", fit.icon + "px");
    root.style.setProperty("--gap", fit.gap + "px");
    root.style.setProperty("--shelf-h", shelf_height - icon_size + fit.icon + "px");
  }

  function shelfHeight() {
    return state.settings.shelf_height - state.settings.icon_size + state.fit.icon;
  }

  function buildKey(items) {
    return items.map((i) => [i.id, i.name, i.pinned, i.icon ? i.icon.length : 0].join("|")).join("\n");
  }

  function render(items) {
    state.items = items;
    const key = buildKey(items);
    if (key === state.key) {
      state.slots.forEach((slot, index) => {
        slot.element.classList.toggle("running", items[slot.index].running);
      });
      return;
    }
    state.key = key;
    applyFit();
    row.textContent = "";
    state.slots = [];
    state.current = [];
    state.velocity = [];
    let separatorAdded = false;
    const hasPinned = items.some((i) => i.pinned);
    items.forEach((item, index) => {
      if (!item.pinned && hasPinned && !separatorAdded) {
        row.appendChild(makeGrip());
        separatorAdded = true;
      }
      const slot = document.createElement("div");
      slot.className = "slot" + (item.running ? " running" : "");
      const button = document.createElement("button");
      button.className = "item";
      button.type = "button";
      button.setAttribute("aria-label", item.name);
      const image = document.createElement("img");
      image.className = "icon";
      image.alt = "";
      image.draggable = false;
      image.src = item.icon || FALLBACK_ICON;
      image.addEventListener("error", () => {
        image.src = FALLBACK_ICON;
      });
      const dot = document.createElement("div");
      dot.className = "dot";
      button.appendChild(image);
      slot.appendChild(button);
      slot.appendChild(dot);
      row.appendChild(slot);
      button.addEventListener("click", () => onActivate(index, image));
      button.addEventListener("contextmenu", (event) => {
        event.preventDefault();
        event.stopPropagation();
        send({ type: "contextmenu", id: state.items[index].id });
      });
      state.slots.push({ element: slot, button, dot, index });
      state.current.push(1);
      state.velocity.push(0);
    });
    if (!separatorAdded) row.appendChild(makeGrip());
    reportLayout();
  }

  function makeGrip() {
    const grip = document.createElement("div");
    grip.className = "sep";
    const line = document.createElement("i");
    grip.appendChild(line);
    grip.addEventListener("pointerdown", startResize);
    grip.addEventListener("contextmenu", (event) => {
      event.preventDefault();
      event.stopPropagation();
      send({ type: "contextmenu", id: null, grip: true });
    });
    return grip;
  }

  function startResize(event) {
    if (event.button !== 0) return;
    event.preventDefault();
    const grip = event.currentTarget;
    grip.setPointerCapture(event.pointerId);
    grip.classList.add("dragging");
    state.resizing = true;
    state.active = false;
    schedule();
    const origin = { x: event.screenX, y: event.screenY, size: state.settings.icon_size };
    const position = state.settings.position;
    let sent = origin.size;
    let pending = 0;
    const apply = () => {
      pending = 0;
      const delta = position === "bottom" ? origin.y - lastY : position === "left" ? lastX - origin.x : origin.x - lastX;
      const size = Math.max(32, Math.min(112, Math.round(origin.size + delta)));
      showSize(grip, size);
      if (size !== sent) {
        sent = size;
        send({ type: "resize", icon_size: size });
      }
    };
    let lastX = origin.x;
    let lastY = origin.y;
    const move = (e) => {
      lastX = e.screenX;
      lastY = e.screenY;
      if (!pending) pending = requestAnimationFrame(apply);
    };
    const finish = () => {
      grip.removeEventListener("pointermove", move);
      grip.removeEventListener("pointerup", finish);
      grip.removeEventListener("pointercancel", finish);
      grip.classList.remove("dragging");
      state.resizing = false;
      label.classList.remove("visible");
    };
    grip.addEventListener("pointermove", move);
    grip.addEventListener("pointerup", finish);
    grip.addEventListener("pointercancel", finish);
    showSize(grip, origin.size);
  }

  function showSize(grip, size) {
    const rect = grip.getBoundingClientRect();
    label.textContent = size + " px";
    label.style.left = label.style.right = label.style.top = label.style.bottom = "auto";
    const offset = shelfHeight() + 10;
    if (state.vertical) {
      label.style.top = rect.top + rect.height / 2 + "px";
      if (state.settings.position === "left") label.style.left = offset + "px";
      else label.style.right = offset + "px";
    } else {
      label.style.left = rect.left + rect.width / 2 + "px";
      label.style.bottom = offset + "px";
    }
    label.classList.add("visible");
  }

  function reportLayout() {
    const box = row.getBoundingClientRect();
    const length = state.vertical ? box.height : box.width;
    if (length > 0 && (Math.abs(length - state.reportedLength) > 0.5 || state.fit.icon !== state.reportedIcon)) {
      state.reportedIcon = state.fit.icon;
      state.reportedLength = length;
      send({ type: "layout", length, icon_size: state.fit.icon });
    }
  }

  function onActivate(index, image) {
    const item = state.items[index];
    if (!item.running && state.settings.launch_animation !== false) {
      image.classList.remove("bouncing");
      void image.offsetWidth;
      image.classList.add("bouncing");
      image.addEventListener("animationend", () => image.classList.remove("bouncing"), { once: true });
    }
    send({ type: "activate", id: item.id });
  }

  function falloff(distance, radius) {
    if (distance >= radius) return 0;
    return 0.5 * (1 + Math.cos((Math.PI * distance) / radius));
  }

  function step(now) {
    state.frame = 0;
    const dt = Math.min(0.032, state.lastTime ? (now - state.lastTime) / 1000 : 0.016);
    state.lastTime = now;
    const { max_scale, magnify_radius } = state.settings;
    const icon_size = state.fit.icon;
    let moving = false;
    let hovered = -1;
    const extras = [];
    state.slots.forEach((slot, i) => {
      const rect = slot.element.getBoundingClientRect();
      const center = state.vertical ? rect.top + rect.height / 2 : rect.left + rect.width / 2;
      const distance = Math.abs(state.pointerAxis - center);
      const target = state.active ? 1 + (max_scale - 1) * falloff(distance, magnify_radius) : 1;
      const accel = SPRING_STIFFNESS * (target - state.current[i]) - SPRING_DAMPING * state.velocity[i];
      state.velocity[i] += accel * dt;
      state.current[i] += state.velocity[i] * dt;
      if (Math.abs(state.current[i] - target) < 0.0015 && Math.abs(state.velocity[i]) < 0.02) {
        state.current[i] = target;
        state.velocity[i] = 0;
      } else {
        moving = true;
      }
      extras.push((state.current[i] - 1) * icon_size);
      if (state.active && distance <= rect.width / 2 + 7) hovered = i;
    });
    const shifts = DockGeometry.layoutShifts(extras, state.settings.side_margin);
    state.slots.forEach((slot, i) => {
      const shift = shifts[i];
      const scale = state.current[i];
      state.shift[i] = shift;
      slot.button.style.transform = DockGeometry.iconTransform(shift, scale, state.vertical);
      slot.dot.style.translate = DockGeometry.dotTranslate(shift, scale, state.vertical);
    });
    reportExtent(icon_size);
    updateLabel(hovered, icon_size);
    if (moving) schedule();
    else state.lastTime = 0;
  }

  function reportExtent(iconSize) {
    if (!state.slots.length) return;
    const box = row.getBoundingClientRect();
    const rowStart = state.vertical ? box.top : box.left;
    const rowEnd = state.vertical ? box.bottom : box.right;
    const edgeOf = (i, sign) => {
      const rect = state.slots[i].element.getBoundingClientRect();
      const center = (state.vertical ? rect.top + rect.height / 2 : rect.left + rect.width / 2) + state.shift[i];
      return center + (sign * iconSize * state.current[i]) / 2;
    };
    const last = state.slots.length - 1;
    const growth = DockGeometry.glassGrowth(rowStart, rowEnd, edgeOf(0, -1), edgeOf(last, 1), EXTENT_MARGIN);
    if (growth.before !== state.extent.before || growth.after !== state.extent.after) {
      state.extent = growth;
      send({ type: "extent", before: growth.before, after: growth.after });
    }
  }

  function updateLabel(index, iconSize) {
    if (index < 0) {
      label.classList.remove("visible");
      return;
    }
    const slot = state.slots[index];
    const rect = slot.element.getBoundingClientRect();
    const lift = iconSize * (state.current[index] - 1);
    const shift = state.shift[index] || 0;
    label.textContent = state.items[slot.index].name;
    const offset = shelfHeight() + lift + 8;
    label.style.left = label.style.right = label.style.top = label.style.bottom = "auto";
    if (state.vertical) {
      label.style.top = rect.top + rect.height / 2 + shift + "px";
      if (state.settings.position === "left") label.style.left = offset + "px";
      else label.style.right = offset + "px";
    } else {
      label.style.left = rect.left + rect.width / 2 + shift + "px";
      label.style.bottom = offset + "px";
    }
    label.classList.add("visible");
  }

  let labelFrame = 0;
  let labelSent = "";

  function reportLabel() {
    labelFrame = 0;
    const visible = label.classList.contains("visible");
    let message = { type: "label", visible: false };
    if (visible) {
      const width = label.offsetWidth;
      const height = label.offsetHeight;
      const left = state.vertical ? label.offsetLeft : label.offsetLeft - width / 2;
      const top = state.vertical ? label.offsetTop - height / 2 : label.offsetTop;
      message = { type: "label", visible: true, left, top, width, height };
    }
    const key = JSON.stringify(message);
    if (key === labelSent) return;
    labelSent = key;
    if (window.ipc && window.ipc.postMessage) window.ipc.postMessage(key);
  }

  function scheduleLabelReport() {
    if (!labelFrame) labelFrame = requestAnimationFrame(reportLabel);
  }

  new MutationObserver(scheduleLabelReport).observe(label, {
    attributes: true,
    attributeFilter: ["class", "style"],
    childList: true,
    characterData: true,
    subtree: true,
  });

  function schedule() {
    if (!state.frame) state.frame = requestAnimationFrame(step);
  }

  function inActiveZone(x, y) {
    const { max_scale, position } = state.settings;
    const reach = shelfHeight() + state.fit.icon * (max_scale - 1) + 6;
    if (position === "left") return x <= reach;
    if (position === "right") return x >= window.innerWidth - reach;
    return y >= window.innerHeight - reach;
  }

  function track(x, y) {
    if (state.resizing) return;
    state.pointerX = x;
    state.pointerY = y;
    state.pointerAxis = state.vertical ? y : x;
    state.active = inActiveZone(x, y);
    schedule();
  }

  face.addEventListener("pointermove", (event) => track(event.clientX, event.clientY));

  document.documentElement.addEventListener("pointerleave", () => {
    state.active = false;
    schedule();
  });

  document.addEventListener("contextmenu", (event) => {
    event.preventDefault();
    send({ type: "contextmenu", id: null });
  });

  window.pomar = {
    setMode(mode) {
      root.dataset.mode = mode;
    },
    settings(next) {
      state.extent = { before: -1, after: -1 };
      applySettings(next);
    },
    update(payload) {
      state.extent = { before: -1, after: -1 };
      render(payload.items);
      reportLayout();
    },
    pointer(x, y) {
      track(x, y);
    },
  };

  send({ type: "ready" });
})();
