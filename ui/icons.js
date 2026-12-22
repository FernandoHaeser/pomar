(() => {
  const paths = {
    wifi:
      '<path d="M2.5 9a14 14 0 0 1 19 0"/><path d="M5.6 12.4a9.6 9.6 0 0 1 12.8 0"/><path d="M8.8 15.8a5 5 0 0 1 6.4 0"/><circle cx="12" cy="19.2" r="1.1" fill="currentColor"/>',
    "wifi-off":
      '<path d="M2.5 9a14 14 0 0 1 19 0" opacity=".45"/><path d="M5.6 12.4a9.6 9.6 0 0 1 12.8 0" opacity=".45"/><path d="M8.8 15.8a5 5 0 0 1 6.4 0" opacity=".45"/><path d="M4 3.5l16 17"/>',
    ethernet:
      '<rect x="4" y="5" width="16" height="10" rx="2.5"/><path d="M8.5 15v3.5M12 15v3.5M15.5 15v3.5M6.5 20.5h11"/><path d="M8.5 9v2M12 9v2M15.5 9v2"/>',
    "ethernet-alert":
      '<rect x="4" y="5" width="14" height="10" rx="2.5"/><path d="M8 15v3.5M11 15v3.5M14 15v3.5M6 20.5h10"/><path d="M21 4v4.5"/><circle cx="21" cy="11" r=".9" fill="currentColor"/>',
    "wifi-alert":
      '<path d="M2.5 9a14 14 0 0 1 16-2.2" /><path d="M5.6 12.4a9.6 9.6 0 0 1 10-1.8"/><path d="M8.8 15.8a5 5 0 0 1 6.4 0"/><circle cx="12" cy="19.2" r="1.1" fill="currentColor"/><path d="M21 4v4.5"/><circle cx="21" cy="11" r=".9" fill="currentColor"/>',
    "network-off":
      '<rect x="4" y="5" width="16" height="10" rx="2.5" opacity=".45"/><path d="M8.5 15v3.5M12 15v3.5M15.5 15v3.5M6.5 20.5h11" opacity=".45"/><path d="M4 3.5l16 17"/>',
    bluetooth: '<path d="M7 7.5l10 9-5 4.5V3l5 4.5-10 9"/>',
    "bluetooth-off": '<path d="M7 7.5l10 9-5 4.5V3l5 4.5-10 9" opacity=".45"/><path d="M4 3.5l16 17"/>',
    volume:
      '<path d="M4 9.5h3.5L12 5.5v13l-4.5-4H4z"/><path d="M15.5 9a4.2 4.2 0 0 1 0 6"/><path d="M18.2 6.4a8 8 0 0 1 0 11.2"/>',
    "volume-low": '<path d="M4 9.5h3.5L12 5.5v13l-4.5-4H4z"/><path d="M15.5 9a4.2 4.2 0 0 1 0 6"/>',
    "volume-mute": '<path d="M4 9.5h3.5L12 5.5v13l-4.5-4H4z"/><path d="M16 9.5l5 5M21 9.5l-5 5"/>',
    search: '<circle cx="10.5" cy="10.5" r="6"/><path d="M15 15l5.5 5.5"/>',
    cc: '<rect x="3" y="4.5" width="18" height="6.5" rx="3.25"/><circle cx="8" cy="7.75" r="1.7" fill="currentColor"/><rect x="3" y="13" width="18" height="6.5" rx="3.25"/><circle cx="16" cy="16.25" r="1.7" fill="currentColor"/>',
    moon: '<path d="M20 14.5A8 8 0 0 1 9.5 4a8 8 0 1 0 10.5 10.5z"/>',
    airplane:
      '<path d="M21 12.5 14 9V4.5a2 2 0 0 0-4 0V9l-7 3.5v2l7-1.5v4l-2 1.5v1.5l4-1 4 1V19l-2-1.5v-4l7 1.5z"/>',
    sun: '<circle cx="12" cy="12" r="4"/><path d="M12 2.5v2.2M12 19.3v2.2M2.5 12h2.2M19.3 12h2.2M5.3 5.3l1.6 1.6M17.1 17.1l1.6 1.6M5.3 18.7l1.6-1.6M17.1 6.9l1.6-1.6"/>',
    theme: '<circle cx="12" cy="12" r="8"/><path d="M12 4a8 8 0 0 1 0 16z" fill="currentColor"/>',
    settings:
      '<path d="M4 7h9M17 7h3M4 17h3M11 17h9"/><circle cx="15" cy="7" r="2"/><circle cx="9" cy="17" r="2"/>',
    close: '<path d="M7 7l10 10M17 7L7 17"/>',
    chevron: '<path d="M9.5 6l6 6-6 6"/>',
    back: '<path d="M14.5 6l-6 6 6 6"/>',
    check: '<path d="M5 12.5l4.5 4.5L19 7.5"/>',
    lock: '<rect x="5" y="11" width="14" height="9" rx="2"/><path d="M8 11V8a4 4 0 0 1 8 0v3"/>',
    device: '<rect x="7" y="3.5" width="10" height="17" rx="2.5"/><path d="M10.5 17.5h3"/>',
    headset: '<path d="M4.5 14v-2a7.5 7.5 0 0 1 15 0v2"/><rect x="3.5" y="13.5" width="4" height="6" rx="1.5"/><rect x="16.5" y="13.5" width="4" height="6" rx="1.5"/>',
    bolt: '<path d="M13 3L6 13.5h5L10 21l8-11h-5z" fill="currentColor"/>',
    refresh: '<path d="M19.5 12a7.5 7.5 0 1 1-2.3-5.4"/><path d="M19.5 4.5v4h-4"/>',
  };

  function svg(name, size) {
    const style = size ? ' style="width:' + size + "px;height:" + size + 'px"' : "";
    return '<svg class="icon" viewBox="0 0 24 24" aria-hidden="true"' + style + ">" + (paths[name] || "") + "</svg>";
  }

  function battery(percent, charging) {
    const level = Math.max(0, Math.min(100, percent));
    const width = Math.round((level / 100) * 13.5);
    const low = level <= 20 && !charging;
    const fill = low ? "var(--warn)" : "currentColor";
    return (
      '<svg class="icon battery" viewBox="0 0 26 24" aria-hidden="true">' +
      '<rect x="2" y="6.5" width="19" height="11" rx="3"/>' +
      '<path d="M23 10.5v3" stroke-width="2"/>' +
      '<rect x="4.75" y="9.25" width="' + width + '" height="5.5" rx="1.4" fill="' + fill + '" stroke="none"/>' +
      (charging ? '<path d="M12.5 7.5l-3 5h3.4l-1 4 4-5.5h-3.4l1-3.5z" fill="var(--bolt, #fff)" stroke="none"/>' : "") +
      "</svg>"
    );
  }

  window.Icons = { svg, battery };
})();
