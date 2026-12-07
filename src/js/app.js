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

/* Width per page; height is measured from real content at runtime
   (fitExpanded, like the Space) — no guessed page heights. */
export const PAGE_WIDTHS = {
  home: 540, dashboard: 540, tasks: 540, notes: 540, shelf: 540,
  islamic: 540, health: 540, system: 540, agent: 540, settings: 540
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
      onTick: (next) => { this.prayerState = next; this.renderIdle(); this.renderTodayLines(); }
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
    this.setupGlyphPop();
    this.renderHomeCalendar();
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
    this.previewHook();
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
    const bar = document.getElementById("idle-bar");
    if (!bar) return 260;
    const prev = this.dom.container.style.width;
    this.dom.container.style.width = "max-content";
    const w = Math.ceil(bar.scrollWidth) + 2;
    this.dom.container.style.width = prev;
    return Math.max(96, Math.min(460, w));
  }


  renderIdle() {
    if (!this.dom.container || this.isExpanded) return;
    const s = this.settings ? this.settings.settings : { standby: false, idleBlocks: {} };
    const blocks = s.idleBlocks || {};
    // One focus only. Priority: agent > pomodoro > prayer (<=60m) > music > greeting.
    let focus = "greeting";
    if (s.standby) focus = "standby";
    else if (this.agentProcessing && blocks.agent !== false) focus = "agent";
    else if (this.pomoRunning && blocks.pomodoro !== false) focus = "pomo";
    else if (this.prayerState && blocks.prayer !== false && this.prayerState.remainingSec <= 3600) focus = "prayer";
    else if (this.mediaState.playing && blocks.music !== false) focus = "music";

    const showGreeting = focus === "greeting" || focus === "standby";
    if (this.dom.greeting) {
      this.dom.greeting.textContent = focus === "standby" ? this.clockText() : this.greetingText();
      this.dom.greeting.hidden = !showGreeting || (focus === "greeting" && blocks.greeting === false);
    }
    if (this.dom.idleDate) {
      const now = new Date();
      this.dom.idleDate.textContent = "· " + now.toLocaleDateString("en-GB", { weekday: "short", day: "numeric" });
      this.dom.idleDate.hidden = focus !== "greeting" || blocks.greeting === false;
    }
    if (this.dom.idleCover) this.dom.idleCover.hidden = focus !== "music";
    if (this.dom.idleWave) this.dom.idleWave.hidden = focus !== "music";
    if (this.dom.pillAgent) this.dom.pillAgent.hidden = focus !== "agent";
    if (this.dom.pillPomo) this.dom.pillPomo.hidden = focus !== "pomo";
    if (this.dom.pillPrayer) this.dom.pillPrayer.hidden = focus !== "prayer";
    if (this.dom.idleSlot2) this.dom.idleSlot2.hidden = !(focus === "agent" || focus === "pomo" || focus === "prayer");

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
    let w, h;
    if (expanded) {
      w = PAGE_WIDTHS[this.activeTab] || 540;
      // Measure real content height at target width, then lock it in.
      const prevW = c.style.width, prevH = c.style.height, prevT = c.style.transition;
      c.style.transition = "none";
      c.style.width = `${w}px`;
      c.style.height = "auto";
      h = Math.min(400, Math.ceil(c.scrollHeight));
      c.style.width = prevW; c.style.height = prevH;
      void c.offsetHeight;
      c.style.transition = prevT;
    } else {
      w = this.idleWidth();
      h = IDLE_H;
    }
    const key = `${w}x${h}:${expanded}:${this.xOffset}`;
    if (key === this._lastSizeKey) return; // no DOM write, no IPC when unchanged
    this._lastSizeKey = key;
    c.style.width = `${w}px`;
    c.style.height = `${h}px`;
    setNotchExpanded(w, h, expanded, this.xOffset);
  }

  /** Re-measure after async content lands (weather, prayer, lyrics). */
  refit() { if (this.isExpanded) this.applySize(true); }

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
    if (tabName === "notes" && this.quickNotes) this.quickNotes.refreshClipboard();
    this.renderTodayLines();
    if (this.system) this.system.setExpanded(this.isExpanded && tabName === "system");
    if (this.isExpanded) this.applySize(true);
  }

  setupHover() {
    const c = this.dom.container;
    if (!c) return;
    c.addEventListener("mouseenter", () => {
      clearTimeout(this.leaveTimeout);
      clearTimeout(this.enterTimeout);
      this.enterTimeout = setTimeout(() => {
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
      }, 110);
    });
    c.addEventListener("mouseleave", () => {
      clearTimeout(this.enterTimeout);
      this.hideGlyphPop();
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

  setupGlyphPop() {
    const pop = document.getElementById("glyph-pop");
    if (!pop || !this.dom.glyph) return;
    this.dom.glyph.style.cursor = "pointer";
    document.addEventListener("click", (e) => {
      const slot = e.target.closest ? e.target.closest("[data-glyph-slot]") : null;
      if (slot) {
        e.stopPropagation();
        if (!pop.hidden) { pop.hidden = true; return; }
        const b = this.currentBattery, w = this.currentWifi;
        pop.innerHTML =
          `<div>Baterai <b>${b.percentage}%</b>${b.is_charging ? " · ngecas" : ""}</div>` +
          `<div>Wi-Fi <b>${w.connected ? (w.ssid || "tersambung") : "putus"}</b>${w.connected ? ` · sinyal ${w.signal}%` : ""}</div>`;
        pop.hidden = false;
        this.fetchTelemetry();
      } else if (!pop.hidden && !pop.contains(e.target)) {
        pop.hidden = true;
      }
    });
  }

  hideGlyphPop() {
    const pop = document.getElementById("glyph-pop");
    if (pop) pop.hidden = true;
  }

  renderHomeCalendar() {
    const row = document.getElementById("home-week-row");
    if (!row) return;
    const now = new Date();
    const monday = new Date(now);
    monday.setDate(now.getDate() - ((now.getDay() + 6) % 7));
    const names = ["Sen", "Sel", "Rab", "Kam", "Jum", "Sab", "Min"];
    row.innerHTML = names.map((n, i) => {
      const d = new Date(monday); d.setDate(monday.getDate() + i);
      const today = d.toDateString() === now.toDateString();
      return `<span class="week-day${today ? " today" : ""}">${n}<b>${d.getDate()}</b></span>`;
    }).join("");
    this.renderTodayLines();
  }

  renderTodayLines() {
    const lines = [];
    if (this.prayerState && this.prayerState.name) {
      const mins = Math.max(0, Math.round(this.prayerState.remainingSec / 60));
      const label = { Fajr: "Subuh", Sunrise: "Terbit", Dhuhr: "Dzuhur", Asr: "Ashar", Maghrib: "Maghrib", Isha: "Isya" }[this.prayerState.name] || this.prayerState.name;
      lines.push(`<div class="today-line prayer-line"><span class="dot"></span>${label} ${(this.prayerState.time || "").replace(":", ".")} · ${mins} mnt lagi</div>`);
    }
    const tasks = (this.taskManager ? this.taskManager.tasks : []).filter((t) => !t.completed).slice(0, 2);
    tasks.forEach((t) => {
      lines.push(`<div class="today-line"><span class="dot"></span>${t.dueTime ? t.dueTime + " · " : ""}${String(t.title).replace(/</g, "&lt;")}</div>`);
    });
    if (!lines.length) lines.push(`<div class="today-line"><span class="dot"></span>Hari ini bersih, Mr Wan.</div>`);
    ["home-today-lines", "dash-today-lines"].forEach((id) => {
      const el = document.getElementById(id);
      if (el) el.innerHTML = lines.join("");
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

  previewHook() {
    if (window.__TAURI_INTERNALS__) return;
    const q = new URLSearchParams(location.search);
    if (!q.has("page") && !q.has("idle")) return;
    document.body.style.background = "#23262e";
    if (q.get("mock") === "music") {
      this.mediaState = { playing: true, title: "Mock Song", artist: "Mock Artist" };
      if (this.mediaPlayer) this.mediaPlayer.mockPlaying();
    }
    if (q.get("mock") === "prayer") {
      this.prayerState = { name: "Maghrib", time: "18.12", remainingSec: 2520 };
      const pt = document.getElementById("pill-prayer-text");
      if (pt) pt.textContent = "Maghrib 42m";
    }
    if (q.has("idle")) { this.renderIdle(); return; }
    const page = q.get("page") || "home";
    this.isExpanded = true;
    this.dom.container.classList.remove("collapsed");
    this.dom.container.classList.add("expanded");
    this.moveGlyph(true);
    this.setActiveTab(page);
    this.applySize(true);
    setTimeout(() => this.applySize(true), 600);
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
