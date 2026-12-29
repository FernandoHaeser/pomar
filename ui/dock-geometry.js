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

  function crossReach(shelfBox, iconBox, position) {
    if (position === "left") return Math.max(0, iconBox.right - shelfBox.right);
    if (position === "right") return Math.max(0, shelfBox.left - iconBox.left);
    return Math.max(0, shelfBox.top - iconBox.top);
  }

  function reorderTarget(from, offset, pitch, pinnedCount) {
    if (pinnedCount <= 0 || pitch <= 0) return from;
    const moved = Math.round(offset / pitch);
    return Math.max(0, Math.min(pinnedCount - 1, from + moved));
  }

  function reorderShift(index, from, to, pitch) {
    if (index === from) return 0;
    if (to > from && index > from && index <= to) return -pitch;
    if (to < from && index >= to && index < from) return pitch;
    return 0;
  }

  function movedOrder(ids, from, to) {
    const next = ids.slice();
    const [item] = next.splice(from, 1);
    next.splice(to, 0, item);
    return next;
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

  function gripMotion(previous, next, iconSize) {
    const edges = [];
    const scales = [];
    if (previous) {
      edges.push(previous.shift + ((previous.scale - 1) * iconSize) / 2);
      scales.push(previous.scale);
    }
    if (next) {
      edges.push(next.shift - ((next.scale - 1) * iconSize) / 2);
      scales.push(next.scale);
    }
    if (!edges.length) return { shift: 0, scale: 1 };
    const mean = (values) => values.reduce((sum, value) => sum + value, 0) / values.length;
    return { shift: mean(edges), scale: mean(scales) };
  }

  function gripTransform(motion, vertical) {
    if (motion.scale === 1 && Math.abs(motion.shift) < 0.05) return "";
    const move = vertical ? "translateY(" + motion.shift.toFixed(2) + "px)" : "translateX(" + motion.shift.toFixed(2) + "px)";
    const grow = vertical ? "scaleX(" + motion.scale.toFixed(4) + ")" : "scaleY(" + motion.scale.toFixed(4) + ")";
    return move + " " + grow;
  }

  function resizeLimits(count, gap, chrome, available, minSize, maxSize) {
    if (!(count > 0) || !isFinite(available) || available <= 0) return { min: minSize, max: maxSize };
    const fits = Math.floor((available - chrome) / count - gap);
    return { min: minSize, max: Math.max(minSize, Math.min(maxSize, fits)) };
  }

  function clampSize(size, limits) {
    return Math.max(limits.min, Math.min(limits.max, Math.round(size)));
  }

  function outwardSign(position) {
    return position === "left" ? 1 : -1;
  }

  function removalDistance(iconSize) {
    return Math.max(40, Math.round(iconSize * 1.1));
  }

  function isRemoval(position, crossOffset, iconSize) {
    return outwardSign(position) * crossOffset >= removalDistance(iconSize);
  }

  function outwardShift(position, crossOffset, iconSize) {
    const outward = outwardSign(position) * crossOffset;
    const cap = iconSize === undefined ? Infinity : removalDistance(iconSize) + 4;
    return outward > 0 ? outwardSign(position) * Math.min(outward, cap) : 0;
  }

  function dotCenter(slotCenter, shift) {
    return slotCenter + shift;
  }

  function iconCenter(slotCenter, shift) {
    return slotCenter + shift;
  }

  function iconFingerprint(icon) {
    if (!icon) return "0";
    let hash = 2166136261;
    for (let i = 0; i < icon.length; i++) {
      hash ^= icon.charCodeAt(i);
      hash = Math.imul(hash, 16777619) >>> 0;
    }
    return icon.length + ":" + hash.toString(16);
  }

  function iconMode(item) {
    return item.icon_mode === "glyph" ? "glyph" : "raw";
  }

  function itemKey(item) {
    return [item.id, item.name, item.pinned, iconMode(item), iconFingerprint(item.icon)].join("|");
  }

  return { iconFingerprint, iconMode, itemKey, layoutShifts, fitIconSize, glassGrowth, crossReach, reorderTarget, reorderShift, movedOrder, iconTransform, dotTranslate, dotCenter, iconCenter, gripMotion, gripTransform, outwardSign, removalDistance, isRemoval, outwardShift, resizeLimits, clampSize };
});
