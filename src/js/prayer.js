/**
 * NOMAD - Islamic page: Kemenag schedule via api.myquran.com, countdown,
 * Hijri date (Intl islamic calendar), qibla bearing computed from city
 * coordinates, rotating daily verse (static list).
 */

export const CITY_COORDS = {
  jakarta: { lat: -6.2088, lon: 106.8456, name: "Jakarta" },
  depok: { lat: -6.4025, lon: 106.7942, name: "Depok" },
  bogor: { lat: -6.5971, lon: 106.806, name: "Bogor" },
  tangerang: { lat: -6.1783, lon: 106.6319, name: "Tangerang" },
  bekasi: { lat: -6.2383, lon: 106.9756, name: "Bekasi" },
  bandung: { lat: -6.9175, lon: 107.6191, name: "Bandung" },
  surabaya: { lat: -7.2575, lon: 112.7521, name: "Surabaya" },
  yogyakarta: { lat: -7.7956, lon: 110.3695, name: "Yogyakarta" },
  medan: { lat: 3.5952, lon: 98.6722, name: "Medan" },
  makassar: { lat: -5.1477, lon: 119.4327, name: "Makassar", tz: "Asia/Makassar" },
  denpasar: { lat: -8.6705, lon: 115.2126, name: "Denpasar", tz: "Asia/Makassar" },
  semarang: { lat: -6.9667, lon: 110.4167, name: "Semarang" },
  palembang: { lat: -2.9761, lon: 104.7754, name: "Palembang" },
  batam: { lat: 1.0456, lon: 104.0305, name: "Batam" }
};

const VERSES = [
  { text: "Sesungguhnya bersama kesulitan ada kemudahan.", ref: "QS. Al-Insyirah: 6" },
  { text: "Allah tidak membebani seseorang melainkan sesuai kesanggupannya.", ref: "QS. Al-Baqarah: 286" },
  { text: "Maka ingatlah kepada-Ku, Aku pun akan ingat kepadamu.", ref: "QS. Al-Baqarah: 152" },
  { text: "Dan Dia bersamamu di mana pun kamu berada.", ref: "QS. Al-Hadid: 4" },
  { text: "Cukuplah Allah menjadi penolong kami dan Dia sebaik-baik pelindung.", ref: "QS. Ali 'Imran: 173" },
  { text: "Sesungguhnya Allah beserta orang-orang yang sabar.", ref: "QS. Al-Baqarah: 153" },
  { text: "Barang siapa bertakwa kepada Allah, Dia akan membukakan jalan keluar baginya.", ref: "QS. At-Talaq: 2" }
];

/** Qibla bearing (deg from north) from lat/lon to Kaaba (21.4225, 39.8262). */
export function qiblaBearing(lat, lon) {
  const rad = (d) => (d * Math.PI) / 180;
  const kaabaLat = rad(21.4225);
  const dLon = rad(39.8262 - lon);
  const y = Math.sin(dLon);
  const x = Math.cos(rad(lat)) * Math.tan(kaabaLat) - Math.sin(rad(lat)) * Math.cos(dLon);
  return Math.round(((Math.atan2(y, x) * 180) / Math.PI + 360) % 360);
}

export class PrayerTimes {
  constructor(options = {}) {
    this.showToast = options.showToast || console.log;
    this.city = options.city || localStorage.getItem("nomad_prayer_city") || "Depok";
    this.soundEnabled = options.soundEnabled !== false;
    this.method = options.method || "kemenag";
    this.remindMin = options.remindMin || 0;
    this.remindedPrayers = new Set();
    this.onTick = options.onTick || (() => {});
    this.timings = null; // null until Kemenag data arrives (no hardcoded fake times)
    this.labels = { Fajr: "Subuh", Sunrise: "Terbit", Dhuhr: "Dzuhur", Asr: "Ashar", Maghrib: "Maghrib", Isha: "Isya" };
    this.nextPrayer = { name: "Maghrib", time: "--:--", remainingSec: 0 };
    this.alertedPrayers = new Set();
    this.timer = null;
    this._retryTimer = null;
    this._loadedDayKey = null;

    this.dom = {
      cityName: document.getElementById("prayer-city-name"),
      nextPrayerLabel: document.getElementById("prayer-next-name"),
      countdown: document.getElementById("prayer-countdown"),
      hijriDate: document.getElementById("prayer-hijri-date"),
      gregorianDate: document.getElementById("prayer-gregorian-date"),
      progressFill: document.getElementById("prayer-timeline-fill"),
      verse: document.getElementById("islamic-verse"),
      verseRef: document.getElementById("islamic-verse-ref"),
      cards: {
        Fajr: document.getElementById("prayer-time-fajr"),
        Sunrise: document.getElementById("prayer-time-sunrise"),
        Dhuhr: document.getElementById("prayer-time-dhuhr"),
        Asr: document.getElementById("prayer-time-asr"),
        Maghrib: document.getElementById("prayer-time-maghrib"),
        Isha: document.getElementById("prayer-time-isha")
      },
      pillPrayerWrap: document.getElementById("pill-prayer-wrap"),
      pillPrayerText: document.getElementById("pill-prayer-text")
    };

    this.init();
  }

