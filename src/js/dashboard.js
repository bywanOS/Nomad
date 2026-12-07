/**
 * NOMAD - Dashboard Widget (Inspired by Poni 4-Card Horizontal Layout)
 * Weather, 8 Quick Toggles, App Launcher & Day Progress
 */

import { lockWorkstation, openScreenClip, openWindowsSettings, toggleKeepAwake, launchApp } from "./tauri-bridge.js";

const CITY_COORDS = {
  "jakarta": { lat: -6.2088, lon: 106.8456, name: "Jakarta" },
  "depok": { lat: -6.4025, lon: 106.7942, name: "Depok" },
  "bogor": { lat: -6.5971, lon: 106.8060, name: "Bogor" },
  "tangerang": { lat: -6.1783, lon: 106.6319, name: "Tangerang" },
  "bekasi": { lat: -6.2383, lon: 106.9756, name: "Bekasi" },
  "bandung": { lat: -6.9175, lon: 107.6191, name: "Bandung" },
  "surabaya": { lat: -7.2575, lon: 112.7521, name: "Surabaya" },
  "yogyakarta": { lat: -7.7956, lon: 110.3695, name: "Yogyakarta" },
  "medan": { lat: 3.5952, lon: 98.6722, name: "Medan" },
  "makassar": { lat: -5.1477, lon: 119.4327, name: "Makassar" },
  "denpasar": { lat: -8.6705, lon: 115.2126, name: "Denpasar" },
  "semarang": { lat: -6.9667, lon: 110.4167, name: "Semarang" },
  "palembang": { lat: -2.9761, lon: 104.7754, name: "Palembang" },
  "batam": { lat: 1.0456, lon: 104.0305, name: "Batam" }
};

export class DashboardWidget {
  constructor(options = {}) {
    this.city = options.city || localStorage.getItem("nomad_prayer_city") || "Depok";
    this.isKeepAwake = false;
    this._weatherRetry = null;
    this._dayProgressEnabled = true;

    this.dom = {
      weatherCity: document.getElementById("dash-weather-city"),
      weatherTemp: document.getElementById("dash-weather-temp"),
      weatherDesc: document.getElementById("dash-weather-desc"),
      weatherIcon: document.getElementById("dash-weather-icon"),
      weatherDetails: document.getElementById("dash-weather-details"),
      pillWeatherText: document.getElementById("pill-weather-text"),
      pillWeatherWrap: document.getElementById("pill-weather-wrap"),
      dayProgressFill: document.getElementById("day-progress-fill"),
      dayProgressPercent: document.getElementById("dash-day-percent"),
      dayProgressUntil: document.getElementById("dash-day-until"),
      btnKeepAwake: document.getElementById("btn-dash-awake"),
      btnHeaderAwake: document.getElementById("btn-header-awake"),
      btnLockPc: document.getElementById("btn-dash-lock"),
      btnScreenClip: document.getElementById("btn-dash-clip"),
      btnSettings: document.getElementById("btn-dash-settings"),
      toggleStatus: document.getElementById("dash-toggle-status"),
      dayExtra: document.getElementById("dash-day-extra")
    };

    this.init();
  }

  init() {
    this.setupQuickControls();
    this.setupAppLaunchers();
    this.fetchWeather();
    this.updateDayProgress();
    setInterval(() => this.updateDayProgress(), 60000);
    // Weather cache is 30 min; actually refresh when it expires.
    setInterval(() => this.fetchWeather(), 30 * 60 * 1000);
  }

  setDayProgressEnabled(enabled) {
    this._dayProgressEnabled = Boolean(enabled);
    if (this._dayProgressEnabled) this.updateDayProgress();
  }

  setCity(cityName) {
    if (!cityName || cityName === this.city) return;
    this.city = cityName;
    this.fetchWeather();
  }

