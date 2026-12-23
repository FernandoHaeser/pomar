(() => {
  const root = document.documentElement;
  const panel = document.getElementById("panel");
  const input = document.getElementById("query");
  const list = document.getElementById("list");
  const state = { items: [], selected: 0, seq: 0, shownSeq: -1 };

  const glyphs = {
    app: '<rect x="4" y="4" width="7" height="7" rx="2"/><rect x="13" y="4" width="7" height="7" rx="2"/><rect x="4" y="13" width="7" height="7" rx="2"/><rect x="13" y="13" width="7" height="7" rx="2"/>',
    folder: '<path d="M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z"/>',
    file: '<path d="M7 3h7l5 5v11a2 2 0 0 1-2 2H7a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2z"/><path d="M14 3v5h5"/>',
    setting: '<circle cx="12" cy="12" r="3.2"/><path d="M12 3v2.5M12 18.5V21M3 12h2.5M18.5 12H21M5.6 5.6l1.8 1.8M16.6 16.6l1.8 1.8M18.4 5.6l-1.8 1.8M7.4 16.6l-1.8 1.8"/>',
    command: '<path d="m5 8 4 4-4 4"/><path d="M12 17h7"/>',
    calc: '<rect x="5" y="3" width="14" height="18" rx="3"/><path d="M8.5 8h7M9 13h1M14 13h1M9 17h1M14 17h1"/>',
    web: '<circle cx="12" cy="12" r="8.5"/><path d="M3.5 12h17M12 3.5c2.6 2.7 2.6 14.3 0 17M12 3.5c-2.6 2.7-2.6 14.3 0 17"/>',
  };

  function send(message) {
    if (window.ipc && window.ipc.postMessage) window.ipc.postMessage(JSON.stringify(message));
  }

  function esc(text) {
    return String(text).replace(/[&<>"']/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" })[c]);
  }

  function render(entering) {
    list.innerHTML = state.items
      .map((item, index) => {
        const visual = item.icon
          ? '<img class="glyph-image" alt="" src="' + esc(item.icon) + '">'
          : '<span class="glyph"><svg viewBox="0 0 24 24" aria-hidden="true">' + (glyphs[item.glyph] || glyphs.app) + "</svg></span>";
        return (
          '<li class="row ' + esc(item.kind) + (index === state.selected ? " selected" : "") + (entering ? " enter" : "") + '" style="--i:' + Math.min(index, 8) + '" role="option" data-index="' + index + '">' +
          visual +
          '<span class="text"><span class="title">' + esc(item.title) + "</span>" +
          (item.subtitle ? '<span class="subtitle">' + esc(item.subtitle) + "</span>" : "") +
          "</span>" +
          '<span class="label">' + esc(item.label) + "</span>" +
          '<span class="shortcut">' + (index < 9 ? "Ctrl " + (index + 1) : "") + "</span></li>"
        );
      })
      .join("");
  }

  function select(index) {
    if (!state.items.length) return;
    state.selected = (index + state.items.length) % state.items.length;
    list.querySelectorAll(".row").forEach((row, i) => row.classList.toggle("selected", i === state.selected));
    const row = list.children[state.selected];
    if (row && row.scrollIntoView) row.scrollIntoView({ block: "nearest" });
  }

  function activate(index, mode) {
    const item = state.items[index];
    if (!item) return;
    if (item.copy && navigator.clipboard) navigator.clipboard.writeText(item.copy).catch(() => {});
    send({ type: "activate", id: item.id, mode: mode || "open" });
  }

  function reportSize() {
    send({ type: "size", height: panel.offsetHeight });
  }

  input.addEventListener("input", () => {
    state.seq += 1;
    send({ type: "query", seq: state.seq, text: input.value });
  });

  let metaTap = false;

  document.addEventListener("keyup", (event) => {
    if (event.key === "Meta" && metaTap) {
      metaTap = false;
      send({ type: "close" });
    }
  });

  document.addEventListener("keydown", (event) => {
    const key = event.key;
    metaTap = key === "Meta" && !event.repeat ? true : key === "Meta" && metaTap;
    if (key === "Escape") {
      event.preventDefault();
      send({ type: "close" });
    } else if (key === "ArrowDown") {
      event.preventDefault();
      select(state.selected + 1);
    } else if (key === "ArrowUp") {
      event.preventDefault();
      select(state.selected - 1);
    } else if (key === "Enter") {
      event.preventDefault();
      activate(state.selected, event.ctrlKey ? "folder" : "open");
    } else if (event.ctrlKey && key >= "1" && key <= "9") {
      event.preventDefault();
      activate(Number(key) - 1, "open");
    } else if (key === "Tab") {
      event.preventDefault();
      select(state.selected + (event.shiftKey ? -1 : 1));
    }
  });

  list.addEventListener("mousemove", (event) => {
    const row = event.target.closest(".row");
    if (row && Number(row.dataset.index) !== state.selected) select(Number(row.dataset.index));
  });

  list.addEventListener("click", (event) => {
    const row = event.target.closest(".row");
    if (row) activate(Number(row.dataset.index), event.ctrlKey ? "folder" : "open");
  });

  new ResizeObserver(reportSize).observe(panel);

  window.pomar = {
    setMode(mode) {
      root.dataset.mode = mode;
    },
    results(payload) {
      if (payload.seq < state.shownSeq) return;
      state.shownSeq = payload.seq;
      if (payload.seq !== state.seq && payload.query !== input.value.trim()) return;
      const sameList = payload.items.length === state.items.length && payload.items.every((item, i) => item.id === state.items[i].id);
      const entering = state.items.length === 0 && payload.items.length > 0;
      state.items = payload.items;
      if (!sameList) state.selected = 0;
      render(entering);
      if (sameList) select(state.selected);
    },
    shown() {
      input.value = "";
      state.items = [];
      state.selected = 0;
      state.seq += 1;
      state.shownSeq = state.seq - 1;
      render();
      panel.classList.add("open");
      input.focus();
      send({ type: "query", seq: state.seq, text: "" });
    },
    hidden() {
      panel.classList.remove("open");
    },
  };

  send({ type: "ready" });
})();
