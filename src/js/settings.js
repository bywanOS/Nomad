/**
 * NOMAD - Settings page (gear only, never in nav).
 * 11 dark themes, pill style Notch/Capsule/Island, idle blocks, standby,
 * autostart via bridge, prayer city, Gemini key, version + updater check
 * (auto-check on start, honest fallback when plugin is absent).
 */

import { getAutostartStatus, setAutostart, getAppVersion, checkForUpdate, installUpdate } from "./tauri-bridge.js";

/* Nusa theme set (MIT, adapted). Themes tint cards/accents only —
   the Notch pill itself always stays solid black. */
export const THEMES = [
  { id: "classic", name: "Classic", surface: "#0f0f11", accent: "#93ff92" },
  { id: "midnight", name: "Midnight", surface: "#101527", accent: "#6ea8ff" },
  { id: "tokyo-night", name: "Tokyo Night", surface: "#16161e", accent: "#7aa2f7" },
  { id: "nord", name: "Nord", surface: "#2e3440", accent: "#88c0d0" },
  { id: "dracula", name: "Dracula", surface: "#282a36", accent: "#bd93f9" },
  { id: "gruvbox", name: "Gruvbox", surface: "#282828", accent: "#fabd2f" },
  { id: "rose-pine", name: "Rosé Pine", surface: "#191724", accent: "#ebbcba" },
  { id: "sunset", name: "Sunset", surface: "#1e120a", accent: "#ff9a3d" },
  { id: "forest", name: "Forest", surface: "#0c2015", accent: "#4ade80" },
  { id: "ocean", name: "Ocean", surface: "#081c2b", accent: "#38bdf8" },
  { id: "mono", name: "Mono", surface: "#141414", accent: "#f2f2f3" }
];

export const IDLE_BLOCK_OPTIONS = [
  { id: "none", name: "Kosong" },
  { id: "time", name: "Jam" },
  { id: "date", name: "Tanggal" },
  { id: "prayer", name: "Countdown shalat" },
  { id: "pomodoro", name: "Pomodoro" },
  { id: "music", name: "Musik (cover + wave)" },
  { id: "agent", name: "Status Wanna" },
  { id: "glyph", name: "Glyph baterai/Wi-Fi" }
];
export const IDLE_POSITIONS = ["left", "center", "right"];

/** Idle clock text per chosen format. Default: jam saja "19.59". */
export function formatIdleTime(now, format) {
  const pad = (n) => String(n).padStart(2, "0");
  const days = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
  const date = `${days[now.getDay()]} ${now.getDate()}`;
  const h24 = `${pad(now.getHours())}.${pad(now.getMinutes())}`;
  switch (format) {
    case "colon24": return `${pad(now.getHours())}:${pad(now.getMinutes())}`;
    case "ampm": {
      const h = now.getHours() % 12 || 12;
      return `${h}:${pad(now.getMinutes())} ${now.getHours() < 12 ? "AM" : "PM"}`;
    }
    case "seconds": return `${h24}.${pad(now.getSeconds())}`;
    case "time-date": return `${h24} \u00b7 ${date}`;
    case "date-time": return `${date} \u00b7 ${h24}`;
    default: return h24;
  }
}

export class SettingsManager {
  constructor(options = {}) {
    this.showToast = options.showToast || console.log;
    this.onSettingsChange = options.onSettingsChange || (() => {});
    this.storageKey = "nomad_user_settings";
    this.defaultSettings = {
      theme: "classic",
      style: "notch", // notch | capsule | island
      city: localStorage.getItem("nomad_prayer_city") || "Depok",
      prayerSound: true,
      standby: false,
      timeFormat: "dot24",
      idleLayout: { left: "none", center: "time", right: "glyph" },
      idleBlocks: { time: true, music: true, prayer: true, pomodoro: true, agent: true }
    };
    this.settings = this.loadSettings();
    this.dom = {
      themeGrid: document.getElementById("setting-theme-grid"),
      styleSeg: document.getElementById("setting-style-seg"),
      selectCity: document.getElementById("setting-prayer-city"),
      togglePrayerSound: document.getElementById("setting-prayer-sound"),
      toggleAutostart: document.getElementById("setting-autostart"),
      toggleStandby: document.getElementById("setting-standby"),
      idleBlocks: document.querySelectorAll(".idle-block-toggle"),
      timeFormat: document.getElementById("setting-time-format"),
      timePreview: document.getElementById("setting-time-preview"),
      idlePos: document.querySelectorAll(".idle-pos-select"),
      geminiKey: document.getElementById("setting-gemini-key"),
      version: document.getElementById("setting-app-version"),
      btnUpdate: document.getElementById("btn-check-update"),
      updateStatus: document.getElementById("setting-update-status")
    };
    this.init();
  }