  setupQuickControls() {
    const handleAwakeToggle = async () => {
      this.isKeepAwake = !this.isKeepAwake;
      await toggleKeepAwake(this.isKeepAwake);
      if (this.dom.btnKeepAwake) {
        this.dom.btnKeepAwake.classList.toggle("active", this.isKeepAwake);
      }
      if (this.dom.btnHeaderAwake) {
        this.dom.btnHeaderAwake.classList.toggle("active", this.isKeepAwake);
      }
      if (this.dom.toggleStatus) {
        this.dom.toggleStatus.textContent = this.isKeepAwake
          ? "Awake nyala · PC nggak tidur."
          : "Semua siap dipakai.";
      }
      // Quiet toggle, NO TOAST!
    };

    if (this.dom.btnKeepAwake) {
      this.dom.btnKeepAwake.addEventListener("click", handleAwakeToggle);
    }
    if (this.dom.btnHeaderAwake) {
      this.dom.btnHeaderAwake.addEventListener("click", handleAwakeToggle);
    }

    if (this.dom.btnLockPc) {
      this.dom.btnLockPc.addEventListener("click", () => {
        lockWorkstation();
      });
    }

    if (this.dom.btnScreenClip) {
      this.dom.btnScreenClip.addEventListener("click", () => {
        openScreenClip();
      });
    }

    if (this.dom.btnSettings) {
      this.dom.btnSettings.addEventListener("click", () => {
        openWindowsSettings();
      });
    }

  }

  setupAppLaunchers() {
    document.querySelectorAll(".app-launch-btn").forEach((btn) => {
      btn.addEventListener("click", () => {
        const app = btn.dataset.app;
        if (app) launchApp(app);
      });
    });
  }

  updateDayProgress() {
    if (!this._dayProgressEnabled) return;
    const now = new Date();
    const startOfDay = new Date(now.getFullYear(), now.getMonth(), now.getDate()).getTime();
    const elapsed = now.getTime() - startOfDay;
    const pct = Math.min(100, Math.max(0, Math.round((elapsed / (24 * 60 * 60 * 1000)) * 100)));

    if (this.dom.dayProgressFill) {
      this.dom.dayProgressFill.style.width = `${pct}%`;
    }
    if (this.dom.dayProgressPercent) {
      this.dom.dayProgressPercent.textContent = `${pct}%`;
    }

    // Bedtime calculation (target 23:00)
    const bedtime = new Date(now.getFullYear(), now.getMonth(), now.getDate(), 23, 0, 0);
    let diffMs = bedtime.getTime() - now.getTime();
    if (diffMs < 0) {
      diffMs += 24 * 3600 * 1000;
    }
    const diffHours = Math.floor(diffMs / (3600 * 1000));
    const diffMins = Math.floor((diffMs % (3600 * 1000)) / (60 * 1000));

    if (this.dom.dayExtra) {
      const dayOfYear = Math.floor((now - new Date(now.getFullYear(), 0, 0)) / 86400000);
      const daysInYear = (now.getFullYear() % 4 === 0 && now.getFullYear() % 100 !== 0) || now.getFullYear() % 400 === 0 ? 366 : 365;
      this.dom.dayExtra.textContent = `Hari ke-${dayOfYear} · sisa ${daysInYear - dayOfYear} hari`;
    }

    if (this.dom.dayProgressUntil) {
      this.dom.dayProgressUntil.textContent = `${diffHours}j ${diffMins}m lagi · tidur 23.00`;
    }
  }

