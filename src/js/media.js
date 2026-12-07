/**
 * NOMAD - Home media (Windows SMTC via Tauri bridge) + LRCLIB lyrics.
 * No synth/demo tracks. Wave bars are a playing indicator (not audio-reactive:
 * SMTC gives no PCM/thumbnail/position, so the cover stays neutral with a
 * source badge and lyric sync is approximated from when the track was seen).
 * Volume HUD: real level only if backend exposes get_volume/set_volume.
 */

import { getMediaSession, mediaPlayPause, mediaNext, mediaPrev, isTauri, getSystemVolume, setSystemVolume } from "./tauri-bridge.js";

export class MediaPlayer {
  constructor(options = {}) {
    this.onStateChange = options.onStateChange || (() => {});
    this.isWindowsMedia = false;
    this.systemSession = null;
    this.mediaPollTimer = null;
    this.isPlaying = false;
    this.trackKey = "";
    this.trackSeenAt = 0;
    this.syncedLyrics = [];
    this.plainLyrics = "";
    this.lyricTimer = null;
    this.volume = null; // null = backend has no volume command
    this.hudTimer = null;
    this.waveEnabled = true; this.lyricsEnabled = true; this.hudEnabled = true;

    this.dom = {
      title: document.getElementById("track-title"),
      artist: document.getElementById("track-artist"),
      albumArt: document.getElementById("media-album-art"),
      idleCover: document.getElementById("idle-cover"),
      wave: document.getElementById("media-wave"),
      idleWave: document.getElementById("idle-wave"),
      curTime: document.getElementById("media-cur-time"),
      durTime: document.getElementById("media-dur-time"),
      progress: document.getElementById("media-progress-bar"),
      btnPlay: document.getElementById("btn-media-play"),
      btnPrev: document.getElementById("btn-media-prev"),
      btnNext: document.getElementById("btn-media-next"),
      btnVolDown: document.getElementById("btn-vol-down"),
      btnVolUp: document.getElementById("btn-vol-up"),
      hud: document.getElementById("volume-hud"),
      hudFill: document.getElementById("volume-hud-fill"),
      hudLabel: document.getElementById("volume-hud-label"),
      lyrics: document.getElementById("media-lyrics-container"),
      noLyrics: document.getElementById("media-no-lyrics"),
      pillMusic: document.getElementById("pill-music"),
      pillTrackTitle: document.getElementById("pill-track-title")
    };

    this.init();
  }

  init() {
    this.buildWave(this.dom.wave, 5);
    this.buildWave(this.dom.idleWave, 5);
    if (this.dom.btnPlay) this.dom.btnPlay.addEventListener("click", () => this.togglePlay());
    if (this.dom.btnPrev) this.dom.btnPrev.addEventListener("click", () => this.prevTrack());
    if (this.dom.btnNext) this.dom.btnNext.addEventListener("click", () => this.nextTrack());
    if (this.dom.btnVolDown) this.dom.btnVolDown.addEventListener("click", () => this.changeVolume(-10));
    if (this.dom.btnVolUp) this.dom.btnVolUp.addEventListener("click", () => this.changeVolume(10));
    this.renderEmpty();
    this.startSystemMediaPolling();
    getSystemVolume().then((v) => { this.volume = v; });
  }

  buildWave(el, bars) {
    if (!el) return;
    el.innerHTML = "";
    for (let i = 0; i < bars; i++) {
      const b = document.createElement("span");
      b.className = "wave-bar";
      b.style.animationDelay = `${(i % 7) * 0.09}s`;
      b.style.animationDuration = `${0.7 + (i % 5) * 0.13}s`;
      el.appendChild(b);
    }
    const dot = document.createElement("span");
    dot.className = "wave-dot";
    el.appendChild(dot);
  }

