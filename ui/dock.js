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
    root.style.setProperty("--icon", settings.icon_size + "px");
    root.style.setProperty("--shelf-h", settings.shelf_height + "px");
    state.reportedLength = 0;
    reportLayout();
    schedule();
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
    row.textContent = "";
    state.slots = [];
    state.current = [];
    state.velocity = [];
    let separatorAdded = false;
    const hasPinned = items.some((i) => i.pinned);
    items.forEach((item, index) => {
      if (!item.pinned && hasPinned && !separatorAdded) {
        const separator = document.createElement("div");
        separator.className = "sep";
        row.appendChild(separator);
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
      state.slots.push({ element: slot, button, index });
      state.current.push(1);
      state.velocity.push(0);
    });
    reportLayout();
  }

  function reportLayout() {
    const box = row.getBoundingClientRect();
    const length = state.vertical ? box.height : box.width;
    if (length > 0 && Math.abs(length - state.reportedLength) > 0.5) {
      state.reportedLength = length;
      send({ type: "layout", length });
    }
  }

  function onActivate(index, image) {
    const item = state.items[index];
    if (!item.running) {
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
    const { max_scale, magnify_radius, icon_size } = state.settings;
    let moving = false;
    let hovered = -1;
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
      slot.button.style.transform = state.current[i] === 1 ? "" : "scale(" + state.current[i].toFixed(4) + ")";
      if (state.active && distance <= rect.width / 2 + 7) hovered = i;
    });
    updateLabel(hovered, icon_size);
    if (moving) schedule();
    else state.lastTime = 0;
  }

  function updateLabel(index, iconSize) {
    if (index < 0) {
      label.classList.remove("visible");
      return;
    }
    const slot = state.slots[index];
    const rect = slot.element.getBoundingClientRect();
    const lift = iconSize * (state.current[index] - 1);
    label.textContent = state.items[slot.index].name;
    const offset = state.settings.shelf_height + lift + 8;
    label.style.left = label.style.right = label.style.top = label.style.bottom = "auto";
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

  function schedule() {
    if (!state.frame) state.frame = requestAnimationFrame(step);
  }

  function inActiveZone(x, y) {
    const { icon_size, max_scale, shelf_height, position } = state.settings;
    const reach = shelf_height + icon_size * (max_scale - 1) + 6;
    if (position === "left") return x <= reach;
    if (position === "right") return x >= window.innerWidth - reach;
    return y >= window.innerHeight - reach;
  }

  function track(x, y) {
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
      applySettings(next);
    },
    update(payload) {
      render(payload.items);
      reportLayout();
    },
    pointer(x, y) {
      track(x, y);
    },
  };

  send({ type: "ready" });
})();
