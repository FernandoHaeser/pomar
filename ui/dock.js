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
  const MIN_RESIZE = 32;
  const MAX_RESIZE = 128;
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
    grip: null,
    gripAfter: -1,
    heldSettings: null,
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
    extent: { before: 0, after: 0, rise: 0 },
    fit: { icon: 56, gap: 16 },
    velocity: [],
    lastTime: 0,
    labelHeld: false,
    reorder: null,
    pendingOrder: null,
    pendingUntil: 0,
    pendingPinned: true,
    suppressClick: false,
    deferred: null,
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
    return items.map((i) => DockGeometry.itemKey(i)).join("\n");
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
    const before = measureSlots();
    row.textContent = "";
    state.slots = [];
    state.current = [];
    state.velocity = [];
    let separatorAdded = false;
    state.grip = null;
    state.gripAfter = -1;
    const hasPinned = items.some((i) => i.pinned);
    items.forEach((item, index) => {
      if (!item.pinned && hasPinned && !separatorAdded) {
        state.grip = makeGrip();
        state.gripAfter = state.slots.length - 1;
        row.appendChild(state.grip);
        separatorAdded = true;
      }
      const slot = document.createElement("div");
      slot.className = "slot" + (item.running ? " running" : "");
      const button = document.createElement("button");
      button.className = "item";
      button.type = "button";
      button.setAttribute("aria-label", item.name);
      const image = buildIcon(item);
      const dot = document.createElement("div");
      dot.className = "dot";
      button.appendChild(image);
      slot.appendChild(button);
      slot.appendChild(dot);
      row.appendChild(slot);
      button.addEventListener("click", () => {
        if (state.suppressClick) {
          state.suppressClick = false;
          return;
        }
        onActivate(index, image);
      });
      button.addEventListener("pointerdown", (event) => startReorder(event, index));
      button.addEventListener("contextmenu", (event) => {
        event.preventDefault();
        event.stopPropagation();
        send({ type: "contextmenu", id: state.items[index].id });
      });
      state.slots.push({ element: slot, button, dot, index, id: item.id });
      state.current.push(1);
      state.velocity.push(0);
    });
    if (!separatorAdded) {
      state.grip = makeGrip();
      state.gripAfter = state.slots.length - 1;
      row.appendChild(state.grip);
    }
    animateRearrangement(before);
    reportLayout();
  }

  function buildIcon(item) {
    if (DockGeometry.iconMode(item) === "glyph") return buildGlassIcon(item);
    const image = document.createElement("img");
    image.className = "icon";
    image.alt = "";
    image.draggable = false;
    image.src = item.icon || FALLBACK_ICON;
    image.addEventListener("error", () => {
      image.src = FALLBACK_ICON;
    });
    return image;
  }

  function buildGlassIcon(item) {
    const tile = document.createElement("div");
    tile.className = "icon glass";
    const glyph = document.createElement("img");
    glyph.className = "glyph";
    glyph.alt = "";
    glyph.draggable = false;
    glyph.src = item.icon || FALLBACK_ICON;
    glyph.addEventListener("error", () => {
      tile.classList.add("broken");
    });
    tile.appendChild(glyph);
    return tile;
  }

  const REARRANGE_MS = 240;

  function measureSlots() {
    const positions = new Map();
    state.slots.forEach((slot) => {
      const rect = slot.element.getBoundingClientRect();
      positions.set(slot.id, state.vertical ? rect.top : rect.left);
    });
    return positions;
  }

  function animateRearrangement(before) {
    if (!before.size) return;
    const moving = [];
    state.slots.forEach((slot) => {
      const rect = slot.element.getBoundingClientRect();
      const now = state.vertical ? rect.top : rect.left;
      if (!before.has(slot.id)) {
        slot.element.classList.add("entering");
        slot.element.addEventListener("animationend", () => slot.element.classList.remove("entering"), { once: true });
        return;
      }
      const delta = before.get(slot.id) - now;
      if (Math.abs(delta) < 0.5) return;
      slot.element.style.transition = "none";
      slot.element.style.transform = state.vertical ? "translateY(" + delta + "px)" : "translateX(" + delta + "px)";
      moving.push(slot);
    });
    if (!moving.length) return;
    void row.offsetWidth;
    moving.forEach((slot) => {
      slot.element.style.transition = "transform " + REARRANGE_MS + "ms cubic-bezier(0.2, 0.8, 0.3, 1)";
      slot.element.style.transform = "";
    });
  }

  const REORDER_THRESHOLD = 6;
  const REMOVAL_TIMEOUT_MS = 1800;
  const SETTLE_MS = 200;

  function pinnedCount() {
    return state.items.filter((item) => item.pinned).length;
  }

  function slotPitch(start) {
    if (state.slots.length > start + 1) {
      const a = state.slots[start].element.getBoundingClientRect();
      const b = state.slots[start + 1].element.getBoundingClientRect();
      const pitch = state.vertical ? b.top - a.top : b.left - a.left;
      if (pitch > 0) return pitch;
    }
    return state.fit.icon + state.fit.gap;
  }

  function axisValue(event) {
    return state.vertical ? event.clientY : event.clientX;
  }

  function placeSlot(slot, shift, animate, cross) {
    slot.element.style.transition = animate ? "transform " + SETTLE_MS + "ms cubic-bezier(0.2, 0.8, 0.3, 1)" : "none";
    const along = state.vertical ? "translateY(" + shift.toFixed(2) + "px)" : "translateX(" + shift.toFixed(2) + "px)";
    const across = state.vertical ? "translateX(" + (cross || 0).toFixed(2) + "px)" : "translateY(" + (cross || 0).toFixed(2) + "px)";
    slot.element.style.transform = shift || cross ? along + " " + across : "";
  }

  function hintText() {
    return state.settings.language === "pt" ? "Remover do dock" : "Remove from Dock";
  }

  function showHint(slot) {
    const rect = slot.element.getBoundingClientRect();
    label.textContent = hintText();
    label.style.left = label.style.right = label.style.top = label.style.bottom = "auto";
    if (state.vertical) {
      label.style.top = rect.top + rect.height / 2 + "px";
      const edge = state.settings.position;
      if (edge === "left") label.style.left = Math.max(4, rect.right + 10) + "px";
      else label.style.right = Math.max(4, window.innerWidth - rect.left + 10) + "px";
    } else {
      label.style.left = Math.max(rect.left - 12 - label.offsetWidth / 2, label.offsetWidth / 2 + 4) + "px";
      label.style.top = Math.max(4, rect.top + rect.height / 2 - label.offsetHeight / 2) + "px";
    }
    label.classList.add("visible");
  }

  function setRemoving(slot, removing) {
    if (slot.element.classList.contains("removing") === removing) return;
    slot.element.classList.toggle("removing", removing);
    if (removing) showHint(slot);
    else label.classList.remove("visible");
  }

  function startReorder(event, index) {
    if (event.button !== 0 || state.resizing || state.reorder) return;
    const origin = axisValue(event);
    const pinnedItem = state.items[index].pinned;
    const start = pinnedItem ? 0 : pinnedCount();
    const count = pinnedItem ? start : state.items.length - start;
    const pitch = slotPitch(start);
    const crossOrigin = state.vertical ? event.clientX : event.clientY;
    const drag = { index, origin, pitch, count, active: false, to: index, pointerId: event.pointerId, removing: false };
    const holder = event.currentTarget;
    const move = (e) => {
      const offset = axisValue(e) - origin;
      const crossNow = (state.vertical ? e.clientX : e.clientY) - crossOrigin;
      if (!drag.active) {
        if (Math.abs(offset) < REORDER_THRESHOLD && Math.abs(crossNow) < REORDER_THRESHOLD) return;
        drag.active = true;
        state.reorder = drag;
        state.active = false;
        label.classList.remove("visible");
        holder.setPointerCapture(drag.pointerId);
        state.slots[index].element.style.zIndex = "5";
        schedule();
      }
      const lower = (start - index) * pitch;
      const upper = (start + count - 1 - index) * pitch;
      const clamped = Math.max(lower - pitch / 2, Math.min(upper + pitch / 2, offset));
      const crossOffset = crossNow;
      const position = state.settings.position;
      drag.removing = pinnedItem && DockGeometry.isRemoval(position, crossOffset, state.fit.icon);
      drag.to = drag.removing ? index : start + DockGeometry.reorderTarget(index - start, clamped, pitch, count);
      const lift = pinnedItem ? DockGeometry.outwardShift(position, crossOffset, state.fit.icon) : 0;
      state.slots.forEach((slot, i) => {
        if (i === index) placeSlot(slot, clamped, false, lift);
        else placeSlot(slot, DockGeometry.reorderShift(i, index, drag.to, pitch), true, 0);
      });
      setRemoving(state.slots[index], drag.removing);
    };
    const finish = () => {
      holder.removeEventListener("pointermove", move);
      holder.removeEventListener("pointerup", finish);
      holder.removeEventListener("pointercancel", finish);
      if (!drag.active) return;
      state.suppressClick = true;
      setTimeout(() => {
        state.suppressClick = false;
      }, 0);
      if (drag.removing) {
        finishRemoval(drag, index);
        return;
      }
      setRemoving(state.slots[index], false);
      placeSlot(state.slots[index], (drag.to - index) * pitch, true, 0);
      const ids = state.items.filter((item) => item.pinned === pinnedItem).map((item) => item.id);
      const order = DockGeometry.movedOrder(ids, index - start, drag.to - start);
      setTimeout(() => {
        state.reorder = null;
        if (drag.to !== index) {
          state.pendingOrder = order;
          state.pendingPinned = pinnedItem;
          state.pendingUntil = Date.now() + 2500;
          send({ type: pinnedItem ? "reorder" : "reorder_open", order });
          render(applyPendingOrder(state.deferred ? state.deferred.items : state.items));
        } else {
          state.slots.forEach((slot) => {
            slot.element.style.zIndex = "";
            placeSlot(slot, 0, false);
          });
          if (state.deferred) render(applyPendingOrder(state.deferred.items));
        }
        state.deferred = null;
        schedule();
      }, SETTLE_MS);
    };
    holder.addEventListener("pointermove", move);
    holder.addEventListener("pointerup", finish);
    holder.addEventListener("pointercancel", finish);
  }

  function finishRemoval(drag, index) {
    const slot = state.slots[index];
    const id = state.items[index].id;
    slot.element.classList.add("gone");
    label.classList.remove("visible");
    send({ type: "unpin", id });
    setTimeout(() => {
      state.reorder = null;
      if (state.deferred) render(applyPendingOrder(state.deferred.items));
      state.deferred = null;
      schedule();
    }, SETTLE_MS);
    setTimeout(() => {
      if (!slot.element.isConnected) return;
      slot.element.classList.remove("gone", "removing");
      slot.element.style.zIndex = "";
      placeSlot(slot, 0, true, 0);
    }, REMOVAL_TIMEOUT_MS);
  }

  function applyPendingOrder(items) {
    if (!state.pendingOrder) return items;
    if (Date.now() > state.pendingUntil) {
      state.pendingOrder = null;
      return items;
    }
    const group = state.pendingPinned;
    const pinned = items.filter((item) => item.pinned === group);
    const current = pinned.map((item) => item.id);
    if (current.join("\n") === state.pendingOrder.join("\n")) {
      state.pendingOrder = null;
      return items;
    }
    const rank = (item) => {
      const at = state.pendingOrder.indexOf(item.id);
      return at < 0 ? Number.MAX_SAFE_INTEGER : at;
    };
    const sorted = pinned.slice().sort((a, b) => rank(a) - rank(b));
    return group ? sorted.concat(items.filter((item) => !item.pinned)) : items.filter((item) => item.pinned).concat(sorted);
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
    const limits = DockGeometry.resizeLimits(
      state.items.length + 1,
      FULL_GAP,
      FIT_CHROME,
      state.settings.max_length || Infinity,
      MIN_RESIZE,
      MAX_RESIZE
    );
    let sent = origin.size;
    let pending = 0;
    const apply = () => {
      pending = 0;
      const delta = position === "bottom" ? origin.y - lastY : position === "left" ? lastX - origin.x : origin.x - lastX;
      const size = DockGeometry.clampSize(origin.size + delta, limits);
      if (size !== sent) {
        sent = size;
        applyLiveSize(size);
      }
      showSize(grip, size);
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
      if (state.heldSettings) {
        const held = state.heldSettings;
        state.heldSettings = null;
        window.pomar.settings(held);
      }
    };
    grip.addEventListener("pointermove", move);
    grip.addEventListener("pointerup", finish);
    grip.addEventListener("pointercancel", finish);
    showSize(grip, origin.size);
  }

  function applyLiveSize(size) {
    const extra = state.settings.shelf_height - state.settings.icon_size;
    state.settings.icon_size = size;
    state.settings.shelf_height = size + extra;
    applyFit();
    const box = row.getBoundingClientRect();
    const length = state.vertical ? box.height : box.width;
    state.reportedLength = length;
    state.reportedIcon = state.fit.icon;
    send({ type: "resize", icon_size: size, length, fit_icon: state.fit.icon });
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
    placeGrip(icon_size);
    reportExtent(icon_size);
    updateLabel(hovered, icon_size);
    if (moving) schedule();
    else state.lastTime = 0;
  }

  function placeGrip(iconSize) {
    if (!state.grip) return;
    const motion = (index) =>
      index >= 0 && index < state.slots.length ? { shift: state.shift[index] || 0, scale: state.current[index] } : null;
    const previous = motion(state.gripAfter);
    const next = motion(state.gripAfter + 1);
    state.grip.style.transform = DockGeometry.gripTransform(DockGeometry.gripMotion(previous, next, iconSize), state.vertical);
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
    const peak = Math.max(...state.current);
    let rise = 0;
    if (peak > 1.001) {
      const shelfBox = shelf.getBoundingClientRect();
      const reach = state.slots.reduce((best, slot) => {
        const rect = slot.button.getBoundingClientRect();
        const value = DockGeometry.crossReach(shelfBox, rect, state.settings.position);
        return Math.max(best, value);
      }, 0);
      rise = Math.round(reach * 2) / 2 + (reach > 0 ? EXTENT_MARGIN / 2 : 0);
    }
    if (growth.before !== state.extent.before || growth.after !== state.extent.after || rise !== state.extent.rise) {
      state.extent = { ...growth, rise };
      send({ type: "extent", before: growth.before, after: growth.after, rise });
    }
  }

  function updateLabel(index, iconSize) {
    if (state.reorder) return;
    if (index < 0 || state.labelHeld) {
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
    if (state.resizing || state.reorder) return;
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
    dropHint(active) {
      root.classList.toggle("drop-hint", !!active);
    },
    holdLabel(held) {
      state.labelHeld = !!held;
      if (held) label.classList.remove("visible");
    },
    settings(next) {
      if (state.resizing) {
        state.heldSettings = next;
        return;
      }
      state.extent = { before: -1, after: -1, rise: -1 };
      applySettings(next);
    },
    update(payload) {
      if (state.reorder) {
        state.deferred = payload;
        return;
      }
      state.extent = { before: -1, after: -1, rise: -1 };
      render(applyPendingOrder(payload.items));
      reportLayout();
    },
    pointer(x, y) {
      track(x, y);
    },
  };

  send({ type: "ready" });
})();