  init() {
    this.renderStatic();
    this.loadCachedOrFetch();
    this.startCountdownLoop();
  }

  setCity(newCity) {
    if (!newCity || newCity === this.city) return;
    this.city = newCity;
    this.timings = null;
    localStorage.setItem("nomad_prayer_city", newCity);
    this.renderStatic();
    this.loadCachedOrFetch();
  }

  setSoundEnabled(enabled) { this.soundEnabled = Boolean(enabled); }
  setRemindMin(min) { this.remindMin = Number(min) || 0; }
  setMethod(method) {
    if (!method || method === this.method) return;
    this.method = method;
    this.timings = null;
    this.renderStatic();
    this.loadCachedOrFetch();
  }

  methodLabel() {
    return {
      kemenag: "Kemenag RI",
      "20": "Kemenag (Aladhan)",
      "3": "Muslim World League",
      "2": "ISNA",
      "5": "Mesir",
      "4": "Makkah"
    }[String(this.method)] || "Kemenag RI";
  }

  /** Day rollover: fresh schedule, Hijri/verse, alert sets cleared. */
  refreshDay() {
    this.alertedPrayers.clear();
    this.remindedPrayers.clear();
    this._lastTickKey = null;
    // Mark the new day before calculating so calculateNextPrayer
    // does not recurse into refreshDay while the fetch is in flight.
    this._loadedDayKey = this.todayKey();
    this.timings = null;
    this.renderStatic();
    this.updateUI();
    this.loadCachedOrFetch();
  }

  coords() {
    return CITY_COORDS[this.city.toLowerCase().trim()] || CITY_COORDS.depok;
  }

  renderStatic() {
    const c = this.coords();
    if (!this.timings && this.dom.nextPrayerLabel) {
      this.dom.nextPrayerLabel.textContent = `Memuat jadwal ${this.methodLabel()}…`;
    }
    if (this.dom.cityName) this.dom.cityName.textContent = `${c.name} • ${this.methodLabel()}`;
    {
      // Qibla degree lives once, in the compass row.
      const deg = qiblaBearing(c.lat, c.lon);
      const dir = deg >= 270 && deg < 315 ? "Barat Laut" : deg >= 315 || deg < 45 ? "Utara" : deg < 135 ? "Timur" : deg < 225 ? "Selatan" : "Barat";
      const needle = document.getElementById("qibla-needle");
      if (needle) needle.style.transform = `rotate(${deg}deg)`;
      const degEl = document.getElementById("qibla-deg");
      if (degEl) degEl.textContent = `Kiblat ${deg}°`;
      const dirEl = document.getElementById("qibla-dir");
      if (dirEl) dirEl.textContent = `${dir} dari ${c.name}`;
    }
    try {
      const hijri = new Intl.DateTimeFormat("id-ID-u-ca-islamic", { day: "numeric", month: "long", year: "numeric" }).format(new Date());
      if (this.dom.hijriDate) this.dom.hijriDate.textContent = hijri;
    } catch (e) {
      if (this.dom.hijriDate) this.dom.hijriDate.textContent = "";
    }
    if (this.dom.gregorianDate) {
      this.dom.gregorianDate.textContent = new Date().toLocaleDateString("id-ID", { weekday: "long", day: "numeric", month: "short", year: "numeric" });
    }
    const dayOfYear = Math.floor((Date.now() - new Date(new Date().getFullYear(), 0, 0)) / 86400000);
    const verse = VERSES[dayOfYear % VERSES.length];
    if (this.dom.verse) this.dom.verse.textContent = `"${verse.text}"`;
    if (this.dom.verseRef) this.dom.verseRef.textContent = verse.ref;
  }

