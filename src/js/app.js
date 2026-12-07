/**
 * NOMAD - Main controller.
 * Hover opens (AGENTS.md), fit-content size per page (460-540px wide),
 * idle 30px one-focus + Live Activities second slot, consistent top bar,
 * Settings only via gear. Window resize via setNotchExpanded(width, height,
 * expanded, offsetX) — backend adapts to { width, height, expanded }.
 */

import { setNotchExpanded, getBatteryStatus, getWifiStatus, closeApp, trimMemory } from "./tauri-bridge.js";
import { updateStatusGlyph } from "./status-glyph.js";
import { mountIcons } from "./icons.js";
import { TaskManager } from "./tasks.js";
import { PrayerTimes } from "./prayer.js";
import { QuickNotes } from "./notes.js";
import { WannaAgent } from "./agent.js";
import { MediaPlayer } from "./media.js";
import { DashboardWidget } from "./dashboard.js";
import { SystemTracker } from "./system.js";
import { Shelf } from "./shelf.js";
import { WaterTracker } from "./water.js";
import { PomodoroTimer } from "./pomodoro.js";
import { SettingsManager } from "./settings.js";

export const PAGE_SIZES = {
  home: { w: 520, h: 178 },
  dashboard: { w: 540, h: 192 },
  tasks: { w: 540, h: 238 },
  notes: { w: 540, h: 238 },
  shelf: { w: 520, h: 222 },
  islamic: { w: 520, h: 212 },
  health: { w: 520, h: 204 },
  system: { w: 540, h: 192 },
  agent: { w: 540, h: 248 },
  settings: { w: 540, h: 256 }
};
const IDLE_H = 30;

class NomadApp {
  constructor() {
    this.isExpanded = false;
    this.leaveTimeout = null;
    this.activeTab = "home";
    this.toastTimeout = null;
    this.xOffset = parseInt(localStorage.getItem("nomad_notch_x_offset") || "0", 10);
    this.mediaState = { playing: false, title: "" };
    this.prayerState = null;
    this.pomoRunning = false;
    this.agentProcessing = false;
    this.currentBattery = { percentage: 100, is_charging: true, has_battery: true };
    this.currentWifi = { connected: true, signal: 75, level: 3 };

    this.dom = {
      container: document.getElementById("notch-container"),
      clock: document.getElementById("notch-clock"),
      greeting: document.getElementById("idle-greeting"),
      idleDate: document.getElementById("idle-date"),
      idleCover: document.getElementById("idle-cover"),
      idleWave: document.getElementById("idle-wave"),
      idleSlot2: document.getElementById("idle-slot2"),
      pillPrayer: document.getElementById("pill-prayer-wrap"),
      pillPomo: document.getElementById("pill-pomo-wrap"),
      pillAgent: document.getElementById("pill-agent-wrap"),
      btnGear: document.getElementById("btn-gear"),
      btnClose: document.getElementById("btn-close-app"),
      glyph: document.getElementById("status-glyph")
    };

    this.init();
  }

