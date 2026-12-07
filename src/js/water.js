/**
 * Water Tracker & Smart Hydration Reminder.
 * Local calendar day (not UTC), settings survive the day rollover,
 * reminder fires at most once per interval (no per-minute spam).
 */

export function localDateKey(d = new Date()) {
  return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`;
}

export class WaterTracker {
  constructor(options = {}) {
    this.onUpdate = options.onUpdate || (() => {});
    this.showToast = options.showToast || (() => {});
    this.storageKey = "nomad_water_tracker";
    this.state = this.loadState();
    this._permissionAsked = false;
    this.initTimer();
  }

  loadState() {
    const today = localDateKey();
    let saved = null;
    try {
      const raw = localStorage.getItem(this.storageKey);
      if (raw) saved = JSON.parse(raw);
    } catch (e) {}
    const base = {
      date: today,
      goal: 2000,
      taken: 0,
      bottleSize: 500,
      refillCount: 0,
      lastDrinkTime: Date.now(),
      lastReminderAt: 0,
      reminderMinutes: 45
    };
    if (!saved) return base;
    if (saved.date === today) return { ...base, ...saved };
    // New local day: intake resets, user settings carry over.
    return {
      ...base,
      goal: saved.goal || base.goal,
      bottleSize: saved.bottleSize || base.bottleSize,
      reminderMinutes: saved.reminderMinutes || base.reminderMinutes
    };
  }

  /** Called on day rollover (app clock) and from the minute timer. */
  checkDay() {
    if (this.state.date === localDateKey()) return false;
    this.state = {
      ...this.state,
      date: localDateKey(),
      taken: 0,
      refillCount: 0,
      lastDrinkTime: Date.now(),
      lastReminderAt: 0
    };
    this.saveState();
    return true;
  }

  saveState() {
    try {
      localStorage.setItem(this.storageKey, JSON.stringify(this.state));
    } catch (e) {}
    this.onUpdate(this.state);
  }

  drink(amount = 250) {
    this.checkDay();
    this.state.taken = Math.min(this.state.goal * 2, this.state.taken + amount);
    this.state.lastDrinkTime = Date.now();
    this.state.lastReminderAt = 0;
    this.saveState();
    return this.state;
  }

  refill() {
    this.checkDay();
    this.state.refillCount += 1;
    this.drink(this.state.bottleSize);
  }

  setReminder(minutes, requestPermission = false) {
    const next = Number(minutes) || 45;
    if (next !== this.state.reminderMinutes) {
      this.state.reminderMinutes = next;
      this.saveState();
    }
    if (requestPermission) this.requestNotificationPermission();
  }

  setGoal(goalMl) {
    const next = Number(goalMl) || 2000;
    if (next === this.state.goal) return;
    this.state.goal = next;
    this.saveState();
  }

  setBottleSize(ml) {
    const next = Number(ml) || 500;
    if (next === this.state.bottleSize) return;
    this.state.bottleSize = next;
    this.saveState();
  }

  reset() {
    this.state.taken = 0;
    this.state.refillCount = 0;
    this.state.lastDrinkTime = Date.now();
    this.state.lastReminderAt = 0;
    this.saveState();
  }

  getPercent() {
    return Math.min(100, Math.round((this.state.taken / this.state.goal) * 100));
  }

  requestNotificationPermission() {
    if (this._permissionAsked) return;
    if (!("Notification" in window) || Notification.permission !== "default") return;
    this._permissionAsked = true;
    try {
      const p = Notification.requestPermission();
      if (p && p.catch) p.catch(() => {});
    } catch (e) {}
  }

  initTimer() {
    setInterval(() => {
      this.checkDay();
      const intervalMs = this.state.reminderMinutes * 60000;
      const sinceDrink = Date.now() - this.state.lastDrinkTime;
      const sinceReminder = Date.now() - (this.state.lastReminderAt || 0);
      if (sinceDrink >= intervalMs && sinceReminder >= intervalMs && this.getPercent() < 100) {
        this.state.lastReminderAt = Date.now();
        this.saveState();
        this.triggerNotification();
      }
    }, 60000);
  }

  triggerNotification() {
    if ("Notification" in window && Notification.permission === "granted") {
      try {
        new Notification("Nomad — Minum dulu, Mr Wan", {
          body: "Jangan lupa minum air agar tetap fokus."
        });
        return;
      } catch (e) {}
    }
    // No permission / no Notification API in the WebView: toast instead,
    // still at most once per interval thanks to lastReminderAt.
    this.showToast("Minum dulu, Mr Wan. Udah lama belum minum.");
  }
}