  loadSettings() {
    try {
      const raw = localStorage.getItem(this.storageKey);
      if (raw) {
        const parsed = JSON.parse(raw);
        const { greeting: _legacyGreeting, ...savedBlocks } = parsed.idleBlocks || {};
        const valid = new Set(IDLE_BLOCK_OPTIONS.map((o) => o.id));
        const layout = { ...this.defaultSettings.idleLayout };
        IDLE_POSITIONS.forEach((pos) => {
          const v = parsed.idleLayout && parsed.idleLayout[pos];
          if (valid.has(v)) layout[pos] = v;
        });
        return { ...this.defaultSettings, ...parsed, idleLayout: layout, idleBlocks: { ...this.defaultSettings.idleBlocks, ...savedBlocks } };
      }
    } catch (e) {}
    return { ...this.defaultSettings, idleLayout: { ...this.defaultSettings.idleLayout }, idleBlocks: { ...this.defaultSettings.idleBlocks } };
  }

  saveSettings() {
    try { localStorage.setItem(this.storageKey, JSON.stringify(this.settings)); } catch (e) {}
    this.onSettingsChange(this.settings);
  }

  applyTheme() {
    const theme = THEMES.find((t) => t.id === this.settings.theme) || THEMES[0];
    this.settings.theme = theme.id;
    const root = document.documentElement;
    root.style.setProperty("--card", theme.surface);
    root.style.setProperty("--surface", theme.surface);
    root.style.setProperty("--accent", theme.accent);
    if (this.dom.themeGrid) {
      this.dom.themeGrid.querySelectorAll(".theme-swatch").forEach((el) => {
        el.classList.toggle("active", el.dataset.theme === theme.id);
      });
    }
  }

  init() {
    this.buildIdlePosSelects();
    this.buildThemeGrid();
    this.applyTheme();
    this.applyToDOM();
    this.setupEventListeners();
    getAutostartStatus().then((active) => {
      if (this.dom.toggleAutostart) this.dom.toggleAutostart.checked = Boolean(active);
    });
    getAppVersion().then((v) => {
      if (this.dom.version) this.dom.version.textContent = `Nomad v${v}`;
    });
    // Auto-check update on start (silent unless an update exists).
    checkForUpdate().then((r) => {
      if (r.status === "available") {
        this.pendingUpdate = r.update;
        this.setUpdateStatus(`Update v${r.version} tersedia, Mr Wan.`);
        if (this.dom.btnUpdate) this.dom.btnUpdate.textContent = `Pasang v${r.version}`;
        this.showToast(`Update Nomad v${r.version} tersedia, Mr Wan.`);
      }
    });
  }

  buildThemeGrid() {
    if (!this.dom.themeGrid) return;
    this.dom.themeGrid.innerHTML = "";
    THEMES.forEach((t) => {
      const btn = document.createElement("button");
      btn.className = "theme-swatch";
      btn.dataset.theme = t.id;
      btn.title = t.name;
      btn.innerHTML = `<span class="swatch-dot" style="background:${t.accent}"></span><span>${t.name}</span>`;
      btn.addEventListener("click", () => {
        this.settings.theme = t.id;
        this.applyTheme();
        this.saveSettings();
      });
      this.dom.themeGrid.appendChild(btn);
    });
  }

  buildIdlePosSelects() {
    this.dom.idlePos.forEach((sel) => {
      sel.innerHTML = IDLE_BLOCK_OPTIONS.map((o) => `<option value="${o.id}">${o.name}</option>`).join("");
    });
  }

  applyToDOM() {
    if (this.dom.selectCity) this.dom.selectCity.value = this.settings.city;
    if (this.dom.togglePrayerSound) this.dom.togglePrayerSound.checked = this.settings.prayerSound;
    if (this.dom.toggleStandby) this.dom.toggleStandby.checked = this.settings.standby;
    this.dom.idleBlocks.forEach((cb) => {
      cb.checked = this.settings.idleBlocks[cb.dataset.block] !== false;
    });
    if (this.dom.timeFormat) this.dom.timeFormat.value = this.settings.timeFormat || "dot24";
    if (this.dom.timePreview) this.dom.timePreview.textContent = formatIdleTime(new Date(), this.settings.timeFormat);
    this.dom.idlePos.forEach((sel) => {
      sel.value = this.settings.idleLayout[sel.dataset.pos] || "none";
    });
    const previewLabel = { none: "", time: formatIdleTime(new Date(), this.settings.timeFormat), date: "Mon 7", prayer: "Maghrib 42m", pomodoro: "25:00", music: "♪ ▂▅▃", agent: "Wanna", glyph: "◉" };
    IDLE_POSITIONS.forEach((pos) => {
      const el = document.getElementById(`idle-preview-${pos}`);
      if (el) el.textContent = previewLabel[this.settings.idleLayout[pos]] || "";
    });
    if (this.dom.styleSeg) {
      this.dom.styleSeg.querySelectorAll("button").forEach((b) => {
        b.classList.toggle("active", b.dataset.style === this.settings.style);
      });
    }
    if (this.dom.geminiKey) this.dom.geminiKey.value = localStorage.getItem("nomad_gemini_api_key") || "";
  }