  setToggles({ wave, lyrics, hud } = {}) {
    if (wave !== undefined) this.waveEnabled = Boolean(wave);
    if (lyrics !== undefined) this.lyricsEnabled = Boolean(lyrics);
    if (hud !== undefined) this.hudEnabled = Boolean(hud);
    [this.dom.wave, this.dom.idleWave].forEach((el) => { if (el) el.style.display = this.waveEnabled ? "" : "none"; });
    this.syncHomeSide(!this.isPlaying);
  }

  setWavePlaying(playing) {
    [this.dom.wave, this.dom.idleWave].forEach((el) => {
      if (el) el.classList.toggle("playing", Boolean(playing));
    });
  }


  renderEmpty() {
    this.isPlaying = false;
    if (this.dom.title) this.dom.title.textContent = isTauri() ? "Tidak ada media aktif" : "Media hanya di app Windows";
    if (this.dom.artist) this.dom.artist.textContent = isTauri() ? "Putar musik di Spotify / YouTube / browser" : "Preview browser: SMTC tidak tersedia";
    if (this.dom.curTime) this.dom.curTime.textContent = "0:00";
    if (this.dom.durTime) this.dom.durTime.textContent = "-0:00";
    if (this.dom.progress) this.dom.progress.style.width = "0%";
    this.setPlayIcon(false);
    this.setWavePlaying(false);
    if (this.dom.pillMusic) this.dom.pillMusic.classList.remove("active");
    if (this.dom.wave) this.dom.wave.hidden = true;
    const badge = document.getElementById("media-source-badge");
    if (badge) badge.hidden = true;
    this.syncHomeSide(true);
    this.onStateChange({ playing: false, title: "" });
  }

  setPlayIcon(playing) {
    if (!this.dom.btnPlay) return;
    this.dom.btnPlay.innerHTML = playing
      ? `<svg width="15" height="15" viewBox="0 0 24 24" fill="currentColor"><rect x="6" y="4" width="4" height="16" rx="1"/><rect x="14" y="4" width="4" height="16" rx="1"/></svg>`
      : `<svg width="15" height="15" viewBox="0 0 24 24" fill="currentColor"><polygon points="6 4 19 12 6 20 6 4"/></svg>`;
  }

  startSystemMediaPolling() {
    this.pollSystemMedia();
  }

  /** Adaptive SMTC poll: 3s while playing (track changes feel instant),
   *  10s when paused/idle so the collapsed pill costs almost nothing. */
  scheduleMediaPoll() {
    clearTimeout(this.mediaPollTimer);
    const delay = this.isPlaying ? 3000 : 10000;
    this.mediaPollTimer = setTimeout(() => this.pollSystemMedia(), delay);
  }

  stopSystemMediaPolling() {
    clearTimeout(this.mediaPollTimer);
    this.mediaPollTimer = null;
  }

  async pollSystemMedia() {
    if (!isTauri()) return;
    try { await this.pollSystemMediaInner(); } finally { this.scheduleMediaPoll(); }
  }

  async pollSystemMediaInner() {
    try {
      const session = await getMediaSession();
      if (session && session.is_active && session.title) {
        this.isWindowsMedia = true;
        this.systemSession = session;
        this.isPlaying = Boolean(session.is_playing);
        const key = `${session.title}|${session.artist || ""}`;
        if (key !== this.trackKey) {
          this.trackKey = key;
          this.trackSeenAt = Date.now();
          this.syncedLyrics = [];
          this.plainLyrics = "";
          this.fetchLrclibLyrics(session.title, session.artist || "");
        }
        if (this.dom.title) this.dom.title.textContent = session.title;
        if (this.dom.artist) {
          const app = session.source_app ? session.source_app.split("!")[0].split(".exe")[0] : "";
          this.dom.artist.textContent = [session.artist, session.album, app].filter(Boolean).join(" • ") || "Windows Media";
        }
        const badge = document.getElementById("media-source-badge");
        if (badge) {
          const app = session.source_app ? session.source_app.split("!")[0].split(".exe")[0] : "";
          badge.textContent = app;
          badge.hidden = !app;
        }
        if (this.dom.wave) this.dom.wave.hidden = !this.isPlaying;
        this.syncHomeSide();
        this.setPlayIcon(this.isPlaying);
        this.setWavePlaying(this.isPlaying);
        if (this.dom.pillMusic) this.dom.pillMusic.classList.toggle("active", this.isPlaying);
        if (this.dom.pillTrackTitle) this.dom.pillTrackTitle.textContent = session.title;
        this.onStateChange({ playing: this.isPlaying, title: session.title, artist: session.artist || "" });
      } else if (this.isWindowsMedia) {
        this.isWindowsMedia = false;
        this.systemSession = null;
        this.trackKey = "";
        this.renderEmpty();
      }
    } catch (e) {
      console.warn("[MediaPlayer] pollSystemMedia error:", e);
    }
  }

