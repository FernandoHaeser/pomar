(function (root, factory) {
  const api = factory();
  if (typeof module === "object" && module.exports) module.exports = api;
  else root.DockGeometry = api;
})(typeof self !== "undefined" ? self : this, function () {
  function layoutShifts(extras, sideMargin) {
    const total = extras.reduce((sum, value) => sum + value, 0);
    const room = Math.min(22, Math.max(0, sideMargin - 2));
    const factor = total > 0 ? Math.min(1, room / (total / 2)) : 1;
    let before = 0;
    return extras.map((extra) => {
      const shift = (before + extra / 2 - total / 2) * factor;
      before += extra;
      return shift;
    });
  }

  function fitIconSize(count, iconSize, gap, chrome, available, minSize) {
    if (!(count > 0) || !isFinite(available) || available <= 0) return { icon: iconSize, gap };
    const natural = chrome + count * (iconSize + gap);
    if (natural <= available) return { icon: iconSize, gap };
    const factor = Math.max(0, available - chrome) / (count * (iconSize + gap));
    const icon = Math.max(minSize, Math.floor(iconSize * factor * 2) / 2);
    return { icon, gap: Math.max(2, (gap * icon) / iconSize) };
  }

  function glassGrowth(rowStart, rowEnd, firstEdge, lastEdge, minMargin) {
    const before = Math.max(0, rowStart + minMargin - firstEdge);
    const after = Math.max(0, lastEdge + minMargin - rowEnd);
    return { before: Math.round(before * 2) / 2, after: Math.round(after * 2) / 2 };
  }

  function iconTransform(shift, scale, vertical) {
    if (scale === 1 && Math.abs(shift) < 0.05) return "";
    const move = vertical ? "translateY(" + shift.toFixed(2) + "px)" : "translateX(" + shift.toFixed(2) + "px)";
    return move + " scale(" + scale.toFixed(4) + ")";
  }

  function dotTranslate(shift, scale, vertical) {
    if (scale === 1 && Math.abs(shift) < 0.05) return "";
    return vertical ? "0 " + shift.toFixed(2) + "px" : shift.toFixed(2) + "px 0";
  }

  function dotCenter(slotCenter, shift) {
    return slotCenter + shift;
  }

  function iconCenter(slotCenter, shift) {
    return slotCenter + shift;
  }

  return { layoutShifts, fitIconSize, glassGrowth, iconTransform, dotTranslate, dotCenter, iconCenter };
});
