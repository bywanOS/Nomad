/**
 * Pomodoro Timer Widget with SVG circular dial, audio chime & closed notch sync
 */

export class PomodoroTimer {
  constructor(options = {}) {
    this.onTick = options.onTick || (() => {});
    this.onComplete = options.onComplete || (() => {});

    this.modes = {
      focus: { name: "Focus", duration: 25 * 60 },
      shortBreak: { name: "Short Break", duration: 5 * 60 },
      longBreak: { name: "Long Break", duration: 15 * 60 }
    };

    this.currentMode = "focus";
    this.totalDuration = this.modes.focus.duration;
    this.timeLeft = this.totalDuration;
    this.isRunning = false;
    this.timerInterval = null;
    this.cycleCount = 1;
    this.maxCycles = 4;

    this.circumference = 2 * Math.PI * 34; // r=34 ring in Health page

    this.dom = {
      countdown: document.getElementById("pomo-countdown"),
      label: document.getElementById("pomo-label"),
      progressCircle: document.getElementById("pomo-circle-progress"),
      btnToggle: document.getElementById("btn-pomo-toggle"),
      btnIcon: document.getElementById("pomo-btn-icon"),
      btnText: document.getElementById("pomo-btn-text"),
      btnReset: document.getElementById("btn-pomo-reset"),
      btnSkip: document.getElementById("btn-pomo-skip"),
      modeBtns: document.querySelectorAll(".pomo-mode-btn"),
      cycleText: document.getElementById("pomo-cycle-text"),
      dots: [
        document.getElementById("dot-1"),
        document.getElementById("dot-2"),
        document.getElementById("dot-3"),
        document.getElementById("dot-4")
      ],
      pillPomoWrap: document.getElementById("pill-pomo-wrap"),
      pillPomoTime: document.getElementById("pill-pomo-time")
    };

    this.init();
  }

  init() {
    this.setupEventListeners();
    this.updateDisplay();
  }

  setupEventListeners() {
    if (this.dom.btnToggle) this.dom.btnToggle.addEventListener("click", () => this.toggle());
    if (this.dom.btnReset) this.dom.btnReset.addEventListener("click", () => this.reset());
    if (this.dom.btnSkip) this.dom.btnSkip.addEventListener("click", () => this.skip());

    this.dom.modeBtns.forEach((btn) => {
      btn.addEventListener("click", (e) => {
        const mode = e.currentTarget.dataset.mode;
        this.switchMode(mode);
      });
    });
  }

  setDurations(focusMin, breakMin) {
    this.modes.focus.duration = (Number(focusMin) || 25) * 60;
    this.modes.shortBreak.duration = (Number(breakMin) || 5) * 60;
    if (!this.isRunning) {
      this.totalDuration = this.modes[this.currentMode].duration;
      this.timeLeft = this.totalDuration;
      this.updateDisplay();
    }
  }

  switchMode(modeKey) {
    if (!this.modes[modeKey]) return;
    this.currentMode = modeKey;
    this.totalDuration = this.modes[modeKey].duration;
    this.timeLeft = this.totalDuration;
    this.pause();

    this.dom.modeBtns.forEach((b) => {
      b.classList.toggle("active", b.dataset.mode === modeKey);
    });

    this.updateDisplay();
  }

  toggle() {
    if (this.isRunning) {
      this.pause();
    } else {
      this.start();
    }
  }

  start() {
    this.isRunning = true;
    if (this.dom.btnText) this.dom.btnText.textContent = "Pause";
    if (this.dom.btnIcon) this.dom.btnIcon.innerHTML = `<rect x="6" y="4" width="4" height="16"/><rect x="14" y="4" width="4" height="16"/>`;
    if (this.dom.label) this.dom.label.textContent = `${this.modes[this.currentMode].name} in progress`;

    if (this.dom.pillPomoWrap) this.dom.pillPomoWrap.classList.add("active");

    clearInterval(this.timerInterval);
    this.timerInterval = setInterval(() => {
      if (this.timeLeft > 0) {
        this.timeLeft--;
        this.updateDisplay();
        this.onTick(this.timeLeft, this.totalDuration);
      } else {
        this.completeSession();
      }
    }, 1000);
  }