  todayKey() {
    const d = new Date();
    return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`;
  }

  async loadCachedOrFetch() {
    const dayKey = this.todayKey();
    const cacheKey = `nomad_prayer_${this.method}_${this.city.toLowerCase()}_${dayKey}`;
    try {
      const cached = localStorage.getItem(cacheKey);
      if (cached) {
        this.timings = JSON.parse(cached);
        this._loadedDayKey = dayKey;
        this.updateUI();
        return;
      }
    } catch (e) {}
    const ok = await this.fetchPrayerTimes(cacheKey);
    if (ok) this._loadedDayKey = dayKey;
    else this.scheduleRetry();
  }

  scheduleRetry() {
    clearTimeout(this._retryTimer);
    this._retryTimer = setTimeout(() => this.loadCachedOrFetch(), 120000);
  }

  async fetchPrayerTimes(cacheKey) {
    if (this.method !== "kemenag") {
      try {
        const c = this.coords();
        const tz = c.tz || "Asia/Jakarta";
        const url = `https://api.aladhan.com/v1/timings?latitude=${c.lat}&longitude=${c.lon}&method=${encodeURIComponent(this.method)}&timezonestring=${encodeURIComponent(tz)}`;
        const res = await fetch(url);
        const json = await res.json();
        const j = json && json.data && json.data.timings;
        if (!j) throw new Error("Jadwal kosong");
        const clean = (v) => String(v).slice(0, 5);
        this.timings = { Fajr: clean(j.Fajr), Sunrise: clean(j.Sunrise), Dhuhr: clean(j.Dhuhr), Asr: clean(j.Asr), Maghrib: clean(j.Maghrib), Isha: clean(j.Isha) };
        localStorage.setItem(cacheKey, JSON.stringify(this.timings));
        this.updateUI();
        return true;
      } catch (e) {
        console.warn("[PrayerTimes] Aladhan fetch failed:", e);
        if (this.dom.nextPrayerLabel) this.dom.nextPrayerLabel.textContent = "Jadwal belum termuat — dicoba lagi…";
        this.updateUI();
        return false;
      }
    }
    try {
      // Resolve Kemenag city id via MyQuran search, cached per city.
      const idKey = `nomad_myquran_id_${this.city.toLowerCase()}`;
      let cityId = localStorage.getItem(idKey);
      if (!cityId) {
        const res = await fetch(`https://api.myquran.com/v2/sholat/kota/cari/${encodeURIComponent(this.city)}`);
        const json = await res.json();
        const first = json && json.data && json.data[0];
        if (!first) throw new Error("Kota tidak ditemukan di MyQuran");
        cityId = first.id;
        localStorage.setItem(idKey, cityId);
      }
      const d = new Date();
      const url = `https://api.myquran.com/v2/sholat/jadwal/${cityId}/${d.getFullYear()}/${d.getMonth() + 1}/${d.getDate()}`;
      const res = await fetch(url);
      const json = await res.json();
      const j = json && json.data && json.data.jadwal;
      if (!j) throw new Error("Jadwal kosong");
      this.timings = {
        Fajr: j.subuh, Sunrise: j.terbit, Dhuhr: j.dzuhur,
        Asr: j.ashar, Maghrib: j.maghrib, Isha: j.isya
      };
      localStorage.setItem(cacheKey, JSON.stringify(this.timings));
      this.updateUI();
      return true;
    } catch (e) {
      console.warn("[PrayerTimes] MyQuran/Kemenag fetch failed:", e);
      if (this.dom.nextPrayerLabel) this.dom.nextPrayerLabel.textContent = "Jadwal belum termuat — dicoba lagi…";
      this.updateUI();
      return false;
    }
  }

  startCountdownLoop() {
    this.calculateNextPrayer();
    this.scheduleTick();
  }

  /** Adaptive: 1s only in the last 2 minutes before a prayer (alert
   *  precision), otherwise wake every 15s. Idle cost stays near zero. */
  scheduleTick() {
    clearTimeout(this.timer);
    const rem = this.nextPrayer ? this.nextPrayer.remainingSec : 0;
    const delay = rem > 0 && rem <= 120 ? 1000 : 15000;
    this.timer = setTimeout(() => { this.calculateNextPrayer(); this.scheduleTick(); }, delay);
  }

  calculateNextPrayer() {
    if (this._loadedDayKey && this._loadedDayKey !== this.todayKey()) {
      this.refreshDay();
      return;
    }
    if (!this.timings) return;
    const now = new Date();
    const curSec = now.getHours() * 3600 + now.getMinutes() * 60 + now.getSeconds();
    const order = ["Fajr", "Sunrise", "Dhuhr", "Asr", "Maghrib", "Isha"];
    let nextName = null, nextSec = 0, nextTimeStr = "";
    for (const p of order) {
      const timeStr = this.timings[p];
      if (!timeStr) continue;
      const [h, m] = timeStr.split(":").map(Number);
      const targetSec = h * 3600 + m * 60;
      if (p !== "Sunrise" && this.remindMin > 0 && targetSec - curSec > 0 && targetSec - curSec <= this.remindMin * 60 && !this.remindedPrayers.has(p)) {
        this.remindedPrayers.add(p);
        this.showToast(`${this.labels[p]} ${Math.ceil((targetSec - curSec) / 60)} menit lagi, Mr Wan.`);
        if (this.soundEnabled) this.playAdhanChime();
      }
      if (p !== "Sunrise" && Math.abs(curSec - targetSec) < 2 && !this.alertedPrayers.has(p)) {
        this.alertedPrayers.add(p);
        this.notifyPrayer(p, timeStr);
      }
      if (targetSec > curSec) { nextName = p; nextSec = targetSec - curSec; nextTimeStr = timeStr; break; }
    }
    if (!nextName) {
      nextName = "Fajr";
      const [h, m] = this.timings.Fajr.split(":").map(Number);
      nextSec = 24 * 3600 - curSec + h * 3600 + m * 60;
      nextTimeStr = this.timings.Fajr;
    }
    this.nextPrayer = { name: nextName, time: nextTimeStr, remainingSec: nextSec };
    this.updateCountdownDisplay();
    // Notify the pill only when the visible minute (or prayer) changes,
    // so idle rendering does not run every tick.
    const tickKey = `${nextName}:${Math.floor(nextSec / 60)}`;
    if (tickKey !== this._lastTickKey) {
      this._lastTickKey = tickKey;
      this.onTick(this.nextPrayer, this.labels[nextName]);
    }
  }

  updateCountdownDisplay() {
    const rem = this.nextPrayer.remainingSec;
    const pad = (n) => String(n).padStart(2, "0");
    if (this.dom.countdown) {
      this.dom.countdown.textContent = `${pad(Math.floor(rem / 3600))}:${pad(Math.floor((rem % 3600) / 60))}:${pad(rem % 60)}`;
    }
    const name = this.labels[this.nextPrayer.name] || this.nextPrayer.name;
    if (this.dom.nextPrayerLabel) this.dom.nextPrayerLabel.textContent = `Menuju ${name} (${this.nextPrayer.time})`;
    if (this.dom.pillPrayerText) {
      const mins = Math.floor(rem / 60);
      this.dom.pillPrayerText.textContent = mins < 60 ? `${name} ${mins}m` : `${name} ${this.nextPrayer.time.replace(":", ".")}`;
    }
    document.querySelectorAll(".prayer-card").forEach((c) => {
      c.classList.toggle("active-prayer", c.dataset.prayer === this.nextPrayer.name);
    });
    if (this.dom.progressFill) {
      const maxWindow = 3600 * 3.5;
      const pct = Math.max(5, Math.min(100, Math.round(((maxWindow - Math.min(rem, maxWindow)) / maxWindow) * 100)));
      this.dom.progressFill.style.width = `${pct}%`;
    }
  }

  updateUI() {
    Object.keys(this.dom.cards).forEach((p) => {
      const el = this.dom.cards[p];
      if (el) el.textContent = this.timings && this.timings[p] ? this.timings[p] : "--:--";
    });
    this.calculateNextPrayer();
    if (window.nomadApp) window.nomadApp.refit();
  }

  notifyPrayer(prayerKey, timeStr) {
    const name = this.labels[prayerKey] || prayerKey;
    this.showToast(`Waktunya shalat ${name} (${timeStr}), Mr Wan.`);
    if (this.soundEnabled) this.playAdhanChime();
  }

  playAdhanChime() {
    try {
      const AudioCtx = window.AudioContext || window.webkitAudioContext;
      const ctx = new AudioCtx();
      [440, 493.88, 554.37, 659.25, 880].forEach((freq, idx) => {
        const osc = ctx.createOscillator();
        const gain = ctx.createGain();
        osc.type = "sine";
        osc.frequency.setValueAtTime(freq, ctx.currentTime + idx * 0.25);
        gain.gain.setValueAtTime(0, ctx.currentTime + idx * 0.25);
        gain.gain.linearRampToValueAtTime(0.2, ctx.currentTime + idx * 0.25 + 0.08);
        gain.gain.exponentialRampToValueAtTime(0.0001, ctx.currentTime + idx * 0.25 + 1.2);
        osc.connect(gain); gain.connect(ctx.destination);
        osc.start(ctx.currentTime + idx * 0.25);
        osc.stop(ctx.currentTime + idx * 0.25 + 1.3);
      });
    } catch (e) {}
  }
}