  init() {
    mountIcons();
    this.moveGlyph(false);

    this.settings = new SettingsManager({
      showToast: (m) => this.showToast(m),
      onSettingsChange: (s) => this.applySettings(s)
    });
    this.taskManager = new TaskManager({ showToast: (m) => this.showToast(m) });
    this.prayerTimes = new PrayerTimes({
      showToast: (m) => this.showToast(m),
      onTick: (next) => { this.prayerState = next; this.renderIdle(); }
    });
    this.quickNotes = new QuickNotes({ showToast: (m) => this.showToast(m) });
    this.wanna = new WannaAgent({
      taskManager: this.taskManager,
      showToast: (m) => this.showToast(m),
      onProcessing: (busy) => { this.agentProcessing = busy; this.renderIdle(); }
    });
    this.mediaPlayer = new MediaPlayer({
      onStateChange: (s) => {
        const key = `${s.playing}|${s.title}|${s.artist || ""}`;
        if (key === this._lastMediaKey) return;
        this._lastMediaKey = key;
        this.mediaState = s;
        this.renderIdle();
      }
    });
    this.dashboard = new DashboardWidget({});
    this.system = new SystemTracker({});
    this.shelf = new Shelf({ showToast: (m) => this.showToast(m) });
    this.water = new WaterTracker({ onUpdate: () => this.renderWater() });
    this.pomodoro = new PomodoroTimer({
      onTick: () => { this.pomoRunning = this.pomodoro.isRunning; this.renderIdle(); },
      onComplete: () => this.showToast("Pomodoro selesai, Mr Wan. Istirahat dulu.")
    });

    this.setupWater();
    this.setupNavigation();
    this.setupHover();
    this.setupDraggable();
    if (this.dom.btnClose) this.dom.btnClose.addEventListener("click", () => closeApp());

    this.applySettings(this.settings.settings);
    this.updateClock();
    this.scheduleClock();
    this.fetchTelemetry();
    // Battery/Wi-Fi change slowly; 30s is plenty for the glyph and keeps
    // idle CPU near zero. Expand triggers an immediate refresh.
    setInterval(() => this.fetchTelemetry(), 30000);
    this.setActiveTab("home");
    this.applySize(false);
    console.log("[NOMAD] Frontend ready (Poni scale, fit-content pages).");
  }

  applySettings(s) {
    const c = this.dom.container;
    if (c) {
      c.classList.remove("style-notch", "style-capsule", "style-island");
      c.classList.add(`style-${s.style || "notch"}`);
    }
    if (this.prayerTimes) {
      this.prayerTimes.setCity(s.city);
      this.prayerTimes.setSoundEnabled(s.prayerSound);
    }
    if (this.dashboard) this.dashboard.setCity(s.city);
    this.renderIdle();
    this.applySize(this.isExpanded);
  }

  /** Single glyph element (no duplicate ring): move between idle/top slots. */
  moveGlyph(expanded) {
    if (!this.dom.glyph) return;
    const slot = document.querySelector(expanded ? ".top-glyph-slot" : ".idle-glyph-slot");
    if (slot && this.dom.glyph.parentElement !== slot) slot.appendChild(this.dom.glyph);
  }

  greetingText() {
    const h = new Date().getHours();
    if (h < 5) return "Good night, Mr Wan";
    if (h < 12) return "Good morning, Mr Wan";
    if (h < 18) return "Good afternoon, Mr Wan";
    return "Good evening, Mr Wan";
  }

  idleWidth() {
    const s = this.settings ? this.settings.settings : { standby: false, idleBlocks: {} };
    if (s.standby) return 190;
    const blocks = s.idleBlocks || {};
    const music = this.mediaState.playing && blocks.music !== false;
    const slot2 = this.slot2Visible();
    if (music && slot2) return 420;
    if (music) return 300;
    if (slot2) return 430;
    return 330;
  }

  slot2Visible() {
    const s = this.settings ? this.settings.settings : { standby: false, idleBlocks: {} };
    if (s.standby) return false;
    const blocks = s.idleBlocks || {};
    if (this.agentProcessing && blocks.agent !== false) return true;
    if (this.pomoRunning && blocks.pomodoro !== false) return true;
    if (this.prayerState && blocks.prayer !== false && this.prayerState.remainingSec <= 3600) return true;
    return false;
  }