  async togglePlay() {
    if (!isTauri()) return;
    await mediaPlayPause();
    setTimeout(() => this.pollSystemMedia(), 300);
  }

  async nextTrack() {
    if (!isTauri()) return;
    await mediaNext();
    setTimeout(() => this.pollSystemMedia(), 400);
  }

  async prevTrack() {
    if (!isTauri()) return;
    await mediaPrev();
    setTimeout(() => this.pollSystemMedia(), 400);
  }

  /** Volume HUD. Real only when backend volume commands exist; else honest label. */
  async changeVolume(delta) {
    if (this.volume === null) this.volume = await getSystemVolume();
    if (this.volume === null) {
      this.showHud(null);
      return;
    }
    const next = Math.max(0, Math.min(100, this.volume + delta));
    const applied = await setSystemVolume(next);
    this.volume = applied === null ? next : applied;
    if (this.hudEnabled) this.showHud(this.volume);
  }

  showHud(level) {
    if (!this.dom.hud) return;
    this.dom.hud.classList.add("show");
    if (level === null) {
      if (this.dom.hudFill) this.dom.hudFill.style.width = "0%";
      if (this.dom.hudLabel) this.dom.hudLabel.textContent = "Volume: command belum ada di backend";
    } else {
      if (this.dom.hudFill) this.dom.hudFill.style.width = `${level}%`;
      if (this.dom.hudLabel) this.dom.hudLabel.textContent = `Volume ${Math.round(level)}%`;
    }
    clearTimeout(this.hudTimer);
    this.hudTimer = setTimeout(() => this.dom.hud.classList.remove("show"), 1600);
  }

