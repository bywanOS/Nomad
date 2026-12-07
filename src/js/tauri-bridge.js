/**
 * Safe bridge between frontend and Tauri v2 native API
 */

export const isTauri = () => {
  return typeof window !== "undefined" && Boolean(window.__TAURI_INTERNALS__);
};

export async function invokeCommand(command, args = {}) {
  if (isTauri()) {
    try {
      const { invoke } = await import("@tauri-apps/api/core");
      return await invoke(command, args);
    } catch (err) {
      console.warn(`[TauriBridge] Native invoke failed for ${command}:`, err);
      return null;
    }
  }
  return null;
}

/**
 * Resize/reposition the notch window.
 * Signature: setNotchExpanded(width, height, expanded, offsetX).
 * Backend command args: { width, height, expanded, offsetX }.
 * Browser fallback: no-op (CSS morph still runs).
 */
export async function setNotchExpanded(width, height, expanded = true, offsetX = null) {
  if (isTauri()) {
    try {
      return await invokeCommand("set_notch_expanded", {
        width: width ? parseInt(width, 10) : null,
        height: height ? parseInt(height, 10) : null,
        expanded: Boolean(expanded),
        offsetX: offsetX !== undefined && offsetX !== null ? parseInt(offsetX, 10) : null
      });
    } catch (e) {
      console.warn("Failed to set notch window state:", e);
    }
  }
  return null;
}

/** Listen to a Tauri event (e.g. drag-drop). Returns unlisten fn or null in browser. */
export async function listenTauriEvent(eventName, handler) {
  if (!isTauri()) return null;
  try {
    const { listen } = await import("@tauri-apps/api/event");
    return await listen(eventName, handler);
  } catch (e) {
    console.warn(`[TauriBridge] listen ${eventName} failed:`, e);
    return null;
  }
}

/** Open a file/folder with the OS default app, if the backend exposes it. */
export async function openPath(path) {
  if (isTauri() && path) {
    const r = await invokeCommand("open_path", { path });
    if (r !== null && r !== undefined) return true;
    const r2 = await invokeCommand("launch_app", { name: path });
    return r2 !== null && r2 !== undefined;
  }
  return false;
}

/** System volume 0..100 if backend exposes get_volume/set_volume, else null. */
export async function getSystemVolume() {
  if (!isTauri()) return null;
  const v = await invokeCommand("get_volume");
  return typeof v === "number" ? v : null;
}

export async function setSystemVolume(level) {
  if (!isTauri()) return null;
  const v = await invokeCommand("set_volume", { level: Math.round(level) });
  return typeof v === "number" ? v : null;
}

/** App version via Tauri API, fallback to the shipped version string. */
export async function getAppVersion() {
  if (isTauri()) {
    try {
      const { getVersion } = await import("@tauri-apps/api/app");
      return await getVersion();
    } catch (e) {}
  }
  return "0.4.2";
}

/**
 * Check for updates via tauri-plugin-updater (GitHub Releases latest.json).
 * Returns { status: "unavailable" | "none" | "available" | "error", version?, message? }
 */
export async function checkForUpdate() {
  if (!isTauri()) {
    return { status: "unavailable", message: "Updater hanya jalan di aplikasi Nomad." };
  }
  try {
    const { check } = await import("@tauri-apps/plugin-updater");
    const update = await check();
    if (update) {
      return { status: "available", version: update.version || "", update };
    }
    return { status: "none", message: "Sudah versi terbaru." };
  } catch (e) {
    // While a release is still building, latest.json is not published yet
    // and the plugin throws a raw "valid release JSON" error. That is a
    // normal not-ready state, not something to show Mr Wan verbatim.
    console.warn("[Updater] check failed:", e);
    return { status: "pending", message: "Update belum tersedia, coba lagi sebentar lagi, Mr Wan." };
  }
}

/** Download + install an update returned by checkForUpdate, then relaunch. */
export async function installUpdate(update, onProgress) {
  if (!update || typeof update.downloadAndInstall !== "function") {
    throw new Error("Update tidak valid.");
  }
  await update.downloadAndInstall((event) => {
    if (typeof onProgress === "function") onProgress(event);
  });
  const { relaunch } = await import("@tauri-apps/plugin-process");
  await relaunch();
}

