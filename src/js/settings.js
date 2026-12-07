/**
 * NOMAD - Settings page (gear only, never in nav).
 * 11 dark themes, pill style Notch/Capsule/Island, idle blocks, standby,
 * autostart via bridge, prayer city, Gemini key, version + updater check
 * (auto-check on start, honest fallback when plugin is absent).
 */

import { getAutostartStatus, setAutostart, getAppVersion, checkForUpdate, installUpdate } from "./tauri-bridge.js";
import { iconSvg } from "./icons.js";

/* Mini status glyph for the idle preview: same ring + Wi-Fi arcs as the
   real pill glyph, not a white dot. */
const GLYPH_PREVIEW_SVG = `<svg width="16" height="16" viewBox="0 0 24 24" aria-hidden="true"><circle cx="12" cy="12" r="10" fill="none" stroke="#26272c" stroke-width="1.6" stroke-linecap="round" pathLength="100" stroke-dasharray="88 12" transform="rotate(111.6 12 12)"/><circle cx="12" cy="12" r="10" fill="none" stroke="#93ff92" stroke-width="1.6" stroke-linecap="round" pathLength="100" stroke-dasharray="72 100" transform="rotate(111.6 12 12)"/><g fill="none" stroke="#fff" stroke-width="1.3" stroke-linecap="round"><path d="M6.2 9.6a8.2 8.2 0 0 1 11.6 0"/><path d="M8.1 12a5.5 5.5 0 0 1 7.8 0"/><path d="M10 14.4a2.9 2.9 0 0 1 4 0"/></g><circle cx="12" cy="16.6" r="1.15" fill="#fff"/></svg>`;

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