  setUpdateStatus(text) {
    if (this.dom.updateStatus) this.dom.updateStatus.textContent = text;
  }

  setupEventListeners() {
    document.querySelectorAll(".set-tab").forEach((tab) => {
      tab.addEventListener("click", () => {
        document.querySelectorAll(".set-tab").forEach((t) => t.classList.toggle("active", t === tab));
        document.querySelectorAll(".set-pane").forEach((pane) => {
          pane.classList.toggle("active", pane.id === `setpane-${tab.dataset.setpane}`);
        });
        if (window.nomadApp) window.nomadApp.refit();
      });
    });
    if (this.dom.styleSeg) {
      this.dom.styleSeg.querySelectorAll("button").forEach((b) => {
        b.addEventListener("click", () => {
          this.settings.style = b.dataset.style;
          this.applyToDOM();
          this.saveSettings();
        });
      });
    }
    if (this.dom.selectCity) {
      this.dom.selectCity.addEventListener("change", (e) => {
        this.settings.city = e.target.value;
        localStorage.setItem("nomad_prayer_city", e.target.value);
        this.saveSettings();
        this.showToast(`Kota shalat: ${e.target.value}, Mr Wan.`);
      });
    }
    if (this.dom.togglePrayerSound) {
      this.dom.togglePrayerSound.addEventListener("change", (e) => {
        this.settings.prayerSound = e.target.checked;
        this.saveSettings();
      });
    }
    if (this.dom.toggleStandby) {
      this.dom.toggleStandby.addEventListener("change", (e) => {
        this.settings.standby = e.target.checked;
        this.saveSettings();
        this.showToast(this.settings.standby ? "Standby aktif: pill cuma jam + glyph." : "Standby mati, Mr Wan.");
      });
    }
    if (this.dom.toggleAutostart) {
      this.dom.toggleAutostart.addEventListener("change", async (e) => {
        await setAutostart(e.target.checked);
      });
    }
    this.dom.idleBlocks.forEach((cb) => {
      cb.addEventListener("change", () => {
        this.settings.idleBlocks[cb.dataset.block] = cb.checked;
        this.saveSettings();
      });
    });
    if (this.dom.timeFormat) {
      this.dom.timeFormat.addEventListener("change", (e) => {
        this.settings.timeFormat = e.target.value;
        this.applyToDOM();
        this.saveSettings();
      });
    }
    this.dom.idlePos.forEach((sel) => {
      sel.addEventListener("change", () => {
        // One block, one place: picking a block here clears it elsewhere.
        const picked = sel.value;
        if (picked !== "none") {
          IDLE_POSITIONS.forEach((pos) => {
            if (pos !== sel.dataset.pos && this.settings.idleLayout[pos] === picked) {
              this.settings.idleLayout[pos] = "none";
            }
          });
        }
        this.settings.idleLayout[sel.dataset.pos] = picked;
        this.applyToDOM();
        this.saveSettings();
      });
    });
    if (this.dom.geminiKey) {
      this.dom.geminiKey.addEventListener("change", (e) => {
        localStorage.setItem("nomad_gemini_api_key", e.target.value.trim());
        this.showToast("Gemini key tersimpan, Mr Wan.");
      });
    }
    if (this.dom.btnUpdate) {
      this.dom.btnUpdate.addEventListener("click", async () => {
        if (this.pendingUpdate) {
          this.setUpdateStatus("Mengunduh update...");
          try {
            await installUpdate(this.pendingUpdate, (event) => {
              if (event.event === "Started") this.setUpdateStatus("Mengunduh update...");
              else if (event.event === "Finished") this.setUpdateStatus("Update terpasang, Nomad restart...");
            });
          } catch (e) {
            this.setUpdateStatus(`Gagal pasang update: ${e && e.message ? e.message : e}`);
          }
          return;
        }
        this.setUpdateStatus("Mengecek update...");
        const r = await checkForUpdate();
        if (r.status === "available") {
          this.pendingUpdate = r.update;
          this.setUpdateStatus(`Update v${r.version} tersedia, Mr Wan.`);
          this.dom.btnUpdate.textContent = `Pasang v${r.version}`;
        } else if (r.status === "none") this.setUpdateStatus("Sudah versi terbaru, Mr Wan.");
        else if (r.status === "unavailable") this.setUpdateStatus(r.message || "Updater belum terpasang di build ini.");
        else this.setUpdateStatus(`Gagal cek update: ${r.message}`);
      });
    }
  }
}