  async fetchWeather(force = false) {
    const key = this.city.toLowerCase().trim();
    const coords = CITY_COORDS[key] || CITY_COORDS["jakarta"];
    const cacheKey = `nomad_weather_${key}`;
    let stale = null;
    try {
      const cached = JSON.parse(localStorage.getItem(cacheKey) || "null");
      if (cached && typeof cached.temp === "number") {
        stale = cached;
        const sameDay = new Date(cached.at).toDateString() === new Date().toDateString();
        if (!force && sameDay && Date.now() - cached.at < 30 * 60 * 1000) {
          this.applyWeather(coords, cached.temp, cached.code, cached.maxTemp, cached.minTemp);
          return;
        }
      }
    } catch (e) {}

    try {
      const url = `https://api.open-meteo.com/v1/forecast?latitude=${coords.lat}&longitude=${coords.lon}&current=temperature_2m,relative_humidity_2m,weather_code,wind_speed_10m&daily=temperature_2m_max,temperature_2m_min&timezone=auto`;
      const controller = new AbortController();
      const timeout = setTimeout(() => controller.abort(), 12000);
      let res;
      try {
        res = await fetch(url, { signal: controller.signal });
      } finally {
        clearTimeout(timeout);
      }
      if (!res.ok) throw new Error(`Open-Meteo HTTP ${res.status}`);
      const data = await res.json();
      const current = data.current;
      if (!current || typeof current.temperature_2m !== "number") throw new Error("Cuaca kosong");
      const temp = Math.round(current.temperature_2m);
      const code = current.weather_code;
      const rawMax = data.daily && data.daily.temperature_2m_max && data.daily.temperature_2m_max[0];
      const rawMin = data.daily && data.daily.temperature_2m_min && data.daily.temperature_2m_min[0];
      // H/L only from the API — never invented from the current temp.
      const maxTemp = typeof rawMax === "number" ? Math.round(rawMax) : null;
      const minTemp = typeof rawMin === "number" ? Math.round(rawMin) : null;
      try {
        localStorage.setItem(cacheKey, JSON.stringify({ at: Date.now(), temp, code, maxTemp, minTemp }));
      } catch (e) {}
      this.applyWeather(coords, temp, code, maxTemp, minTemp);
    } catch (e) {
      console.warn("[DashboardWidget] Weather fetch failed:", e);
      if (stale) {
        this.applyWeather(coords, stale.temp, stale.code, stale.maxTemp, stale.minTemp);
        if (this.dom.weatherDesc) {
          this.dom.weatherDesc.textContent += " · data terakhir";
        }
      } else {
        if (this.dom.weatherCity) this.dom.weatherCity.textContent = coords.name.toUpperCase();
        if (this.dom.weatherTemp) this.dom.weatherTemp.textContent = "--°";
        if (this.dom.weatherDesc) this.dom.weatherDesc.textContent = "Cuaca belum termuat — dicoba lagi…";
        if (this.dom.weatherDetails) this.dom.weatherDetails.textContent = "H — • L —";
      }
      clearTimeout(this._weatherRetry);
      this._weatherRetry = setTimeout(() => this.fetchWeather(true), 60000);
    }
  }

  applyWeather(coords, temp, code, maxTemp, minTemp) {
    const info = this.interpretWeatherCode(code);
    if (this.dom.weatherCity) this.dom.weatherCity.textContent = coords.name.toUpperCase();
    if (this.dom.weatherTemp) this.dom.weatherTemp.textContent = `${temp}°`;
    if (this.dom.weatherDesc) this.dom.weatherDesc.textContent = info.text;
    if (this.dom.weatherDetails) {
      this.dom.weatherDetails.textContent =
        `H ${typeof maxTemp === "number" ? maxTemp + "°" : "—"} • L ${typeof minTemp === "number" ? minTemp + "°" : "—"}`;
    }
    if (this.dom.pillWeatherText) this.dom.pillWeatherText.textContent = `${temp}°C`;
  }

  interpretWeatherCode(code) {
    if (code === 0) return { icon: "☀️", text: "Cerah" };
    if (code >= 1 && code <= 3) return { icon: "⛅", text: "Cerah Berawan" };
    if (code >= 45 && code <= 48) return { icon: "🌫️", text: "Berkabut" };
    if (code >= 51 && code <= 67) return { icon: "🌧️", text: "Hujan Ringan" };
    if (code >= 71 && code <= 77) return { icon: "🌨️", text: "Salju / Dingin" };
    if (code >= 80 && code <= 82) return { icon: "🌦️", text: "Hujan Deras" };
    if (code >= 95 && code <= 99) return { icon: "⛈️", text: "Badai Petir" };
    return { icon: "⛅", text: "Berawan" };
  }
}