/** Paint a range slider's filled portion (--fill) for the slim track. */
export function paintRange(el) {
  if (!el || el.type !== "range") return;
  const min = Number(el.min || 0), max = Number(el.max || 100), v = Number(el.value || 0);
  const pct = max > min ? ((v - min) / (max - min)) * 100 : 0;
  el.style.setProperty("--fill", `${Math.max(0, Math.min(100, pct))}%`);
}
function setUpdateLabel(text) {
  const el = document.getElementById("btn-update-label");
  if (el) el.textContent = text;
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
      idleBlocks: { time: true, music: true, prayer: true, pomodoro: true, agent: true },
      position: "center", accent: "#93ff92", radius: 15, idleSize: 26, glassTransparency: 6,
      hoverDelay: 110, awaySec: 0,
      modules: { home: true, dashboard: true, tasks: true, notes: true, shelf: true, islamic: true, health: true, system: true, agent: true },
      musicWave: true, musicLyrics: true, musicHud: true,
      prayerMethod: "kemenag", prayerCountdown: true, prayerRemindMin: 0,
      waterGoal: 2000, waterInterval: 45, pomoFocus: 25, pomoBreak: 5,
      agentPersona: "wanna", agentStatus: true,
      alwaysTop: true, clickThrough: false, trimOnCollapse: true, swipePages: true,
      greetingLang: "id", callName: "Mr Wan",
      showVerse: true, showQibla: true, showHijri: true,
      bottleSize: 500, pomoSound: true, agentChips: true,
      dayProgress: true, clipboardStrip: true, quotaRings: true
    };
    this.settings = this.loadSettings();
    this.dom = {
      themeGrid: document.getElementById("setting-theme-grid"),
      styleSeg: document.getElementById("setting-style-seg"),
      positionSeg: document.getElementById("setting-position-seg"),
      selectCity: document.getElementById("setting-prayer-city"),
      togglePrayerSound: document.getElementById("setting-prayer-sound"),
      toggleAutostart: document.getElementById("setting-autostart"),
      toggleStandby: document.getElementById("setting-standby"),
      idleBlocks: document.querySelectorAll(".idle-block-toggle"),
      timeFormat: document.getElementById("setting-time-format"),
      timePreview: document.getElementById("setting-time-preview"),
      idlePos: document.querySelectorAll(".idle-pos-select"),
      geminiStatus: document.getElementById("setting-gemini-status"),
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
        return { ...this.defaultSettings, ...parsed, idleLayout: layout, idleBlocks: { ...this.defaultSettings.idleBlocks, ...savedBlocks }, modules: { ...this.defaultSettings.modules, ...(parsed.modules || {}) } };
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
    // Accent is a single value: picking a theme sets it (see
    // buildThemeGrid), the color picker overrides it afterwards.
    // applyTheme must not stomp a custom accent back to the theme's.
    root.style.setProperty("--accent", this.settings.accent || theme.accent);
    if (this.dom.themeGrid) {
      this.dom.themeGrid.querySelectorAll(".theme-swatch").forEach((el) => {
        el.classList.toggle("active", el.dataset.theme === theme.id);
      });
    }
  }

  init() {
    this.buildIdlePosSelects();
    this.buildModuleGrid();
    this.bindGenericControls();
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
        if (this.dom.btnUpdate) setUpdateLabel(`Pasang v${r.version}`);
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
        this.settings.accent = t.accent;
        this.applyTheme();
        this.applyToDOM();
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

  buildModuleGrid() {
    const grid = document.getElementById("setting-module-grid");
    if (!grid) return;
    const names = { home: "Home", dashboard: "Dashboard", tasks: "ToDo", notes: "Note", shelf: "Shelf", islamic: "Islamic", health: "Health", system: "System", agent: "Agent" };
    grid.innerHTML = Object.entries(names).map(([id, name]) =>
      `<label class="module-row"><span>${name}</span><input type="checkbox" class="switch module-toggle" data-module="${id}" /></label>`).join("");
    grid.querySelectorAll(".module-toggle").forEach((cb) => {
      cb.checked = this.settings.modules[cb.dataset.module] !== false;
      cb.addEventListener("change", () => {
        const enabled = Object.values(this.settings.modules).filter(Boolean).length;
        if (!cb.checked && enabled <= 1) {
          cb.checked = true;
          this.showToast("Minimal satu halaman tetap nyala, Mr Wan.");
          return;
        }
        this.settings.modules[cb.dataset.module] = cb.checked;
        this.saveSettings();
      });
    });
  }

  /* Generic controls: id -> settings key + type. Every control writes
     through saveSettings -> app.applySettings, so nothing is decorative. */
  bindGenericControls() {
    const map = {
      "setting-accent": ["accent", "value"],
      "setting-radius": ["radius", "number"],
      "setting-idle-size": ["idleSize", "number"],
      "setting-glass": ["glassTransparency", "number"],
      "setting-hover-delay": ["hoverDelay", "number"],
      "setting-away": ["awaySec", "number"],
      "setting-music-wave": ["musicWave", "checked"],
      "setting-music-lyrics": ["musicLyrics", "checked"],
      "setting-music-hud": ["musicHud", "checked"],
      "setting-prayer-method": ["prayerMethod", "value"],
      "setting-prayer-countdown": ["prayerCountdown", "checked"],
      "setting-prayer-remind": ["prayerRemindMin", "number"],
      "setting-water-goal": ["waterGoal", "number"],
      "setting-water-interval": ["waterInterval", "number"],
      "setting-pomo-focus": ["pomoFocus", "number"],
      "setting-pomo-break": ["pomoBreak", "number"],
      "setting-agent-persona": ["agentPersona", "value"],
      "setting-agent-status": ["agentStatus", "checked"],
      "setting-always-top": ["alwaysTop", "checked"],
      "setting-click-through": ["clickThrough", "checked"],
      "setting-trim": ["trimOnCollapse", "checked"],
      "setting-swipe": ["swipePages", "checked"],
      "setting-greeting-lang": ["greetingLang", "value"],
      "setting-call-name": ["callName", "value"],
      "setting-show-verse": ["showVerse", "checked"],
      "setting-show-qibla": ["showQibla", "checked"],
      "setting-show-hijri": ["showHijri", "checked"],
      "setting-bottle-size": ["bottleSize", "number"],
      "setting-pomo-sound": ["pomoSound", "checked"],
      "setting-agent-chips": ["agentChips", "checked"],
      "setting-day-progress": ["dayProgress", "checked"],
      "setting-clipboard": ["clipboardStrip", "checked"],
      "setting-quota-rings": ["quotaRings", "checked"]
    };
    this._genericMap = map;
    Object.entries(map).forEach(([id, [key, type]]) => {
      const el = document.getElementById(id);
      if (!el) return;
      el.addEventListener("change", () => {
        this.settings[key] = type === "checked" ? el.checked : type === "number" ? Number(el.value) : el.value;
        if (key === "accent") document.documentElement.style.setProperty("--accent", el.value);
        if (key === "waterInterval" && window.nomadApp && window.nomadApp.water) {
          window.nomadApp.water.requestNotificationPermission();
        }
        this.applyToDOM();
        this.saveSettings();
      });
      if (el.type === "range" || el.type === "color") {
        el.addEventListener("input", () => {
          this.settings[key] = type === "number" ? Number(el.value) : el.value;
          if (key === "accent") document.documentElement.style.setProperty("--accent", el.value);
          this.applyToDOM();
          this.saveSettings();
        });
      }
    });
    const click = (id, fn) => { const el = document.getElementById(id); if (el) el.addEventListener("click", fn); };
    click("btn-modules-all", () => { Object.keys(this.settings.modules).forEach((k) => this.settings.modules[k] = true); this.applyToDOM(); this.saveSettings(); });
    click("btn-modules-min", () => { Object.keys(this.settings.modules).forEach((k) => this.settings.modules[k] = ["home","tasks","islamic","agent"].includes(k)); this.applyToDOM(); this.saveSettings(); });
    click("btn-clear-memory", () => {
      if (window.nomadApp && window.nomadApp.wanna) window.nomadApp.wanna.clearMemory();
      else localStorage.removeItem("nomad_wanna_memory");
      this.showToast("Ingatan chat dihapus bersih, " + (this.settings.callName || "Mr Wan") + ".");
    });
    const bright = document.getElementById("setting-brightness");
    if (bright) {
      import("./tauri-bridge.js").then(async ({ invokeCommand, isTauri }) => {
        const label = document.getElementById("setting-brightness-val");
        if (!isTauri()) { if (label) label.textContent = "n/a"; bright.disabled = true; bright.value = bright.min; paintRange(bright); return; }
        const cur = await invokeCommand("get_brightness");
        const val = typeof cur === "number" ? cur : cur && cur.percent;
        if (val == null) { if (label) label.textContent = "n/a"; bright.disabled = true; bright.value = bright.min; paintRange(bright); return; }
        bright.disabled = false;
        bright.value = val; paintRange(bright); if (label) label.textContent = val + "%";
        bright.addEventListener("input", async () => {
          paintRange(bright);
          await invokeCommand("set_brightness", { percent: Number(bright.value) });
          if (label) label.textContent = bright.value + "%";
        });
      });
    }
    const trimBtn = document.getElementById("btn-trim-now");
    if (trimBtn) trimBtn.addEventListener("click", async () => {
      const { trimMemory } = await import("./tauri-bridge.js");
      await trimMemory();
      this.showToast("Memory di-trim, " + (this.settings.callName || "Mr Wan") + ".");
    });
    const vol = document.getElementById("setting-volume");
    if (vol) {
      import("./tauri-bridge.js").then(async ({ getSystemVolume, setSystemVolume }) => {
        const v = await getSystemVolume();
        const label = document.getElementById("setting-volume-val");
        if (v === null) { if (label) label.textContent = "n/a"; vol.disabled = true; vol.value = 0; paintRange(vol); return; }
        vol.disabled = false;
        vol.value = v; paintRange(vol); if (label) label.textContent = v + "%";
        vol.addEventListener("input", async () => {
          paintRange(vol);
          const applied = await setSystemVolume(Number(vol.value));
          if (label) label.textContent = (applied === null ? vol.value : applied) + "%";
        });
      });
    }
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
    const now = new Date();
    const previewLabel = {
      none: "",
      time: formatIdleTime(now, this.settings.timeFormat),
      date: `${iconSvg("calendar", 11)}<span>${["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"][now.getDay()]} ${now.getDate()}</span>`,
      prayer: `${iconSvg("moon", 11)}<span>Maghrib 42m</span>`,
      pomodoro: `${iconSvg("focus", 11)}<span>25:00</span>`,
      music: `${iconSvg("music-notes", 11)}<span>▂▅▃</span>`,
      agent: `<span class="agent-dot"></span><span>Wanna</span>`,
      glyph: GLYPH_PREVIEW_SVG
    };
    IDLE_POSITIONS.forEach((pos) => {
      const el = document.getElementById(`idle-preview-${pos}`);
      if (el) { el.innerHTML = previewLabel[this.settings.idleLayout[pos]] || ""; el.hidden = !el.innerHTML; }
    });
    if (this.dom.styleSeg) {
      this.dom.styleSeg.querySelectorAll("button").forEach((b) => {
        b.classList.toggle("active", b.dataset.style === this.settings.style);
      });
    }
    if (this.dom.positionSeg) {
      this.dom.positionSeg.querySelectorAll("button").forEach((b) => {
        const on = b.dataset.position === (this.settings.position || "center");
        b.classList.toggle("active", on);
        b.setAttribute("aria-pressed", on ? "true" : "false");
      });
    }
    if (this.dom.geminiStatus) {
      this.dom.geminiStatus.textContent = localStorage.getItem("nomad_gemini_api_key") ? "· key tersimpan" : "· belum ada key";
    }
    if (this._genericMap) {
      Object.entries(this._genericMap).forEach(([id, [key, type]]) => {
        const el = document.getElementById(id);
        if (!el || document.activeElement === el) return;
        if (type === "checked") el.checked = Boolean(this.settings[key]);
        else el.value = this.settings[key];
      });
    }
    const setText = (id, v) => { const el = document.getElementById(id); if (el) el.textContent = v; };
    setText("setting-radius-val", `${this.settings.radius}px`);
    setText("setting-idle-size-val", `${this.settings.idleSize}px`);
    setText("setting-hover-val", `${this.settings.hoverDelay}ms`);
    setText("setting-glass-val", `${this.settings.glassTransparency ?? 6}%`);
    setText("setting-accent-val", this.settings.accent || "#93ff92");
    document.querySelectorAll(".range").forEach(paintRange);
    document.querySelectorAll(".module-toggle").forEach((cb) => {
      cb.checked = this.settings.modules[cb.dataset.module] !== false;
    });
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
    if (this.dom.positionSeg) {
      this.dom.positionSeg.querySelectorAll("button").forEach((b) => {
        b.addEventListener("click", () => {
          this.settings.position = b.dataset.position;
          this.applyToDOM();
          this.saveSettings();
          if (window.nomadApp) window.nomadApp.applyPositionPreset(b.dataset.position);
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
    const btnApiKey = document.getElementById("btn-setting-apikey");
    if (btnApiKey) {
      btnApiKey.addEventListener("click", () => {
        const open = document.getElementById("btn-agent-settings");
        if (open) open.click();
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
            console.warn("[Updater] install failed:", e);
            this.setUpdateStatus("Belum bisa pasang update, coba lagi sebentar lagi, Mr Wan.");
          }
          return;
        }
        this.setUpdateStatus("Mengecek update...");
        const r = await checkForUpdate();
        if (r.status === "available") {
          this.pendingUpdate = r.update;
          this.setUpdateStatus(`Update v${r.version} tersedia, Mr Wan.`);
          setUpdateLabel(`Pasang v${r.version}`);
        } else if (r.status === "none") this.setUpdateStatus("Sudah versi terbaru, Mr Wan.");
        else if (r.status === "unavailable") this.setUpdateStatus(r.message || "Updater belum terpasang di build ini.");
        else this.setUpdateStatus(r.message || "Update belum tersedia, coba lagi sebentar lagi, Mr Wan.");
      });
    }
  }
}
