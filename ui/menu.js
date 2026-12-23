(() => {
  const root = document.documentElement;
  const menu = document.getElementById("menu");
  let entries = [];
  let active = -1;
  let armed = false;
  let armedAt = 0;
  const BLUR_GRACE_MS = 250;

  function send(message) {
    if (window.ipc && window.ipc.postMessage) window.ipc.postMessage(JSON.stringify(message));
  }

  function setActive(index) {
    active = index;
    entries.forEach((entry, i) => entry.element.classList.toggle("active", i === index));
  }

  function pick(index) {
    const entry = entries[index];
    if (entry) send({ type: "pick", id: entry.item.id });
  }

  function build(items) {
    menu.textContent = "";
    entries = [];
    items.forEach((item) => {
      const li = document.createElement("li");
      if (item.separator) {
        li.className = "divider";
        li.setAttribute("role", "separator");
      } else if (item.header) {
        li.className = "heading";
        li.textContent = item.label;
      } else {
        li.className = "entry" + (item.checked ? " checked" : "");
        li.setAttribute("role", "menuitem");
        li.innerHTML = '<svg class="check" viewBox="0 0 24 24" aria-hidden="true"><path d="M5 12.5l4.5 4.5L19 7.5"/></svg><span></span>';
        li.lastChild.textContent = item.label;
        const index = entries.length;
        li.addEventListener("pointermove", () => setActive(index));
        li.addEventListener("pointerleave", () => setActive(-1));
        li.addEventListener("click", () => pick(index));
        entries.push({ item, element: li });
      }
      menu.appendChild(li);
    });
    active = -1;
  }

  function reportSize() {
    const box = menu.getBoundingClientRect();
    send({ type: "size", width: Math.ceil(box.width), height: Math.ceil(box.height) });
  }

  function move(step) {
    if (!entries.length) return;
    setActive((active + step + entries.length) % entries.length);
  }

  document.addEventListener("keydown", (event) => {
    if (event.key === "Escape") {
      event.preventDefault();
      send({ type: "dismiss" });
    } else if (event.key === "ArrowDown") {
      event.preventDefault();
      move(1);
    } else if (event.key === "ArrowUp") {
      event.preventDefault();
      move(-1);
    } else if (event.key === "Enter" && active >= 0) {
      event.preventDefault();
      pick(active);
    }
  });

  window.addEventListener("focus", () => {
    armed = true;
    armedAt = performance.now();
  });
  window.addEventListener("blur", () => {
    if (armed && performance.now() - armedAt > BLUR_GRACE_MS) {
      armed = false;
      send({ type: "dismiss" });
    }
  });
  document.addEventListener("contextmenu", (event) => event.preventDefault());

  window.pomar = {
    setMode(mode) {
      root.dataset.mode = mode;
    },
    show(items) {
      armed = false;
      menu.classList.remove("open");
      build(items);
      requestAnimationFrame(reportSize);
    },
    shown() {
      if (document.hasFocus()) {
        armed = true;
        armedAt = performance.now();
      }
      requestAnimationFrame(() => menu.classList.add("open"));
    },
    hidden() {
      menu.classList.remove("open");
    },
  };

  send({ type: "ready" });
})();