  renderIdle() {
    if (!this.dom.container || this.isExpanded) return;
    const s = this.settings ? this.settings.settings : { standby: false, idleBlocks: {} };
    const blocks = s.idleBlocks || {};
    const music = !s.standby && this.mediaState.playing && blocks.music !== false;

    if (this.dom.greeting) {
      this.dom.greeting.textContent = music
        ? (this.mediaState.title || "Now playing")
        : s.standby
          ? this.clockText()
          : this.greetingText();
      this.dom.greeting.hidden = !s.standby && !music && blocks.greeting === false;
    }
    if (this.dom.idleDate) {
      const now = new Date();
      this.dom.idleDate.textContent = music
        ? (this.mediaState.artist || "")
        : now.toLocaleDateString("en-GB", { weekday: "short", day: "numeric", month: "short" });
      this.dom.idleDate.hidden = s.standby || (!music && blocks.greeting === false);
    }
    if (this.dom.idleCover) this.dom.idleCover.hidden = !music;
    if (this.dom.idleWave) this.dom.idleWave.hidden = !music;

    // Live Activities slot 2: agent > pomodoro > prayer countdown (<=60m).
    const showAgent = !s.standby && this.agentProcessing && blocks.agent !== false;
    const showPomo = !showAgent && !s.standby && this.pomoRunning && blocks.pomodoro !== false;
    const showPrayer = !showAgent && !showPomo && !s.standby && blocks.prayer !== false &&
      this.prayerState && this.prayerState.remainingSec <= 3600;
    if (this.dom.pillAgent) this.dom.pillAgent.hidden = !showAgent;
    if (this.dom.pillPomo) this.dom.pillPomo.hidden = !showPomo;
    if (this.dom.pillPrayer) this.dom.pillPrayer.hidden = !showPrayer;
    if (this.dom.idleSlot2) this.dom.idleSlot2.hidden = !(showAgent || showPomo || showPrayer);

    this.applySize(false);
  }

  clockText() {
    const now = new Date();
    const days = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
    return `${String(now.getHours()).padStart(2, "0")}.${String(now.getMinutes()).padStart(2, "0")} ∙ ${days[now.getDay()]} ${String(now.getDate()).padStart(2, "0")}`;
  }

  updateClock() {
    const text = this.clockText();
    if (text === this._lastClockText) return;
    this._lastClockText = text;
    if (this.dom.clock) this.dom.clock.textContent = text;
    if (!this.isExpanded) this.renderIdle();
  }

  /** Clock shows HH.MM only: wake once per minute, aligned to the boundary. */
  scheduleClock() {
    const now = new Date();
    const ms = 60000 - (now.getSeconds() * 1000 + now.getMilliseconds()) + 50;
    setTimeout(() => { this.updateClock(); this.scheduleClock(); }, ms);
  }

  applySize(expanded) {
    const c = this.dom.container;
    if (!c) return;
    const size = expanded ? (PAGE_SIZES[this.activeTab] || PAGE_SIZES.home) : { w: this.idleWidth(), h: IDLE_H };
    const key = `${size.w}x${size.h}:${expanded}:${this.xOffset}`;
    if (key === this._lastSizeKey) return; // no DOM write, no IPC when unchanged
    this._lastSizeKey = key;
    c.style.width = `${size.w}px`;
    c.style.height = `${size.h}px`;
    setNotchExpanded(size.w, size.h, expanded, this.xOffset);
  }

  setupNavigation() {
    document.querySelectorAll(".nomad-tab-btn").forEach((btn) => {
      btn.addEventListener("click", (e) => {
        e.stopPropagation();
        this.setActiveTab(btn.dataset.tab);
      });
    });
    if (this.dom.btnGear) {
      this.dom.btnGear.addEventListener("click", (e) => {
        e.stopPropagation();
        this.setActiveTab(this.activeTab === "settings" ? "home" : "settings");
      });
    }
  }

  setActiveTab(tabName) {
    this.activeTab = tabName;
    document.querySelectorAll(".nomad-tab-btn").forEach((b) => {
      b.classList.toggle("active", b.dataset.tab === tabName);
    });
    document.querySelectorAll(".scene-pane").forEach((pane) => {
      pane.classList.toggle("active", pane.id === `scene-${tabName}`);
    });
    if (this.dom.btnGear) this.dom.btnGear.classList.toggle("active", tabName === "settings");
    if (tabName === "tasks" && this.taskManager) this.taskManager.renderTasks();
    if (this.system) this.system.setExpanded(this.isExpanded && tabName === "system");
    if (this.isExpanded) this.applySize(true);
  }

