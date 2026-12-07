/**
 * NOMAD - Home media (Windows SMTC via Tauri bridge) + LRCLIB lyrics.
 * No synth/demo tracks. Wave bars are a playing indicator (not audio-reactive:
 * SMTC gives no PCM/thumbnail/position, so the cover stays neutral with a
 * source badge and lyric sync is approximated from when the track was seen).
 * Volume HUD: real level only if backend exposes get_volume/set_volume.
 */

import { getMediaSession, mediaPlayPause, mediaNext, mediaPrev, mediaSeek, isTauri, getSystemVolume, setSystemVolume } from "./tauri-bridge.js";

export class MediaPlayer {
  constructor(options = {}) {
    this.onStateChange = options.onStateChange || (() => {});
    this.showToast = options.showToast || (() => {});
    this.onHudChange = options.onHudChange || (() => {});
    this.isWindowsMedia = false;
    this.systemSession = null;
    this.mediaPollTimer = null;
    this.isPlaying = false;
    this.trackKey = "";
    this.trackSeenAt = 0;
    // Position model: backend position when SMTC gives one, else
    // accumulated playing time since the track was first seen.
    this.positionBase = 0;
    this.playingSince = 0;
    this.durationSec = 0;
    this.canSeek = false;
    this.progressTimer = null;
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
    const scrub = document.getElementById("media-progress-container");
    if (scrub) {
      scrub.addEventListener("click", (e) => {
        const rect = scrub.getBoundingClientRect();
        if (!rect.width) return;
        this.seekToRatio(Math.max(0, Math.min(1, (e.clientX - rect.left) / rect.width)));
      });
    }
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
    if (!this.hudEnabled && this.dom.hud) {
      this.dom.hud.classList.remove("show");
      clearTimeout(this.hudTimer);
      this.onHudChange(false);
    }
    this.syncHomeSide(!this.isPlaying);
  }

  setWavePlaying(playing) {
    [this.dom.wave, this.dom.idleWave].forEach((el) => {
      if (el) el.classList.toggle("playing", Boolean(playing));
    });
  }


