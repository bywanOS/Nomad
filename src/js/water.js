/**
 * Water Tracker & Smart Hydration Reminder Module (Inspired by Nusa v1.0.0)
 * Persists intake locally and alerts user when it's time to drink or refill.
 */

export class WaterTracker {
  constructor(options = {}) {
    this.onUpdate = options.onUpdate || (() => {});
    this.storageKey = "nomad_water_tracker";

    this.state = this.loadState();
    this.initTimer();
  }

  loadState() {
    const today = new Date().toISOString().slice(0, 10);
    try {
      const raw = localStorage.getItem(this.storageKey);
      if (raw) {
        const parsed = JSON.parse(raw);
        if (parsed.date === today) {
          return parsed;
        }
      }
    } catch (e) {}

    return {
      date: today,
      goal: 2000,        // 2000 mL default
      taken: 0,          // current intake in mL
      bottleSize: 500,   // standard 500 mL bottle
      refillCount: 0,
      lastDrinkTime: Date.now(),
      reminderMinutes: 45
    };
  }

  saveState() {
    try {
      localStorage.setItem(this.storageKey, JSON.stringify(this.state));
    } catch (e) {}
    this.onUpdate(this.state);
  }

  drink(amount = 250) {
    this.state.taken = Math.min(this.state.goal * 2, this.state.taken + amount);
    this.state.lastDrinkTime = Date.now();
    this.saveState();
    return this.state;
  }

  refill() {
    this.state.refillCount += 1;
    this.drink(this.state.bottleSize);
  }

  setReminder(minutes) {
    this.state.reminderMinutes = Number(minutes) || 45;
    this.saveState();
  }

  setGoal(goalMl) {
    this.state.goal = goalMl;
    this.saveState();
  }

  reset() {
    this.state.taken = 0;
    this.state.refillCount = 0;
    this.state.lastDrinkTime = Date.now();
    this.saveState();
  }

  getPercent() {
    return Math.min(100, Math.round((this.state.taken / this.state.goal) * 100));
  }

  initTimer() {
    setInterval(() => {
      const elapsedMins = (Date.now() - this.state.lastDrinkTime) / (1000 * 60);
      if (elapsedMins >= this.state.reminderMinutes && this.getPercent() < 100) {
        this.triggerNotification();
      }
    }, 60000); // Check every minute
  }

  triggerNotification() {
    if ("Notification" in window && Notification.permission === "granted") {
      new Notification("Nomad — Minum dulu, Mr Wan", {
        body: "Jangan lupa minum air agar tetap fokus.",
        icon: "/favicon.ico"
      });
    }
  }
}
