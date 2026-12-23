(() => {
  const stage = document.getElementById("stage");
  const actions = document.getElementById("actions");
  const dots = document.getElementById("dots");
  const langButton = document.getElementById("lang");
  const CHECK = '<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M5 12.5l4.5 4.5L19 7.5"/></svg>';

  const state = {
    mode: "install",
    lang: "en",
    version: "",
    license: "",
    dir: "",
    startup: true,
    desktop: false,
    hideTaskbar: true,
    accepted: false,
    launch: true,
    removeSettings: false,
    screen: "",
    error: "",
    finished: false,
  };

  function send(message) {
    if (window.ipc && window.ipc.postMessage) window.ipc.postMessage(JSON.stringify(message));
  }

  const t = () => window.STRINGS[state.lang];
  const flows = {
    install: ["welcome", "license", "options", "progress", "done"],
    uninstall: ["confirm", "progress", "done"],
  };

  function el(tag, className, html) {
    const node = document.createElement(tag);
    if (className) node.className = className;
    if (html !== undefined) node.innerHTML = html;
    return node;
  }

  function escapeHtml(text) {
    return String(text).replace(/[&<>"]/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" })[c]);
  }

  function switchRow(label, hint, key) {
    const row = el("div", "row");
    const text = el("div", "label", escapeHtml(label) + (hint ? "<small>" + escapeHtml(hint) + "</small>" : ""));
    const toggle = el("button", "switch" + (state[key] ? " on" : ""));
    toggle.setAttribute("role", "switch");
    toggle.setAttribute("aria-checked", state[key]);
    toggle.addEventListener("click", () => {
      state[key] = !state[key];
      toggle.classList.toggle("on", state[key]);
      toggle.setAttribute("aria-checked", state[key]);
    });
    row.append(text, toggle);
    return row;
  }

  function checkbox(label, key, onChange) {
    const box = el("button", "check" + (state[key] ? " on" : ""), '<span class="box">' + CHECK + "</span><span>" + escapeHtml(label) + "</span>");
    box.addEventListener("click", () => {
      state[key] = !state[key];
      box.classList.toggle("on", state[key]);
      if (onChange) onChange();
    });
    return box;
  }

  const builders = {
    welcome() {
      const s = t();
      const node = el("section", "screen");
      const hero = el("div", "hero");
      hero.innerHTML = '<img src="symbol.svg" alt="">';
      const text = el("div");
      text.innerHTML = "<h1>" + escapeHtml(s.welcomeTitle) + "</h1><p>" + escapeHtml(s.welcomeBody) + '</p><div class="version">' + escapeHtml(s.version) + " " + escapeHtml(state.version) + " · Apache-2.0</div>";
      hero.appendChild(text);
      node.appendChild(hero);
      return node;
    },
    license() {
      const s = t();
      const node = el("section", "screen");
      node.innerHTML = "<h2>" + escapeHtml(s.licenseTitle) + "</h2><p>" + escapeHtml(s.licenseBody) + "</p>";
      const box = el("div");
      box.id = "license-text";
      box.textContent = state.license;
      node.appendChild(box);
      node.appendChild(
        checkbox(s.accept, "accepted", () => {
          const next = document.getElementById("btn-next");
          if (next) next.disabled = !state.accepted;
        })
      );
      return node;
    },
    options() {
      const s = t();
      const node = el("section", "screen");
      node.innerHTML = "<h2>" + escapeHtml(s.optionsTitle) + "</h2>";
      const group = el("div", "group");
      const folderRow = el("div", "row");
      folderRow.appendChild(el("div", "label", escapeHtml(s.folder)));
      const path = el("div", "path");
      path.id = "path";
      path.textContent = state.dir;
      path.title = state.dir;
      const browse = el("button", "chip", escapeHtml(s.browse));
      browse.addEventListener("click", () => send({ type: "browse" }));
      folderRow.append(path, browse);
      group.appendChild(folderRow);
      group.appendChild(switchRow(s.startup, s.startupHint, "startup"));
      group.appendChild(switchRow(s.desktop, s.desktopHint, "desktop"));
      group.appendChild(switchRow(s.hideTaskbar, s.hideTaskbarHint, "hideTaskbar"));
      node.appendChild(group);
      const error = el("div", "error");
      error.id = "error";
      error.textContent = state.error;
      node.appendChild(error);
      return node;
    },
    confirm() {
      const s = t();
      const node = el("section", "screen");
      const hero = el("div", "hero");
      hero.innerHTML = '<img src="symbol.svg" alt="">';
      const text = el("div");
      text.innerHTML = "<h1>" + escapeHtml(s.uninstallTitle) + "</h1><p>" + escapeHtml(s.uninstallBody) + "</p>";
      hero.appendChild(text);
      node.appendChild(hero);
      const group = el("div", "group");
      group.appendChild(switchRow(s.removeSettings, s.removeSettingsHint, "removeSettings"));
      node.appendChild(group);
      return node;
    },
    progress() {
      const s = t();
      const node = el("section", "screen");
      node.innerHTML =
        "<h2>" + escapeHtml(state.mode === "install" ? s.installing : s.uninstalling) + '</h2><div class="progress-wrap"><div class="bar"><i id="fill"></i></div><div id="status"></div></div><div class="error" id="error"></div>';
      return node;
    },
    done() {
      const s = t();
      const node = el("section", "screen");
      const install = state.mode === "install";
      node.innerHTML =
        '<div class="done-mark"><svg viewBox="0 0 24 24" aria-hidden="true"><path d="M5 12.5l4.5 4.5L19 7.5"/></svg></div><h1>' +
        escapeHtml(install ? s.doneTitle : s.uninstallDoneTitle) +
        "</h1><p>" +
        escapeHtml(install ? s.doneBody : s.uninstallDoneBody) +
        "</p>";
      if (install) {
        const wrap = el("div");
        wrap.style.marginTop = "20px";
        wrap.appendChild(checkbox(s.launch, "launch"));
        node.appendChild(wrap);
      }
      return node;
    },
  };

  function buttons(screen) {
    const s = t();
    actions.textContent = "";
    const add = (label, className, handler, id) => {
      const button = el("button", "btn " + className, escapeHtml(label));
      if (id) button.id = id;
      button.addEventListener("click", handler);
      actions.appendChild(button);
      return button;
    };
    const flow = flows[state.mode];
    const index = flow.indexOf(screen);
    const previous = flow[index - 1];
    if (screen === "welcome") {
      add(s.cancel, "", () => send({ type: "close" }));
      add(s.next, "primary", () => go("license"), "btn-next");
    } else if (screen === "license") {
      add(s.back, "", () => go(previous));
      add(s.next, "primary", () => go("options"), "btn-next").disabled = !state.accepted;
    } else if (screen === "options") {
      add(s.back, "", () => go(previous));
      add(s.install, "primary", startInstall, "btn-next");
    } else if (screen === "confirm") {
      add(s.cancel, "", () => send({ type: "close" }));
      add(s.uninstall, "primary", startUninstall, "btn-next");
    } else if (screen === "done") {
      add(s.finish, "primary", () => {
        if (state.mode === "install" && state.launch && state.finished) send({ type: "launch" });
        send({ type: "close" });
      }, "btn-next");
    }
  }

  function drawDots(screen) {
    const flow = flows[state.mode];
    dots.textContent = "";
    flow.forEach((name) => dots.appendChild(el("i", name === screen ? "on" : "")));
  }

  function go(screen) {
    const current = stage.querySelector(".screen.active");
    if (current) {
      current.classList.add("leaving");
      current.classList.remove("active");
      setTimeout(() => current.remove(), 320);
    }
    state.screen = screen;
    const node = builders[screen]();
    stage.appendChild(node);
    requestAnimationFrame(() => requestAnimationFrame(() => node.classList.add("active")));
    drawDots(screen);
    if (screen === "progress") actions.textContent = "";
    else buttons(screen);
  }

  function errorText(key) {
    return t().errors[key] || t().errors.generic;
  }

  function startInstall() {
    send({ type: "install", dir: state.dir, startup: state.startup, desktop: state.desktop, hideTaskbar: state.hideTaskbar });
    state.error = "";
    go("progress");
  }

  function startUninstall() {
    send({ type: "uninstall", removeSettings: state.removeSettings });
    go("progress");
  }

  function applyLanguage() {
    langButton.textContent = state.lang === "pt" ? "PT" : "EN";
    document.documentElement.lang = state.lang === "pt" ? "pt-BR" : "en";
    if (state.screen && state.screen !== "progress") {
      const keep = state.screen;
      stage.textContent = "";
      state.screen = "";
      go(keep);
    }
  }

  langButton.addEventListener("click", () => {
    state.lang = state.lang === "pt" ? "en" : "pt";
    applyLanguage();
  });
  document.getElementById("minimize").addEventListener("click", () => send({ type: "minimize" }));
  document.getElementById("close").addEventListener("click", () => send({ type: "close" }));
  document.getElementById("titlebar").addEventListener("pointerdown", (event) => {
    if (event.target.closest("button") || event.button !== 0) return;
    send({ type: "drag" });
  });

  window.setup = {
    init(info) {
      state.mode = info.mode;
      state.lang = info.language;
      state.version = info.version;
      state.license = info.license;
      state.dir = info.defaultDir;
      state.removeSettings = !!info.removeSettings;
      langButton.textContent = state.lang === "pt" ? "PT" : "EN";
      go(flows[state.mode][0]);
    },
    folder(path) {
      state.dir = path;
      const node = document.getElementById("path");
      if (node) {
        node.textContent = path;
        node.title = path;
      }
    },
    progress(step, percent) {
      const fill = document.getElementById("fill");
      const status = document.getElementById("status");
      const labels = state.mode === "install" ? t().steps : t().uninstallSteps;
      if (fill) fill.style.width = percent + "%";
      if (status) status.textContent = labels[step] || "";
    },
    finished(result) {
      if (result.ok) {
        state.finished = true;
        setTimeout(() => go("done"), 450);
        return;
      }
      state.error = errorText(result.error);
      if (state.mode === "install") {
        go("options");
        setTimeout(() => {
          const node = document.getElementById("error");
          if (node) node.textContent = state.error;
        }, 30);
      } else {
        const node = document.getElementById("error");
        if (node) node.textContent = state.error;
        actions.textContent = "";
        const close = el("button", "btn primary", escapeHtml(t().finish));
        close.addEventListener("click", () => send({ type: "close" }));
        actions.appendChild(close);
      }
    },
  };

  send({ type: "ready" });
})();