export async function trimMemory() {
  if (isTauri()) {
    try {
      return await invokeCommand("trim_memory");
    } catch (e) {}
  }
}

export async function minimizeApp() {
  if (isTauri()) {
    try {
      return await invokeCommand("minimize_window");
    } catch (e) {
      console.warn("Failed to minimize window:", e);
    }
  }
  console.log("[TauriBridge] Simulate minimize window");
}

export async function closeApp() {
  if (isTauri()) {
    try {
      return await invokeCommand("close_window");
    } catch (e) {
      console.warn("Failed to close window:", e);
    }
  }
  console.log("[TauriBridge] Simulate close window");
}

export async function getAutostartStatus() {
  if (isTauri()) {
    try {
      return await invokeCommand("get_autostart_status");
    } catch (e) {
      return false;
    }
  }
  return localStorage.getItem("nomad_autostart") === "true";
}

export async function setAutostart(enable) {
  if (isTauri()) {
    try {
      return await invokeCommand("set_autostart", { enable: Boolean(enable) });
    } catch (e) {
      console.warn("Failed to set autostart:", e);
    }
  }
  localStorage.setItem("nomad_autostart", enable ? "true" : "false");
  return enable;
}

export async function lockWorkstation() {
  if (isTauri()) {
    try {
      return await invokeCommand("lock_workstation");
    } catch (e) {}
  }
  console.log("[TauriBridge] Simulate lock workstation");
}

export async function openScreenClip() {
  if (isTauri()) {
    try {
      return await invokeCommand("open_screen_clip");
    } catch (e) {}
  }
  console.log("[TauriBridge] Simulate screenshot");
}

export async function openWindowsSettings() {
  if (isTauri()) {
    try {
      return await invokeCommand("open_windows_settings");
    } catch (e) {}
  }
  console.log("[TauriBridge] Simulate open windows settings");
}

export async function toggleKeepAwake(enable) {
  if (isTauri()) {
    try {
      return await invokeCommand("toggle_keep_awake", { enable: Boolean(enable) });
    } catch (e) {}
  }
  return enable;
}

export async function getBatteryStatus() {
  if (isTauri()) {
    try {
      return await invokeCommand("get_battery_status");
    } catch (e) {}
  }
  return { percentage: 100, is_charging: true, has_battery: false, ac_line: true };
}

export async function getWifiStatus() {
  if (isTauri()) {
    try {
      return await invokeCommand("get_wifi_status");
    } catch (e) {}
  }
  return { connected: true, signal: 75, level: 3 };
}

export async function getMediaSession() {
  if (isTauri()) {
    try {
      return await invokeCommand("get_media_session");
    } catch (e) {}
  }
  return { is_active: false, title: "", artist: "", album: "", source_app: "", is_playing: false };
}

export async function mediaPlayPause() {
  if (isTauri()) {
    try {
      return await invokeCommand("media_play_pause");
    } catch (e) {}
  }
  return false;
}

export async function mediaNext() {
  if (isTauri()) {
    try {
      return await invokeCommand("media_next");
    } catch (e) {}
  }
  return false;
}

export async function mediaPrev() {
  if (isTauri()) {
    try {
      return await invokeCommand("media_prev");
    } catch (e) {}
  }
  return false;
}

export async function launchApp(name) {
  if (isTauri()) {
    try {
      return await invokeCommand("launch_app", { name });
    } catch (e) {}
  }
  console.log("[TauriBridge] Simulate launch app:", name);
  return false;
}


export async function openWorkspaceWindow() {
  if (isTauri()) {
    try {
      const { invoke } = await import("@tauri-apps/api/core");
      return await invoke("open_workspace_window");
    } catch (err) {
      console.warn("[TauriBridge] Native invoke open_workspace_window failed:", err);
    }
  }
  window.open("workspace.html", "_blank", "width=960,height=620");
}

export async function setAlwaysOnTop(enable) {
  if (!isTauri()) return null;
  return invokeCommand("set_always_on_top", { enable: Boolean(enable) });
}
export async function setClickThrough(enable) {
  if (!isTauri()) return null;
  return invokeCommand("set_click_through", { enable: Boolean(enable) });
}
