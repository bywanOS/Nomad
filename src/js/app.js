/**
 * NOMAD - Main controller.
 * Hover opens (AGENTS.md), fit-content size per page (460-540px wide),
 * idle 26px one-focus + Live Activities second slot, consistent top bar,
 * Settings only via gear. Window resize via setNotchExpanded(width, height,
 * expanded, offsetX) — backend adapts to { width, height, expanded }.
 */

import { setNotchExpanded, getBatteryStatus, getWifiStatus, closeApp, trimMemory, setAlwaysOnTop, setClickThrough } from "./tauri-bridge.js";
import { updateStatusGlyph } from "./status-glyph.js";
import { mountIcons, iconSvg } from "./icons.js";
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
import { SettingsManager, formatIdleTime } from "./settings.js";

/* Width per page; height is measured from real content at runtime
   (fitExpanded, like the Space) — no guessed page heights. */
export const PAGE_WIDTHS = {
  home: 540, dashboard: 540, tasks: 540, notes: 540, shelf: 540,
  islamic: 540, health: 540, system: 540, agent: 540, settings: 540
};
let IDLE_H = 26;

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
    this.agentDone = false;
    this.agentDoneTimeout = null;
    // Unknown until IPC answers — never fake 100%/connected.
    this.currentBattery = { percentage: null, is_charging: false, has_battery: false, available: false };
    this.currentWifi = { connected: false, signal: null, level: 0, ssid: "", available: false };
    this.overlay = { toastH: 0, toastW: 0, pop: false, hud: false };
    this._todayKey = new Date().toDateString();
    this._lastPosition = undefined;

    this.dom = {
      container: document.getElementById("notch-container"),
      clock: document.getElementById("notch-clock"),
      idleTime: document.getElementById("idle-time"),
      idleDate: document.getElementById("idle-date"),
      idleMusic: document.getElementById("idle-music"),
      idlePool: document.getElementById("idle-pool"),
      idleZones: {
        left: document.getElementById("idle-zone-left"),
        center: document.getElementById("idle-zone-center"),
        right: document.getElementById("idle-zone-right")
      },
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
      onProcessing: (busy) => {
        const wasBusy = this.agentProcessing;
        this.agentProcessing = busy;
        clearTimeout(this.agentDoneTimeout);
        if (busy) this.agentDone = false;
        else if (wasBusy) {
          // Transient "Wanna selesai" focus in the idle group, 4s.
          this.agentDone = true;
          this.agentDoneTimeout = setTimeout(() => { this.agentDone = false; this.renderIdle(); }, 4000);
        }
        this.renderIdle();
      }
    });
    this.mediaPlayer = new MediaPlayer({
      showToast: (m) => this.showToast(m),
      onHudChange: (visible) => this.setHudVisible(visible),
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
    this.water = new WaterTracker({
      onUpdate: () => this.renderWater(),
      showToast: (m) => this.showToast(m)
    });
    this.pomodoro = new PomodoroTimer({
      onTick: () => { this.pomoRunning = this.pomodoro.isRunning; this.renderIdle(); },
      onComplete: (finishedMode) => this.showToast(
        finishedMode === "focus"
          ? "Fokus selesai, Mr Wan. Istirahat dulu."
          : "Istirahat selesai, Mr Wan. Balik fokus."
      )
    });

    this.setupWater();
    this.setupGlyphPop();
    this.renderHomeCalendar();
    this.setupNavigation();
    this.setupRefitObserver();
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
      c.style.setProperty("--pill-radius", `${s.radius || 15}px`);
      c.style.setProperty("--idle-h", `${s.idleSize || 26}px`);
      // Island glass: expanded alpha from the transparency slider
      // (default 6% -> .94, readable over busy text); idle a touch
      // more transparent but floored so idle text stays readable.
      const glassT = Math.max(0, Math.min(30, s.glassTransparency ?? 6));
      c.style.setProperty("--glass-alpha", String(1 - glassT / 100));
      c.style.setProperty("--glass-alpha-idle", String(Math.max(0.86, 0.95 - glassT / 100)));
      if (s.accent) document.documentElement.style.setProperty("--accent", s.accent);
    }
    IDLE_H = s.idleSize || 26;
    this.hoverDelay = s.hoverDelay ?? 110;
    this.awaySec = s.awaySec || 0;
    this.trimOnCollapse = s.trimOnCollapse !== false;
    this.swipePages = s.swipePages !== false;
    // Position preset applies only when the user picks it (see
    // applyPositionPreset from Settings). On startup the saved drag
    // offset wins — a preset must not reset it on every restart.
    if (this._lastPosition === undefined) this._lastPosition = s.position || "center";
    // Modules in nav — never all off (empty nav, stranded pill).
    if (s.modules && !Object.values(s.modules).some(Boolean)) s.modules.home = true;
    document.querySelectorAll(".nomad-tab-btn").forEach((b) => {
      const on = !s.modules || s.modules[b.dataset.tab] !== false;
      b.style.display = on ? "" : "none";
    });
    if (s.modules && s.modules[this.activeTab] === false && this.activeTab !== "settings") {
      this.setActiveTab("home");
    }
    if (this.prayerTimes) {
      this.prayerTimes.setCity(s.city);
      this.prayerTimes.setSoundEnabled(s.prayerSound);
      this.prayerTimes.setMethod(s.prayerMethod || "kemenag");
      this.prayerTimes.setRemindMin(s.prayerRemindMin || 0);
    }
    this.prayerCountdown = s.prayerCountdown !== false;
    this.agentStatusPill = s.agentStatus !== false;
    if (this.dashboard) this.dashboard.setCity(s.city);
    if (this.mediaPlayer) this.mediaPlayer.setToggles({ wave: s.musicWave, lyrics: s.musicLyrics, hud: s.musicHud });
    if (this.water) { this.water.setGoal(s.waterGoal || 2000); this.water.setReminder(s.waterInterval || 45); this.renderWater(); }
    if (this.pomodoro) this.pomodoro.setDurations(s.pomoFocus || 25, s.pomoBreak || 5);
    if (this.wanna) this.wanna.setPersona(s.agentPersona, s.callName, s.greetingLang);
    const vis = (sel, on) => document.querySelectorAll(sel).forEach((el) => el.style.display = on === false ? "none" : "");
    vis(".verse", s.showVerse); vis(".qibla-row", s.showQibla);
    vis("#prayer-hijri-date", s.showHijri);
    vis(".agent-quick-chip", s.agentChips);
    vis("#day-progress-card", s.dayProgress);
    if (this.dashboard) this.dashboard.setDayProgressEnabled(s.dayProgress !== false);
    if (this.water && s.bottleSize) this.water.setBottleSize(s.bottleSize);
    if (this.pomodoro) this.pomodoro.soundEnabled = s.pomoSound !== false;
    document.body.classList.toggle("no-clipboard-strip", s.clipboardStrip === false);
    if (this.quickNotes) this.quickNotes.setClipboardEnabled(s.clipboardStrip !== false);
    document.body.classList.toggle("no-quota-rings", s.quotaRings === false);
    if (this.system) this.system.quotaRingsEnabled = s.quotaRings !== false;
    setAlwaysOnTop(s.alwaysTop !== false);
    setClickThrough(Boolean(s.clickThrough) && !this.isExpanded);
    this.clickThroughIdle = Boolean(s.clickThrough);
    this.scheduleAway();
    this._lastClockText = null;
    this.updateClock();
    clearTimeout(this._clockTimer);
    this.scheduleClock();
    this.renderIdle();
    this.applySize(this.isExpanded);
  }

  scheduleAway() {
    clearTimeout(this.awayTimeout);
    if (!this.awaySec || this.isExpanded) return;
    this.awayTimeout = setTimeout(() => {
      if (!this.isExpanded && this.dom.container) {
        this.dom.container.classList.add("away");
        this._lastSizeKey = null;
        this.applySize(false);
      }
    }, this.awaySec * 1000);
  }

  /** Single glyph element (no duplicate ring): move between idle/top slots. */
  moveGlyph(expanded) {
    if (!this.dom.glyph) return;
    const slot = document.querySelector(expanded ? ".top-glyph-slot" : ".idle-glyph-slot");
    if (slot && this.dom.glyph.parentElement !== slot) slot.appendChild(this.dom.glyph);
  }

  idleWidth() {
    const bar = document.getElementById("idle-bar");
    if (!bar) return 260;
    const prev = this.dom.container.style.width;
    this.dom.container.style.width = "max-content";
    const w = Math.ceil(bar.scrollWidth);
    this.dom.container.style.width = prev;
    return Math.max(64, Math.min(460, w));
  }


  /** Idle = satu grup rapat fit-content (koreksi Mr Wan 21:40 WIB).
      Posisi kiri/tengah/kanan dari Settings dihormati sebagai URUTAN,
      kolom kosong tidak menyisakan ruang. Fokus kejadian (agent >
      pomodoro > shalat <=60m > musik main) selalu di TENGAH grup;
      jam jadi pengapit, tidak menggeser fokus ke samping. */
  renderIdle() {
    if (!this.dom.container || this.isExpanded) return;
    const s = this.settings ? this.settings.settings : {};
    const layout = { left: "none", center: "time", right: "glyph", ...(s.idleLayout || {}) };
    if (s.standby) { layout.left = "none"; layout.center = "time"; layout.right = "glyph"; }

    let focus = null;
    if (!s.standby && s.agentStatus !== false && (this.agentProcessing || this.agentDone)) focus = "agent";
    else if (!s.standby && this.pomoRunning) focus = "pomodoro";
    else if (!s.standby && s.prayerCountdown !== false && this.prayerState && this.prayerState.remainingSec <= 3600) focus = "prayer";
    else if (!s.standby && this.mediaState.playing) focus = "music";

    const blockEls = {
      time: this.dom.idleTime,
      date: this.dom.idleDate,
      music: this.dom.idleMusic,
      prayer: this.dom.pillPrayer,
      pomodoro: this.dom.pillPomo,
      agent: this.dom.pillAgent,
      glyph: document.querySelector(".idle-glyph-slot")
    };
    const visible = (id) => {
      if (id === "music") return this.mediaState.playing;
      if (id === "pomodoro") return this.pomoRunning;
      if (id === "agent") return s.agentStatus !== false && (this.agentProcessing || this.agentDone);
      if (id === "prayer") return s.prayerCountdown !== false && Boolean(this.prayerState);
      return true;
    };

    if (this.dom.idleTime) this.dom.idleTime.textContent = this.timeText();
    if (this.dom.idleDate) {
      const now = new Date();
      const days = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
      this.dom.idleDate.textContent = `${days[now.getDay()]} ${now.getDate()}`;
    }
    const agentText = document.getElementById("pill-agent-text");
    if (agentText) agentText.textContent = this.agentDone && !this.agentProcessing ? "Wanna selesai ✓" : "Wanna mikir…";

    // Configured blocks in left->center->right order, visible only.
    const order = [];
    ["left", "center", "right"].forEach((pos) => {
      const id = layout[pos];
      if (id && id !== "none" && blockEls[id] && visible(id) && !order.includes(id)) order.push(id);
    });
    // Focus moves to the middle of the group; other blocks keep order.
    if (focus) {
      const rest = order.filter((id) => id !== focus);
      const mid = Math.floor(rest.length / 2);
      rest.splice(mid, 0, focus);
      order.length = 0;
      order.push(...rest);
    }
    if (!order.length) order.push("time");

    // Distribute: focus (or middle block) in center zone, flanks beside
    // it. Empty zones render display:none, so no hollow space remains.
    const zones = { left: [], center: [], right: [] };
    if (focus) {
      const i = order.indexOf(focus);
      zones.left = order.slice(0, i);
      zones.center = [focus];
      zones.right = order.slice(i + 1);
    } else if (order.length === 1) {
      zones.center = order;
    } else if (order.length === 2) {
      zones.left = [order[0]];
      zones.right = [order[1]];
    } else {
      zones.left = [order[0]];
      zones.center = order.slice(1, -1);
      zones.right = [order[order.length - 1]];
    }

    const used = new Set();
    ["left", "center", "right"].forEach((pos) => {
      const zone = this.dom.idleZones[pos];
      if (!zone) return;
      zones[pos].forEach((id) => {
        const el = blockEls[id];
        if (!el || used.has(id)) return;
        el.hidden = false;
        zone.appendChild(el); // append in order, also reorders in place
        used.add(id);
      });
    });
    // Everything not placed returns to the hidden pool.
    Object.entries(blockEls).forEach(([id, el]) => {
      if (el && !used.has(id)) {
        el.hidden = id !== "glyph";
        if (this.dom.idlePool && el.parentElement !== this.dom.idlePool) this.dom.idlePool.appendChild(el);
      }
    });
    this.moveGlyph(false);
    this.applySize(false);
  }

  timeText() {
    const format = this.settings ? this.settings.settings.timeFormat : "dot24";
    return formatIdleTime(new Date(), format);
  }

  clockText() {
    const now = new Date();
    const days = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
    const hm = `${String(now.getHours()).padStart(2, "0")}.${String(now.getMinutes()).padStart(2, "0")}`;
    return `${hm} ∙ ${days[now.getDay()]} ${String(now.getDate()).padStart(2, "0")}`;
  }

  updateClock() {
    const todayKey = new Date().toDateString();
    if (todayKey !== this._todayKey) {
      this._todayKey = todayKey;
      this.onDayRollover();
    }
    const text = this.clockText() + "|" + this.timeText();
    if (text === this._lastClockText) return;
    this._lastClockText = text;
    if (this.dom.clock) this.dom.clock.textContent = this.clockText();
    if (!this.isExpanded) this.renderIdle();
  }

  /** Wake once per minute; once per second only if seconds format chosen. */
  scheduleClock() {
    const now = new Date();
    const withSeconds = this.settings && this.settings.settings.timeFormat === "seconds";
    const ms = withSeconds
      ? 1000 - now.getMilliseconds() + 20
      : 60000 - (now.getSeconds() * 1000 + now.getMilliseconds()) + 50;
    this._clockTimer = setTimeout(() => { this.updateClock(); this.scheduleClock(); }, ms);
  }

  /** Per-mode geometry. Notch flush/solid; Capsule compact float;
      Island larger float with roomier expanded width and taller,
      wider two-sided idle. Insets give the transparent window room
      for each mode's top offset, border, radius and shadow. */
  styleMetrics() {
    const style = (this.settings && this.settings.settings.style) || "notch";
    return {
      notch: { dw: 0, idleExtraH: 0, border: 0, insets: { x: 0, top: 0, bottom: 0 } },
      capsule: { dw: -16, idleExtraH: 2, border: 2, insets: { x: 18, top: 6, bottom: 24 } },
      island: { dw: 24, idleExtraH: 8, border: 2, insets: { x: 22, top: 12, bottom: 30 } }
    }[style] || { dw: 0, idleExtraH: 0, border: 0, insets: { x: 0, top: 0, bottom: 0 } };
  }

  applySize(expanded) {
    const c = this.dom.container;
    if (!c) return;
    const m = this.styleMetrics();
    let w, h;
    if (expanded) {
      w = (PAGE_WIDTHS[this.activeTab] || 540) + m.dw;
      // Measure real content height at target width, then lock it in.
      // Cap is only a runaway guard: Settings-Idle measures ~399px in
      // Chromium and more with Windows Segoe UI metrics, so the old
      // 400px cap clipped its bottom rows on the laptop.
      const prevW = c.style.width, prevH = c.style.height, prevT = c.style.transition;
      const scene = document.getElementById("notch-scene-content");
      const prevSceneMax = scene ? scene.style.maxHeight : "";
      if (scene) scene.style.maxHeight = "";
      c.classList.remove("capped");
      c.style.transition = "none";
      c.style.width = `${w}px`;
      c.style.height = "auto";
      // Fit full content height (Windows Segoe metrics included: the
      // measure is the real DOM). Cap only guards small screens; past
      // it the scene scrolls internally instead of clipping rows.
      const cap = Math.min(580, Math.max(340, ((window.screen && screen.availHeight) || 800) - 48));
      const natural = Math.ceil(c.scrollHeight);
      h = Math.min(cap, natural);
      if (this.modalOpen) h = Math.max(h, 252);
      if (natural > cap && scene) {
        c.classList.add("capped");
        const topBar = document.getElementById("top-bar");
        scene.style.maxHeight = `${Math.max(160, cap - (topBar ? topBar.offsetHeight : 40))}px`;
      } else if (scene) {
        scene.style.maxHeight = prevSceneMax && natural > cap ? prevSceneMax : "";
      }
      c.style.width = prevW; c.style.height = prevH;
      void c.offsetHeight;
      c.style.transition = prevT;
    } else if (c.classList.contains("away")) {
      w = 64; h = 8;
    } else {
      w = this.idleWidth() + m.border;
      h = IDLE_H + m.idleExtraH;
    }
    const style = (this.settings && this.settings.settings.style) || "notch";
    const insets = m.insets;
    // Collapsed overlay (toast / glyph popover / volume HUD) gets
    // temporary window room below the pill instead of being clipped
    // by the 26px idle window.
    const overlay = expanded ? { h: 0, w: 0 } : this.overlayExtra();
    const pillH = h;
    h = h + overlay.h;
    // Container itself widens for the overlay (base clips children,
    // so window room alone would still cut the popover/toast sides);
    // the idle bar stays pill-sized and centered via CSS.
    if (overlay.w) w = Math.max(w, overlay.w);
    let winW = w + insets.x * 2;
    const winH = h + insets.top + insets.bottom;
    // Clamp the effective offset so the window never leaves the screen
    // (drag, presets, and width changes all go through here).
    const screenW = (window.screen && screen.availWidth) || window.innerWidth || winW;
    const maxOff = Math.max(0, Math.floor((screenW - winW) / 2));
    const effOffset = Math.max(-maxOff, Math.min(maxOff, this.xOffset || 0));
    this._effOffset = effOffset;
    const key = `${w}x${h}:${winW}x${winH}:${style}:${expanded}:${effOffset}:${this.modalOpen ? 1 : 0}:${overlay.h}`;
    if (key === this._lastSizeKey) return; // no DOM write, no IPC when unchanged
    this._lastSizeKey = key;
    this._lastSizeAt = Date.now();
    c.style.width = `${w}px`;
    c.style.height = `${h}px`;
    c.style.setProperty("--overlay-top", `${pillH + 8}px`);
    c.classList.toggle("overlay-open", overlay.h > 0);
    setNotchExpanded(winW, winH, expanded, effOffset);
  }

  overlayExtra() {
    const o = this.overlay || {};
    const h = Math.max(o.toastH || 0, o.pop ? 92 : 0, o.hud ? 58 : 0);
    const w = h ? Math.max(o.toastW || 0, o.pop ? 304 : 0, o.hud ? 324 : 0) : 0;
    return { h, w };
  }

  setGlyphPopOpen(open) {
    this.overlay.pop = Boolean(open);
    this.applySize(this.isExpanded);
  }

  setHudVisible(visible) {
    if (this.overlay.hud === Boolean(visible)) return;
    this.overlay.hud = Boolean(visible);
    this.applySize(this.isExpanded);
  }

  /** Explicit preset pick from Settings (clamped to the screen). */
  applyPositionPreset(position) {
    this._lastPosition = position;
    const wanted = { left: -460, center: 0, right: 460 }[position] || 0;
    const screenW = (window.screen && screen.availWidth) || window.innerWidth || 1280;
    const maxOff = Math.max(0, Math.floor((screenW - 564) / 2));
    this.xOffset = Math.max(-maxOff, Math.min(maxOff, wanted));
    try { localStorage.setItem("nomad_notch_x_offset", this.xOffset); } catch (e) {}
    this._lastSizeKey = null;
    this.applySize(this.isExpanded);
  }

  onDayRollover() {
    if (this.prayerTimes) this.prayerTimes.refreshDay();
    if (this.dashboard) {
      this.dashboard.fetchWeather(true);
      this.dashboard.updateDayProgress();
    }
    if (this.water) { this.water.checkDay(); this.renderWater(); }
    this.renderHomeCalendar();
    this.renderTodayLines();
    this._lastClockText = null;
  }

  /** API-key modal needs window room and must not collapse mid-typing. */
  setModalOpen(open) {
    this.modalOpen = Boolean(open);
    clearTimeout(this.leaveTimeout);
    if (this.isExpanded) this.applySize(true);
    if (!this.modalOpen && this._pendingToast) {
      const msg = this._pendingToast;
      this._pendingToast = null;
      this.showToast(msg);
    }
  }

  /** Re-measure after async content lands (weather, prayer, lyrics). */
  refit() { if (this.isExpanded) this.applySize(true); }

  /** Content that grows after the first measure (verse/weather/lyrics
      loading, task added, agent reply, shelf drop) used to stay clipped
      at the stale height. Watch the scene's natural size while expanded
      and re-fit; applySize measures at target width and dedupes by key,
      so this cannot loop or spam IPC. Observer cost is nil when idle
      (scene is display:none, callback guarded by isExpanded). */
  setupRefitObserver() {
    if (typeof ResizeObserver === "undefined") return;
    const scene = document.getElementById("notch-scene-content");
    if (!scene) return;
    this._refitObserver = new ResizeObserver((entries) => {
      if (!this.isExpanded) return;
      // Width animates for ~380ms on expand/page switch; only a height
      // change means content outgrew the measured pill. Debounce past
      // the transition so refit never snaps the morph animation.
      const h = entries[0] && entries[0].contentRect ? entries[0].contentRect.height : 0;
      if (Math.abs(h - (this._lastSceneH || 0)) < 1) return;
      this._lastSceneH = h;
      clearTimeout(this._refitTimer);
      // Wait out the 380ms morph transition started by the last
      // applySize; content growth with no transition refits in 60ms.
      const wait = Math.max(60, 430 - (Date.now() - (this._lastSizeAt || 0)));
      this._refitTimer = setTimeout(() => {
        if (this.isExpanded) this.applySize(true);
      }, wait);
    });
    this._refitObserver.observe(scene);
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
    // Wheel / horizontal swipe over expanded pill switches visible pages.
    let wheelLock = 0;
    this.dom.container.addEventListener("wheel", (e) => {
      if (!this.isExpanded || this.swipePages === false) return;
      const delta = Math.abs(e.deltaX) > Math.abs(e.deltaY) ? e.deltaX : (e.shiftKey ? e.deltaY : 0);
      if (Math.abs(delta) < 24 || Date.now() - wheelLock < 350) return;
      wheelLock = Date.now();
      const tabs = [...document.querySelectorAll(".nomad-tab-btn")].filter((b) => b.style.display !== "none").map((b) => b.dataset.tab);
      const i = tabs.indexOf(this.activeTab);
      const next = tabs[(i + (delta > 0 ? 1 : -1) + tabs.length) % tabs.length];
      if (next) this.setActiveTab(next);
    }, { passive: true });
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
      clearTimeout(this.awayTimeout);
      if (c.classList.contains("away")) { c.classList.remove("away"); this._lastSizeKey = null; this.renderIdle(); }
      setClickThrough(false);
      clearTimeout(this.enterTimeout);
      this.enterTimeout = setTimeout(() => {
      if (!this.isExpanded && !this._dragging) {
        this.isExpanded = true;
        c.classList.remove("collapsed");
        c.classList.add("expanded");
        this.moveGlyph(true);
        this.applySize(true);
        this.fetchTelemetry();
        if (this.activeTab === "tasks") this.taskManager.renderTasks();
        if (this.system) this.system.setExpanded(this.activeTab === "system");
      }
      }, this.hoverDelay ?? 110);
    });
    c.addEventListener("mouseleave", () => {
      clearTimeout(this.enterTimeout);
      this.hideGlyphPop();
      if (!this.isExpanded || this.modalOpen) return;
      this.leaveTimeout = setTimeout(() => {
        this.isExpanded = false;
        c.classList.remove("expanded");
        c.classList.add("collapsed");
        this.moveGlyph(false);
        if (this.system) this.system.setExpanded(false);
        setTimeout(() => {
          if (!this.isExpanded) { this.renderIdle(); if (this.trimOnCollapse !== false) trimMemory(); this.scheduleAway(); if (this.clickThroughIdle) setClickThrough(true); }
        }, 340);
        this.applySize(false);
      }, 250);
    });
  }

  setupDraggable() {
    const clock = this.dom.clock;
    if (!clock) return;
    let dragging = false, startX = 0, initialOffset = 0;
    const startDrag = (e) => {
      if (e.button !== 0) return;
      if (e.target.closest && e.target.closest("[data-glyph-slot],button")) return;
      dragging = true;
      this._dragging = true;
      clearTimeout(this.enterTimeout);
      startX = e.screenX;
      initialOffset = this._effOffset !== undefined ? this._effOffset : this.xOffset;
      e.preventDefault();
    };
    clock.addEventListener("mousedown", startDrag);
    const idleBar = document.getElementById("idle-bar");
    if (idleBar) idleBar.addEventListener("mousedown", startDrag);
    window.addEventListener("mousemove", (e) => {
      if (!dragging) return;
      const screenW = (window.screen && screen.availWidth) || window.innerWidth || 1280;
      const maxOff = Math.max(0, Math.floor((screenW - 200) / 2));
      this.xOffset = Math.max(-maxOff, Math.min(maxOff, initialOffset + (e.screenX - startX)));
      try { localStorage.setItem("nomad_notch_x_offset", this.xOffset); } catch (err) {}
      this.applySize(this.isExpanded);
    });
    window.addEventListener("mouseup", () => {
      if (dragging) {
        dragging = false;
        this._dragging = false;
        this.xOffset = this._effOffset !== undefined ? this._effOffset : this.xOffset;
        try { localStorage.setItem("nomad_notch_x_offset", this.xOffset); } catch (err) {}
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
        if (!pop.hidden) { pop.hidden = true; this.setGlyphPopOpen(false); return; }
        const b = this.currentBattery, w = this.currentWifi;
        const batteryText = !b.available || b.percentage == null
          ? (b.has_battery ? "tidak terbaca" : "tidak terbaca")
          : `<b>${b.percentage}%</b>${b.is_charging ? " · ngecas" : ""}`;
        const wifiText = !w.available
          ? "tidak terbaca"
          : w.connected
            ? `<b>${w.ssid || "tersambung"}</b>${typeof w.signal === "number" ? ` · sinyal ${w.signal}%` : ""}`
            : "<b>putus</b>";
        pop.innerHTML =
          `<div class="row-label">${iconSvg("battery-full", 13)}<span>Baterai ${batteryText}</span></div>` +
          `<div class="row-label">${iconSvg("wifi-high", 13)}<span>Wi-Fi ${wifiText}</span></div>`;
        pop.hidden = false;
        this.setGlyphPopOpen(true);
        this.fetchTelemetry();
      } else if (!pop.hidden && !pop.contains(e.target)) {
        pop.hidden = true;
        this.setGlyphPopOpen(false);
      }
    });
  }

  hideGlyphPop() {
    const pop = document.getElementById("glyph-pop");
    if (pop && !pop.hidden) {
      pop.hidden = true;
      this.setGlyphPopOpen(false);
    }
  }

  renderHomeCalendar() {
    const row = document.getElementById("home-week-row");
    if (!row) return;
    const now = new Date();
    const monday = new Date(now);
    monday.setDate(now.getDate() - ((now.getDay() + 6) % 7));
    const names = ["Sen", "Sel", "Rab", "Kam", "Jum", "Sab", "Min"];
    const monthLabel = document.getElementById("home-month-label");
    if (monthLabel) {
      monthLabel.textContent = now.toLocaleDateString("id-ID", { month: "long", year: "numeric" });
    }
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
      lines.push(`<div class="today-line prayer-line"><span class="dot"></span><span class="today-text">${label} ${(this.prayerState.time || "").replace(":", ".")} · ${mins} mnt lagi</span></div>`);
    }
    const tasks = (this.taskManager ? this.taskManager.tasks : []).filter((t) => !t.completed).slice(0, 2);
    tasks.forEach((t) => {
      const title = String(t.title).replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/"/g, "&quot;");
      lines.push(`<div class="today-line"><span class="dot"></span><span class="today-text" title="${title}">${t.dueTime ? t.dueTime + " · " : ""}${title}</span></div>`);
    });
    if (!lines.length) lines.push(`<div class="today-line"><span class="dot"></span><span class="today-text">Hari ini bersih, Mr Wan.</span></div>`);
    // "Hari ini bersih" lives once, on Home next to the calendar.
    const el = document.getElementById("home-today-lines");
    if (el) el.innerHTML = lines.join("");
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
    set("btn-water-refill-label", `Isi ${st.bottleSize}`);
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
      batteryAvailable: this.currentBattery.available !== false && this.currentBattery.percentage != null,
      wifiLevel: this.currentWifi.level,
      wifiAvailable: this.currentWifi.available !== false,
      isOffline: !navigator.onLine,
      isDisconnected: this.currentWifi.available !== false && !this.currentWifi.connected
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
    if (q.get("mock") === "pomodoro") {
      this.pomoRunning = true;
      const pt = document.getElementById("pill-pomo-time");
      if (pt) pt.textContent = "18:24";
    }
    if (q.get("mock") === "agent") this.agentProcessing = true;
    if (q.get("mock") === "agent-done") this.agentDone = true;
    if (q.get("mock") === "music-pause") {
      this.mediaState = { playing: false, title: "Mock Song", artist: "Mock Artist" };
    }
    if (q.get("mock") === "away") this.dom.container.classList.add("away");
    if (q.get("mock") === "standby" && this.settings) this.settings.settings.standby = true;
    if (q.get("mock") === "prayer") {
      this.prayerState = { name: "Maghrib", time: "18.12", remainingSec: 2520 };
      const pt = document.getElementById("pill-prayer-text");
      if (pt) pt.textContent = "Maghrib 42m";
    }
    if (q.get("blocks") && this.settings) {
      q.get("blocks").split(",").forEach((pair) => {
        const [pos, id] = pair.split(":");
        if (this.settings.settings.idleLayout[pos] !== undefined) this.settings.settings.idleLayout[pos] = id;
      });
    }
    if (q.get("timeformat") && this.settings) this.settings.settings.timeFormat = q.get("timeformat");
    if (q.get("glass") && this.settings) this.settings.settings.glassTransparency = Number(q.get("glass"));
    if (q.get("style") && this.settings) {
      this.settings.settings.style = q.get("style");
      this.applySettings(this.settings.settings);
    }
    if (q.get("glyph")) {
      const states = {
        charging: { battery: 82, charging: true, wifiLevel: 3, isDisconnected: false },
        full: { battery: 100, charging: true, wifiLevel: 3, isDisconnected: false },
        low: { battery: 15, charging: false, wifiLevel: 2, isDisconnected: false },
        critical: { battery: 6, charging: false, wifiLevel: 1, isDisconnected: false },
        wifioff: { battery: 64, charging: false, wifiLevel: 0, isDisconnected: true }
      };
      const st = states[q.get("glyph")];
      if (st) setTimeout(() => updateStatusGlyph("status", { hasBattery: true, isOffline: false, ...st }), 300);
    }
    if (q.has("idle")) {
      this.renderIdle();
      if (q.get("mock") === "toast") setTimeout(() => { this.showToast("Pomodoro selesai, Mr Wan. Istirahat dulu."); clearTimeout(this.toastTimeout); }, 150);
      if (q.get("mock") === "pop") {
        const pop = document.getElementById("glyph-pop");
        if (pop) {
          pop.innerHTML = `<div class="row-label"><span>Baterai tidak terbaca</span></div><div class="row-label"><span>Wi-Fi tidak terbaca</span></div>`;
          pop.hidden = false;
          this.setGlyphPopOpen(true);
        }
      }
      if (q.get("mock") === "hud" && this.mediaPlayer) setTimeout(() => { this.mediaPlayer.showHud(64); clearTimeout(this.mediaPlayer.hudTimer); }, 150);
      return;
    }
    const page = q.get("page") || "home";
    if (q.get("pane")) {
      document.querySelectorAll(".set-tab").forEach((tab) => tab.classList.toggle("active", tab.dataset.setpane === q.get("pane")));
      document.querySelectorAll(".set-pane").forEach((pane) => pane.classList.toggle("active", pane.id === `setpane-${q.get("pane")}`));
    }
    this.isExpanded = true;
    this.dom.container.classList.remove("collapsed");
    this.dom.container.classList.add("expanded");
    this.moveGlyph(true);
    this.setActiveTab(page);
    this.applySize(true);
    setTimeout(() => this.applySize(true), 600);
    if (q.get("modal") === "apikey") {
      const m = document.getElementById("agent-apikey-modal");
      if (m) { m.classList.remove("hidden"); this.setModalOpen(true); }
    }
  }

  showToast(msg) {
    if (this.modalOpen) {
      this._pendingToast = msg;
      return;
    }
    let toast = document.getElementById("nomad-toast");
    if (!toast) {
      toast = document.createElement("div");
      toast.id = "nomad-toast";
      toast.className = "nomad-toast";
      (this.dom.container || document.body).appendChild(toast);
    }
    toast.textContent = msg;
    // Reserve overlay room below the collapsed pill so the toast is
    // never clipped by the tiny idle window.
    const textW = Math.min(360, Math.max(220, msg.length * 6.2 + 30));
    const lines = Math.max(1, Math.ceil((msg.length * 6.2) / (textW - 30)));
    this.overlay.toastW = textW + 16;
    this.overlay.toastH = 34 + lines * 15;
    this.applySize(this.isExpanded);
    toast.style.opacity = "1";
    toast.style.transform = "translateX(-50%) translateY(0)";
    clearTimeout(this.toastTimeout);
    this.toastTimeout = setTimeout(() => {
      toast.style.opacity = "0";
      toast.style.transform = "translateX(-50%) translateY(8px)";
      this.overlay.toastH = 0;
      this.overlay.toastW = 0;
      this.applySize(this.isExpanded);
    }, 2500);
  }
}

if (document.readyState === "loading") {
  document.addEventListener("DOMContentLoaded", () => { window.nomadApp = new NomadApp(); });
} else {
  window.nomadApp = new NomadApp();
}