  setupHover() {
    const c = this.dom.container;
    if (!c) return;
    c.addEventListener("mouseenter", () => {
      clearTimeout(this.leaveTimeout);
      if (!this.isExpanded) {
        this.isExpanded = true;
        c.classList.remove("collapsed");
        c.classList.add("expanded");
        this.moveGlyph(true);
        this.applySize(true);
        this.fetchTelemetry();
        if (this.activeTab === "tasks") this.taskManager.renderTasks();
        if (this.system) this.system.setExpanded(this.activeTab === "system");
      }
    });
    c.addEventListener("mouseleave", () => {
      if (!this.isExpanded) return;
      this.leaveTimeout = setTimeout(() => {
        this.isExpanded = false;
        c.classList.remove("expanded");
        c.classList.add("collapsed");
        this.moveGlyph(false);
        if (this.system) this.system.setExpanded(false);
        setTimeout(() => {
          if (!this.isExpanded) { this.renderIdle(); trimMemory(); }
        }, 340);
        this.applySize(false);
      }, 250);
    });
  }

  setupDraggable() {
    const clock = this.dom.clock;
    if (!clock) return;
    let dragging = false, startX = 0, initialOffset = 0;
    clock.addEventListener("mousedown", (e) => {
      if (e.button !== 0) return;
      dragging = true;
      startX = e.screenX;
      initialOffset = this.xOffset;
      e.preventDefault();
    });
    window.addEventListener("mousemove", (e) => {
      if (!dragging) return;
      this.xOffset = initialOffset + (e.screenX - startX);
      this.applySize(this.isExpanded);
    });
    window.addEventListener("mouseup", () => {
      if (dragging) {
        dragging = false;
        localStorage.setItem("nomad_notch_x_offset", this.xOffset);
      }
    });
    clock.addEventListener("dblclick", (e) => {
      e.stopPropagation();
      this.xOffset = 0;
      localStorage.setItem("nomad_notch_x_offset", 0);
      this.applySize(this.isExpanded);
      this.showToast("Posisi notch balik ke tengah, Mr Wan.");
    });
  }

  setupWater() {
    const bind = (id, fn) => {
      const el = document.getElementById(id);
      if (el) el.addEventListener("click", fn);
    };
    bind("btn-water-250", () => this.water.drink(250));
    bind("btn-water-refill", () => this.water.refill());
    bind("btn-water-reset", () => this.water.reset());
    this.renderWater();
  }

  renderWater() {
    if (!this.water) return;
    const st = this.water.state;
    const pct = this.water.getPercent();
    const set = (id, v) => { const el = document.getElementById(id); if (el) el.textContent = v; };
    set("water-taken", st.taken);
    set("water-goal", st.goal);
    set("water-percent", `${pct}%`);
    set("water-sub", pct >= 100 ? "Target air tercapai. Mantap, Mr Wan." : `Kurang ${Math.max(0, st.goal - st.taken)} mL lagi, Mr Wan.`);
    const fill = document.getElementById("water-fill");
    if (fill) fill.style.width = `${pct}%`;
  }

  async fetchTelemetry() {
    try {
      const [battery, wifi] = await Promise.all([getBatteryStatus(), getWifiStatus()]);
      if (battery) this.currentBattery = battery;
      if (wifi) this.currentWifi = wifi;
    } catch (e) {
      console.warn("[NOMAD] Telemetry failed:", e);
    }
    updateStatusGlyph("status", {
      battery: this.currentBattery.percentage,
      charging: this.currentBattery.is_charging,
      hasBattery: this.currentBattery.has_battery,
      wifiLevel: this.currentWifi.level,
      isOffline: !navigator.onLine,
      isDisconnected: !this.currentWifi.connected
    });
  }

  showToast(msg) {
    let toast = document.getElementById("nomad-toast");
    if (!toast) {
      toast = document.createElement("div");
      toast.id = "nomad-toast";
      toast.className = "nomad-toast";
      document.body.appendChild(toast);
    }
    toast.textContent = msg;
    toast.style.opacity = "1";
    toast.style.transform = "translateX(-50%) translateY(0)";
    clearTimeout(this.toastTimeout);
    this.toastTimeout = setTimeout(() => {
      toast.style.opacity = "0";
      toast.style.transform = "translateX(-50%) translateY(16px)";
    }, 2500);
  }
}

if (document.readyState === "loading") {
  document.addEventListener("DOMContentLoaded", () => { window.nomadApp = new NomadApp(); });
} else {
  window.nomadApp = new NomadApp();
}