  async fetchLrclibLyrics(trackTitle, artistName = "") {
    try {
      const cleanTitle = trackTitle.replace(/\s*[\(\[][^)\]]*(feat\.|ft\.|official|audio|video|lyrics)[\s\S]*?[\)\]]/gi, "").trim();
      const url = `https://lrclib.net/api/search?q=${encodeURIComponent(cleanTitle + " " + artistName)}`;
      const res = await fetch(url);
      if (!res.ok) return;
      const list = await res.json();
      if (!Array.isArray(list) || list.length === 0) return;
      const match = list.find((i) => i.syncedLyrics) || list[0];
      if (match.syncedLyrics) this.syncedLyrics = this.parseLrc(match.syncedLyrics);
      this.plainLyrics = match.plainLyrics || "";
      this.renderLyrics();
      clearInterval(this.lyricTimer);
      // Lyrics only advance while playing; paused/idle costs nothing.
      this.lyricTimer = setInterval(() => { if (this.isPlaying) this.renderLyrics(); }, 1000);
    } catch (e) {
      console.debug("[LRCLIB] lyrics fetch failed:", e);
    }
  }

  parseLrc(lrcText) {
    const parsed = [];
    const re = /\[(\d{2}):(\d{2})\.(\d{2,3})\](.*)/;
    for (const line of lrcText.split("\n")) {
      const m = line.match(re);
      if (m && m[4].trim()) {
        parsed.push({ time: parseInt(m[1], 10) * 60 + parseInt(m[2], 10) + parseInt(m[3].padEnd(3, "0"), 10) / 1000, text: m[4].trim() });
      }
    }
    return parsed;
  }

  renderLyrics() {
    if (!this.dom.lyrics) return;
    if (this.syncedLyrics.length > 0) {
      // Approx position: elapsed since track first seen (SMTC has no position).
      const elapsed = (Date.now() - this.trackSeenAt) / 1000;
      let idx = 0;
      this.syncedLyrics.forEach((l, i) => { if (l.time <= elapsed) idx = i; });
      const windowLines = this.syncedLyrics.slice(Math.max(0, idx - 1), idx + 3);
      this.dom.lyrics.innerHTML = windowLines
        .map((l) => `<div class="lyric-line${l === this.syncedLyrics[idx] ? " active" : ""}">${l.text.replace(/</g, "&lt;")}</div>`)
        .join("");
      this.syncHomeSide();
      if (this.dom.curTime) this.dom.curTime.textContent = this.formatTime(elapsed);
      const last = this.syncedLyrics[this.syncedLyrics.length - 1];
      if (this.dom.durTime && last) this.dom.durTime.textContent = "-" + this.formatTime(Math.max(0, last.time - elapsed));
      if (this.dom.progress && last) this.dom.progress.style.width = `${Math.min(100, (elapsed / last.time) * 100)}%`;
    } else if (this.plainLyrics) {
      this.dom.lyrics.innerHTML = this.plainLyrics.split("\n").slice(0, 4)
        .map((l) => `<div class="lyric-line">${l.replace(/</g, "&lt;")}</div>`).join("");
      this.syncHomeSide();
    }
  }

  /** Right column: lyrics while music plays, week calendar + today otherwise. */
  syncHomeSide(forceCalendar = false) {
    const cal = document.getElementById("home-calendar");
    const hasLyrics = this.syncedLyrics.length > 0 || Boolean(this.plainLyrics);
    const active = this.isPlaying || this.isWindowsMedia;
    const showLyrics = this.lyricsEnabled && !forceCalendar && active && hasLyrics;
    const showNoLyrics = this.lyricsEnabled && !forceCalendar && active && !hasLyrics && Boolean(this.trackKey);
    // No-lyrics keeps the calendar + today lines and adds the note below
    // them; hiding the calendar left the whole right column empty.
    if (cal) cal.style.display = showLyrics ? "none" : "";
    if (this.dom.lyrics) this.dom.lyrics.style.display = showLyrics ? "" : "none";
    if (this.dom.noLyrics) this.dom.noLyrics.style.display = showNoLyrics ? "" : "none";
    if (window.nomadApp) window.nomadApp.refit();
  }

  mockPlaying() {
    this.isWindowsMedia = true;
    this.isPlaying = true;
    this.trackKey = "mock";
    this.trackSeenAt = Date.now() - 42000;
    if (this.dom.title) this.dom.title.textContent = "Mock Song — Judul Panjang Sekali Biar Kepotong Rapi";
    if (this.dom.artist) this.dom.artist.textContent = "Mock Artist";
    const badge = document.getElementById("media-source-badge");
    if (badge) { badge.textContent = "Spotify"; badge.hidden = false; }
    if (this.dom.wave) this.dom.wave.hidden = false;
    this.setPlayIcon(true);
    this.setWavePlaying(true);
    this.syncedLyrics = [
      { time: 40, text: "baris lirik sebelumnya" },
      { time: 42, text: "baris lirik yang lagi jalan" },
      { time: 90, text: "baris berikutnya" },
      { time: 210, text: "akhir lagu" }
    ];
    this.renderLyrics();
  }

  formatTime(seconds) {
    const s = Math.max(0, Math.floor(seconds));
    return `${Math.floor(s / 60)}:${String(s % 60).padStart(2, "0")}`;
  }

  // Kept for app.js compatibility; wave is CSS-driven.
  checkVisualizerLoop() {}
  setExpanded() {}
}
