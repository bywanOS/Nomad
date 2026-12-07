/**
 * NOMAD Status Glyph Component - Complete Multi-State Vector System
 * Design Specs: NOMAD-scenes.svg (lines 6040-6410)
 * States handled:
 * - Battery power ring: 0..100% stroke, warning (<20%), critical (<10%), charging bolt
 * - Wi-Fi signal arcs: 3 bars, 2 bars, 1 bar, 0
 * - Wi-Fi disconnected: status-wifi-slash
 * - Offline / No Internet: status-wifi-badge (amber exclamation circle)
 * - Airplane mode: status-airplane path
 */

export function updateStatusGlyph(prefix = "status", state = {}) {
  const {
    battery = 100,
    charging = true,
    hasBattery = true,
    wifiLevel = 3,
    isOffline = false,
    isDisconnected = false,
    isAirplane = false,
    batteryAvailable = true,
    wifiAvailable = true
  } = state;

  const ringTrack = document.getElementById(`${prefix}-ring-track`);
  const ringFill = document.getElementById(`${prefix}-ring-fill`);
  const bolt = document.getElementById(`${prefix}-bolt`);
  const check = document.getElementById(`${prefix}-check`);
  const wifiGroup = document.getElementById(`${prefix}-wifi-group`);
  const wifiDot = document.getElementById(`${prefix}-wifi-dot`);
  const wifi1 = document.getElementById(`${prefix}-wifi-1`);
  const wifi2 = document.getElementById(`${prefix}-wifi-2`);
  const wifi3 = document.getElementById(`${prefix}-wifi-3`);
  const wifiSlash = document.getElementById(`${prefix}-wifi-slash`);
  const wifiBadge = document.getElementById(`${prefix}-wifi-badge`);
  const airplane = document.getElementById(`${prefix}-airplane`);

  // 1. Battery Power Ring (Dasharray 100). Unknown (IPC failed / no
  // reading) renders an empty grey ring — never a fake full one.
  const pct = !batteryAvailable || battery == null
    ? 0
    : hasBattery ? Math.max(0, Math.min(100, battery)) : 100;

  if (ringFill) {
    // Arc spans at most 88% of the ring (gap at bottom for the bolt),
    // scaled by the real percentage - never a full circle, even at 100%.
    ringFill.setAttribute("stroke-dasharray", `${(pct * 0.88).toFixed(1)} 100`);

    if (!batteryAvailable || battery == null) {
      ringFill.setAttribute("stroke", "#3a3a40");
    } else if (hasBattery && pct <= 10) {
      ringFill.setAttribute("stroke", "#ff3b30"); // Critical red
    } else if (hasBattery && pct <= 20) {
      ringFill.setAttribute("stroke", "#ff9500"); // Warning orange
    } else {
      ringFill.setAttribute("stroke", "#93ff92"); // Nomad signature green
    }
  }

  // Charging vs full must read differently at 18px: a clear bolt while
  // charging below 100%, a check once full, nothing on plain battery.
  const full = batteryAvailable && hasBattery && pct >= 100;
  if (bolt) {
    const boltColor = pct <= 10 ? "#ff3b30" : (pct <= 20 ? "#ff9500" : "#93ff92");
    bolt.setAttribute("fill", boltColor);
    bolt.style.fill = boltColor;
    bolt.style.display = batteryAvailable && charging && !full ? "inline" : "none";
  }
  if (check) {
    check.style.display = full ? "inline" : "none";
  }

  // 2. Airplane Mode
  if (airplane) {
    airplane.style.display = isAirplane ? "inline" : "none";
  }

  if (wifiGroup) {
    if (isAirplane) {
      wifiGroup.style.display = "none";
      return;
    } else {
      wifiGroup.style.display = "inline";
    }
  }

  // 3. Wi-Fi Radiating Arcs & Offline/Disconnected States
  const activeColor = "#ffffff";
  const inactiveColor = "#5a5a61";

  const wifiKnown = wifiAvailable !== false;
  if (wifiDot) {
    const col = wifiKnown && wifiLevel > 0 && !isDisconnected ? activeColor : inactiveColor;
    wifiDot.setAttribute("fill", col);
    wifiDot.style.fill = col;
  }
  if (wifi1) {
    const col = wifiKnown && wifiLevel >= 1 && !isDisconnected ? activeColor : inactiveColor;
    wifi1.setAttribute("fill", "none");
    wifi1.setAttribute("stroke", col);
  }
  if (wifi2) {
    const col = wifiKnown && wifiLevel >= 2 && !isDisconnected ? activeColor : inactiveColor;
    wifi2.setAttribute("fill", "none");
    wifi2.setAttribute("stroke", col);
  }
  if (wifi3) {
    const col = wifiKnown && wifiLevel >= 3 && !isDisconnected ? activeColor : inactiveColor;
    wifi3.setAttribute("fill", "none");
    wifi3.setAttribute("stroke", col);
  }

  // Wi-Fi Disconnected Slash
  if (wifiSlash) {
    wifiSlash.style.display = wifiKnown && isDisconnected ? "inline" : "none";
  }

  // Offline Exclamation Badge
  if (wifiBadge) {
    wifiBadge.style.display = (isOffline || (!navigator.onLine && !isAirplane)) ? "inline" : "none";
  }
}

export function updateAllStatusGlyphs(state = {}) {
  updateStatusGlyph("status", state);
  updateStatusGlyph("home-status", state);
}
