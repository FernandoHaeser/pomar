const fs = require("node:fs");
const path = require("node:path");
const vm = require("node:vm");

const uiDirectory = path.join(__dirname, "..", "..", "ui");

class FakeElement {
  constructor(tagName) {
    this.tagName = tagName.toUpperCase();
    this.children = [];
    this.parent = null;
    this.attributes = new Map();
    this.listeners = new Map();
    this.dataset = {};
    this.styleWrites = [];
    this.style = new Proxy(
      {},
      {
        set: (target, name, value) => {
          this.styleWrites.push(name);
          target[name] = value;
          return true;
        },
        get: (target, name) => {
          if (name === "setProperty") return (property, value) => this.styleWrites.push(property);
          return target[name];
        },
      }
    );
    this.classes = new Set();
    this.offsetWidth = 0;
    const classes = this.classes;
    this.classList = {
      add: (...names) => names.forEach((name) => classes.add(name)),
      remove: (...names) => names.forEach((name) => classes.delete(name)),
      contains: (name) => classes.has(name),
      toggle: (name, force) => {
        const enable = force === undefined ? !classes.has(name) : !!force;
        if (enable) classes.add(name);
        else classes.delete(name);
        return enable;
      },
    };
  }

  get className() {
    return [...this.classes].join(" ");
  }

  set className(value) {
    this.classes.clear();
    String(value)
      .split(/\s+/)
      .filter(Boolean)
      .forEach((name) => this.classes.add(name));
  }

  set textContent(value) {
    this.children.forEach((child) => {
      child.parent = null;
    });
    this.children = [];
    this.text = String(value);
  }

  setAttribute(name, value) {
    this.attributes.set(name, String(value));
  }

  getAttribute(name) {
    return this.attributes.has(name) ? this.attributes.get(name) : null;
  }

  appendChild(child) {
    child.parent = this;
    this.children.push(child);
    return child;
  }

  addEventListener(type, handler, options) {
    const list = this.listeners.get(type) || [];
    list.push({ handler, once: !!(options && options.once) });
    this.listeners.set(type, list);
  }

  dispatch(type, event = {}) {
    const list = this.listeners.get(type) || [];
    list.slice().forEach((entry) => {
      if (entry.once) list.splice(list.indexOf(entry), 1);
      entry.handler({ type, target: this, preventDefault() {}, stopPropagation() {}, ...event });
    });
  }

  getBoundingClientRect() {
    return { left: 0, top: 0, right: 0, bottom: 0, width: 0, height: 0 };
  }
}

function loadDock() {
  const elements = {};
  const documentElement = new FakeElement("html");
  ["face", "shelf", "row", "label"].forEach((id) => {
    elements[id] = new FakeElement("div");
  });
  const sent = [];
  const sandbox = {
    document: {
      documentElement,
      getElementById: (id) => elements[id],
      createElement: (tag) => new FakeElement(tag),
      addEventListener() {},
    },
    requestAnimationFrame: () => 1,
    cancelAnimationFrame() {},
    MutationObserver: class {
      observe() {}
      disconnect() {}
    },
    innerWidth: 1280,
    innerHeight: 720,
    ipc: { postMessage: (raw) => sent.push(raw) },
    DockGeometry: require(path.join(uiDirectory, "dock-geometry.js")),
  };
  sandbox.window = sandbox;
  vm.createContext(sandbox);
  vm.runInContext(fs.readFileSync(path.join(uiDirectory, "dock.js"), "utf8"), sandbox, { filename: "dock.js" });
  const messages = () => sent.map((raw) => (raw.startsWith("{") ? JSON.parse(raw) : raw));
  const slots = () => elements.row.children.filter((child) => child.classes.has("slot"));
  const iconOf = (slot) => slot.children.find((child) => child.classes.has("item")).children[0];
  const buttonOf = (slot) => slot.children.find((child) => child.classes.has("item"));
  return {
    pomar: sandbox.pomar,
    row: elements.row,
    slots,
    iconOf,
    buttonOf,
    messages,
    update: (items) => sandbox.window.pomar.update({ items }),
  };
}

function loadMock() {
  const updates = [];
  const listeners = {};
  const sandbox = {
    pomar: { update: (payload) => updates.push(payload) },
    addEventListener: (type, handler) => {
      listeners[type] = handler;
    },
  };
  sandbox.window = sandbox;
  vm.createContext(sandbox);
  vm.runInContext(fs.readFileSync(path.join(uiDirectory, "dev", "mock.js"), "utf8"), sandbox, { filename: "mock.js" });
  listeners.load();
  return updates;
}

module.exports = { FakeElement, loadDock, loadMock };