  renderEmpty() {
    this.isPlaying = false;
    if (this.dom.title) this.dom.title.textContent = "Tidak ada media aktif";
    if (this.dom.artist) this.dom.artist.textContent = "Putar musik di Spotify / YouTube / browser";
    if (this.dom.curTime) this.dom.curTime.textContent = "0:00";
    if (this.dom.durTime) this.dom.durTime.textContent = "--:--";
    if (this.dom.progress) this.dom.progress.style.width = "0%";
    this.setPlayIcon(false);
    this.setWavePlaying(false);
    if (this.dom.pillMusic) this.dom.pillMusic.classList.remove("active");
    if (this.dom.wave) this.dom.wave.hidden = true;
    this.positionBase = 0; this.playingSince = 0; this.durationSec = 0; this.canSeek = false;
    this.stopProgressTimer();
    this.renderProgress();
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
        const backendPos = typeof session.position_sec === "number" && session.position_sec > 0
          ? session.position_sec : null;
        if (key !== this.trackKey) {
          this.trackKey = key;
          this.trackSeenAt = Date.now();
          this.positionBase = backendPos || 0;
          this.playingSince = this.isPlaying ? Date.now() : 0;
          this.syncedLyrics = [];
          this.plainLyrics = "";
          this.fetchLrclibLyrics(session.title, session.artist || "");
        } else if (backendPos !== null && Math.abs(backendPos - this.currentPosition()) > 2.5) {
          // Backend position wins when it disagrees (seek elsewhere,
          // track restarted, our estimate drifted).
          this.positionBase = backendPos;
          this.playingSince = this.isPlaying ? Date.now() : 0;
        } else if (this.isPlaying && !this.playingSince) {
          this.playingSince = Date.now();
        } else if (!this.isPlaying && this.playingSince) {
          this.positionBase = this.currentPosition();
          this.playingSince = 0;
        }
        this.durationSec = typeof session.duration_sec === "number" ? session.duration_sec : 0;
        this.canSeek = Boolean(session.can_seek) && this.durationSec > 0;
        const scrubEl = document.getElementById("media-progress-container");
        if (scrubEl) {
          scrubEl.style.cursor = this.canSeek ? "pointer" : "default";
          scrubEl.title = this.canSeek ? "Klik buat lompat ke posisi ini" : "";
        }
        this.renderProgress();
        if (this.isPlaying) this.startProgressTimer(); else this.stopProgressTimer();
        if (this.dom.title) { this.dom.title.textContent = session.title; this.dom.title.title = session.title; }
        if (this.dom.artist) {
          const app = session.source_app ? session.source_app.split("!")[0].split(".exe")[0] : "";
          this.dom.artist.textContent = [session.artist, session.album, app].filter(Boolean).join(" • ") || "Windows Media";
          this.dom.artist.title = this.dom.artist.textContent;
        }
        const badge = document.getElementById("media-source-badge");
        if (badge) {
          const app = session.source_app ? session.source_app.split("!")[0].split(".exe")[0] : "";
          badge.textContent = app;
          badge.title = app ? `Sumber: ${app}` : "";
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

  noSessionFeedback() {
    this.showToast(isTauri()
      ? "Belum ada media aktif, Mr Wan. Putar dulu di Spotify / YouTube / browser."
      : "Media cuma jalan di app Nomad Windows, Mr Wan.");
  }

  async togglePlay() {
    if (!isTauri() || !this.isWindowsMedia) { this.noSessionFeedback(); return; }
    const ok = await mediaPlayPause();
    if (ok === false) this.noSessionFeedback();
    setTimeout(() => this.pollSystemMedia(), 300);
  }

  async nextTrack() {
    if (!isTauri() || !this.isWindowsMedia) { this.noSessionFeedback(); return; }
    await mediaNext();
    setTimeout(() => this.pollSystemMedia(), 400);
  }

  async prevTrack() {
    if (!isTauri() || !this.isWindowsMedia) { this.noSessionFeedback(); return; }
    await mediaPrev();
    setTimeout(() => this.pollSystemMedia(), 400);
  }

  currentPosition() {
    const extra = this.playingSince ? (Date.now() - this.playingSince) / 1000 : 0;
    const pos = this.positionBase + extra;
    return this.durationSec > 0 ? Math.min(pos, this.durationSec) : pos;
  }

  effectiveDuration() {
    if (this.durationSec > 0) return this.durationSec;
    if (this.syncedLyrics.length) return this.syncedLyrics[this.syncedLyrics.length - 1].time;
    return 0;
  }

  renderProgress() {
    const pos = this.currentPosition();
    const dur = this.effectiveDuration();
    if (this.dom.curTime) this.dom.curTime.textContent = this.formatTime(pos);
    if (this.dom.durTime) {
      this.dom.durTime.textContent = dur > 0 ? "-" + this.formatTime(Math.max(0, dur - pos)) : "--:--";
    }
    if (this.dom.progress) {
      this.dom.progress.style.width = dur > 0 ? `${Math.min(100, (pos / dur) * 100)}%` : "0%";
    }
  }

  startProgressTimer() {
    if (this.progressTimer) return;
    this.progressTimer = setInterval(() => {
      this.renderProgress();
      if (this.syncedLyrics.length) this.renderLyrics();
    }, 500);
  }

  stopProgressTimer() {
    clearInterval(this.progressTimer);
    this.progressTimer = null;
    this.renderProgress();
  }

  async seekToRatio(ratio) {
    const dur = this.effectiveDuration();
    if (!this.isWindowsMedia || dur <= 0) {
      this.showToast("Belum ada lagu yang bisa di-seek, Mr Wan.");
      return;
    }
    if (!this.canSeek) {
      this.showToast("App musiknya nggak ngasih izin seek, Mr Wan.");
      return;
    }
    const target = ratio * dur;
    const ok = await mediaSeek(target);
    if (ok) {
      this.positionBase = target;
      this.playingSince = this.isPlaying ? Date.now() : 0;
      this.renderProgress();
      if (this.syncedLyrics.length) this.renderLyrics();
      setTimeout(() => this.pollSystemMedia(), 400);
    } else {
      this.showToast("Seek gagal, Mr Wan. Coba lagi sebentar lagi.");
    }
  }

  /** Volume HUD. Real only when backend volume commands exist; else honest label. */
  async changeVolume(delta) {
    if (this.volume === null) this.volume = await getSystemVolume();
    if (this.volume === null) {
      if (this.hudEnabled) this.showHud(null);
      else this.showToast("Volume sistem belum bisa diatur dari Nomad, Mr Wan.");
      return;
    }
    const next = Math.max(0, Math.min(100, this.volume + delta));
    const applied = await setSystemVolume(next);
    if (applied === null) {
      if (this.hudEnabled) this.showHud(null);
      else this.showToast("Volume sistem belum bisa diatur dari Nomad, Mr Wan.");
      return;
    }
    this.volume = applied;
    if (this.hudEnabled) this.showHud(this.volume);
  }

  showHud(level) {
    if (!this.dom.hud || !this.hudEnabled) return;
    this.dom.hud.classList.add("show");
    this.onHudChange(true);
    if (level === null) {
      if (this.dom.hudFill) this.dom.hudFill.style.width = "0%";
      if (this.dom.hudLabel) this.dom.hudLabel.textContent = "Volume belum terbaca";
    } else {
      if (this.dom.hudFill) this.dom.hudFill.style.width = `${level}%`;
      if (this.dom.hudLabel) this.dom.hudLabel.textContent = `Volume ${Math.round(level)}%`;
    }
    clearTimeout(this.hudTimer);
    this.hudTimer = setTimeout(() => {
      this.dom.hud.classList.remove("show");
      this.onHudChange(false);
    }, 1600);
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
      const elapsed = this.currentPosition();
      let idx = 0;
      this.syncedLyrics.forEach((l, i) => { if (l.time <= elapsed) idx = i; });
      const windowLines = this.syncedLyrics.slice(Math.max(0, idx - 1), idx + 3);
      this.dom.lyrics.innerHTML = windowLines
        .map((l) => `<div class="lyric-line${l === this.syncedLyrics[idx] ? " active" : ""}">${l.text.replace(/</g, "&lt;")}</div>`)
        .join("");
      this.syncHomeSide();
      this.renderProgress();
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
    this.positionBase = 42;
    this.playingSince = Date.now();
    this.durationSec = 210;
    this.canSeek = false;
    this.renderProgress();
    this.startProgressTimer();
    if (this.dom.title) { this.dom.title.textContent = "Mock Song — Judul Panjang Sekali Biar Kepotong Rapi"; this.dom.title.title = this.dom.title.textContent; }
    if (this.dom.artist) this.dom.artist.textContent = "Mock Artist • Spotify";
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
