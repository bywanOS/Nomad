/**
 * NOMAD - Settings page (gear only, never in nav).
 * 11 dark themes, pill style Notch/Capsule/Island, idle blocks, standby,
 * autostart via bridge, prayer city, Gemini key, version + updater check
 * (auto-check on start, honest fallback when plugin is absent).
 */

import { getAutostartStatus, setAutostart, getAppVersion, checkForUpdate, installUpdate } from "./tauri-bridge.js";

export const THEMES = [
  { id: "nomad", name: "Nomad", bg: "#000000", surface: "#141519", accent: "#93ff92" },
  { id: "midnight", name: "Midnight", bg: "#05070f", surface: "#101527", accent: "#6ea8ff" },
  { id: "ember", name: "Ember", bg: "#0d0603", surface: "#1e120a", accent: "#ff9a3d" },
  { id: "rose", name: "Rose", bg: "#0f0509", surface: "#20101a", accent: "#ff6b9d" },
  { id: "violet", name: "Violet", bg: "#090512", surface: "#17102b", accent: "#a78bfa" },
  { id: "teal", name: "Teal", bg: "#03100f", surface: "#0a201e", accent: "#2dd4bf" },
  { id: "forest", name: "Forest", bg: "#04100a", surface: "#0c2015", accent: "#4ade80" },
  { id: "amber", name: "Amber", bg: "#100b02", surface: "#211806", accent: "#fbbf24" },
  { id: "crimson", name: "Crimson", bg: "#100304", surface: "#22090c", accent: "#ff3b30" },
  { id: "slate", name: "Slate", bg: "#07090c", surface: "#141a21", accent: "#94a3b8" },
  { id: "ocean", name: "Ocean", bg: "#020b12", surface: "#081c2b", accent: "#38bdf8" }
];

export class SettingsManager {
  constructor(options = {}) {
    this.showToast = options.showToast || console.log;
    this.onSettingsChange = options.onSettingsChange || (() => {});
    this.storageKey = "nomad_user_settings";
    this.defaultSettings = {
      theme: "nomad",
      style: "notch", // notch | capsule | island
      city: localStorage.getItem("nomad_prayer_city") || "Depok",
      prayerSound: true,
      standby: false,
      idleBlocks: { greeting: true, music: true, prayer: true, pomodoro: true, agent: true }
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
        return { ...this.defaultSettings, ...parsed, idleBlocks: { ...this.defaultSettings.idleBlocks, ...(parsed.idleBlocks || {}) } };
      }
    } catch (e) {}
    return { ...this.defaultSettings, idleBlocks: { ...this.defaultSettings.idleBlocks } };
  }

  saveSettings() {
    try { localStorage.setItem(this.storageKey, JSON.stringify(this.settings)); } catch (e) {}
    this.onSettingsChange(this.settings);
  }

  applyTheme() {
    const theme = THEMES.find((t) => t.id === this.settings.theme) || THEMES[0];
    const root = document.documentElement;
    root.style.setProperty("--bg-notch", theme.bg);
    root.style.setProperty("--surface", theme.surface);
    root.style.setProperty("--accent", theme.accent);
    if (this.dom.themeGrid) {
      this.dom.themeGrid.querySelectorAll(".theme-swatch").forEach((el) => {
        el.classList.toggle("active", el.dataset.theme === theme.id);
      });
    }
  }

  init() {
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

  applyToDOM() {
    if (this.dom.selectCity) this.dom.selectCity.value = this.settings.city;
    if (this.dom.togglePrayerSound) this.dom.togglePrayerSound.checked = this.settings.prayerSound;
    if (this.dom.toggleStandby) this.dom.toggleStandby.checked = this.settings.standby;
    this.dom.idleBlocks.forEach((cb) => {
      cb.checked = this.settings.idleBlocks[cb.dataset.block] !== false;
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