  pause() {
    this.isRunning = false;
    if (this.dom.btnText) this.dom.btnText.textContent = "Resume";
    if (this.dom.btnIcon) this.dom.btnIcon.innerHTML = `<polygon points="5 3 19 12 5 21 5 3"/>`;
    if (this.dom.label) this.dom.label.textContent = `${this.modes[this.currentMode].name} paused`;

    clearInterval(this.timerInterval);
    this.onTick(this.timeLeft, this.totalDuration);
  }

  reset() {
    this.pause();
    this.timeLeft = this.totalDuration;
    if (this.dom.btnText) this.dom.btnText.textContent = "Start " + this.modes[this.currentMode].name;
    if (this.dom.label) this.dom.label.textContent = "Ready to " + this.modes[this.currentMode].name;
    if (this.dom.pillPomoWrap) this.dom.pillPomoWrap.classList.remove("active");
    this.updateDisplay();
  }

  skip() {
    this.pause();
    if (this.currentMode === "focus") {
      if (this.cycleCount % this.maxCycles === 0) {
        this.switchMode("longBreak");
      } else {
        this.switchMode("shortBreak");
      }
    } else {
      this.cycleCount = (this.cycleCount % this.maxCycles) + 1;
      this.switchMode("focus");
    }
    this.updateCyclesUI();
  }

  completeSession() {
    this.pause();
    this.playChime();

    if (this.currentMode === "focus") {
      if (this.cycleCount % this.maxCycles === 0) {
        this.switchMode("longBreak");
      } else {
        this.switchMode("shortBreak");
      }
    } else {
      this.cycleCount = (this.cycleCount % this.maxCycles) + 1;
      this.switchMode("focus");
    }

    this.updateCyclesUI();
    this.onComplete(this.currentMode);
  }

  updateDisplay() {
    const formatted = this.formatTime(this.timeLeft);
    if (this.dom.countdown) this.dom.countdown.textContent = formatted;
    if (this.dom.pillPomoTime) this.dom.pillPomoTime.textContent = formatted;

    // Update circular SVG offset
    const progress = (this.totalDuration - this.timeLeft) / this.totalDuration;
    const offset = this.circumference * (1 - progress);
    if (this.dom.progressCircle) this.dom.progressCircle.style.strokeDashoffset = offset;
  }

  updateCyclesUI() {
    if (this.dom.cycleText) this.dom.cycleText.textContent = `(${this.cycleCount} of ${this.maxCycles})`;
    this.dom.dots.forEach((dot, index) => {
      if (dot) {
        dot.classList.toggle("filled", index < this.cycleCount);
      }
    });
  }

  formatTime(totalSec) {
    const m = Math.floor(totalSec / 60);
    const s = totalSec % 60;
    return `${m < 10 ? "0" : ""}${m}:${s < 10 ? "0" : ""}${s}`;
  }

  // Play pleasant chime alert via Web Audio
  playChime() {
    try {
      const AudioCtx = window.AudioContext || window.webkitAudioContext;
      const ctx = new AudioCtx();
      const frequencies = [523.25, 659.25, 783.99, 1046.50]; // C5, E5, G5, C6 arpeggio

      frequencies.forEach((freq, idx) => {
        const osc = ctx.createOscillator();
        const gain = ctx.createGain();
        osc.type = "sine";
        osc.frequency.setValueAtTime(freq, ctx.currentTime + idx * 0.12);

        gain.gain.setValueAtTime(0, ctx.currentTime + idx * 0.12);
        gain.gain.linearRampToValueAtTime(0.15, ctx.currentTime + idx * 0.12 + 0.05);
        gain.gain.exponentialRampToValueAtTime(0.0001, ctx.currentTime + idx * 0.12 + 0.8);

        osc.connect(gain);
        gain.connect(ctx.destination);

        osc.start(ctx.currentTime + idx * 0.12);
        osc.stop(ctx.currentTime + idx * 0.12 + 0.9);
      });
    } catch (e) {
      // Audio fallback
    }
  }
}
