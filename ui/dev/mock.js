(() => {
  const palette = ["#ff6b6b", "#feca57", "#48dbfb", "#1dd1a1", "#5f27cd", "#ff9ff3", "#54a0ff", "#ee5253"];
  const glyph = (color, index) =>
    "data:image/svg+xml;utf8," +
    encodeURIComponent(
      '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64">' +
        '<rect x="3" y="3" width="58" height="58" rx="15" fill="' + color + '"/>' +
        '<circle cx="32" cy="32" r="' + (8 + (index % 4) * 3) + '" fill="rgba(255,255,255,0.85)"/>' +
        "</svg>"
    );
  const names = ["Files", "Browser", "Notes", "Calculator", "Paint", "Terminal", "Music", "Mail"];
  const runningIds = new Set(["Browser", "Terminal", "Music"]);
  const items = names.map((name, index) => ({
    id: name.toLowerCase(),
    name,
    icon: glyph(palette[index % palette.length], index),
    running: runningIds.has(name),
    pinned: index < 6,
  }));
  window.ipc = {
    postMessage(raw) {
      const message = JSON.parse(raw);
      window.__sent = (window.__sent || []).concat([message]);
    },
  };
  window.addEventListener("load", () => {
    window.pomar.update({
      settings: { icon_size: 48, max_scale: 1.5, magnify_radius: 130, shelf_height: 72, headroom: 72, side_margin: 30 },
      items,
    });
  });
})();
