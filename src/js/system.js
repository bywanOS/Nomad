/**
 * NOMAD - System page: real sysinfo via Tauri bridge (CPU/RAM/disk/battery).
 * Network + temperature simulation removed; quota rings use real disk/battery.
 * Browser preview shows honest placeholders, never invented numbers.
 */

import { invokeCommand, isTauri } from "./tauri-bridge.js";

export class SystemTracker {
  constructor(options = {}) {
    this.pollIntervalMs = 4000;
    this.quotaRingsEnabled = true;
    this.isExpanded = false;
    this.historyLength = 24;
    this.cpuHistory = [];
    this.ramHistory = [];
    this.timer = null;
    this.dom = {
      cpuPercent: document.getElementById("sys-cpu-percent"),
      cpuBar: document.getElementById("sys-cpu-bar"),
      ramBar: document.getElementById("sys-ram-bar"),
      coresCount: document.getElementById("sys-cores-count"),
      cpuSparkline: document.getElementById("sys-cpu-sparkline"),
      ramPercent: document.getElementById("sys-ram-percent"),
      ramUsageText: document.getElementById("sys-ram-usage-text"),
      ramSparkline: document.getElementById("sys-ram-sparkline"),
      diskPercent: document.getElementById("sys-disk-percent"),
      diskSub: document.getElementById("sys-disk-sub"),
      diskBar: document.getElementById("sys-disk-bar"),
      diskRing: document.getElementById("sys-disk-ring"),
      batteryRing: document.getElementById("sys-battery-ring"),
      batteryInfo: document.getElementById("sys-battery-info"),
      osInfo: document.getElementById("sys-os-info"),
      hostInfo: document.getElementById("sys-host-info"),
      uptimeInfo: document.getElementById("sys-uptime-info"),
      sourceInfo: document.getElementById("sys-source-info")
    };
    this.init();
  }

  init() {
    if (this.dom.sourceInfo) {
      this.dom.sourceInfo.textContent = "";
    }
    if (!isTauri()) this.renderUnavailable();
    // No polling at startup: metrics only run while the System page is
    // expanded (setExpanded). Idle cost is zero.
  }

  renderUnavailable() {
    ["cpuPercent", "ramPercent", "diskPercent"].forEach((k) => {
      if (this.dom[k]) this.dom[k].textContent = "--%";
    });
    if (this.dom.coresCount) this.dom.coresCount.textContent = "— cores";
    if (this.dom.ramUsageText) this.dom.ramUsageText.textContent = "— / — GB terpakai";
    if (this.dom.diskSub) this.dom.diskSub.textContent = "— GB bebas";
    // No data = empty rings/bars, never a full ring pretending 100%.
    if (this.quotaRingsEnabled) {
      this.setRing(this.dom.diskRing, 0);
      this.setRing(this.dom.batteryRing, 0);
    }
    if (this.dom.cpuBar) this.dom.cpuBar.style.width = "0%";
    if (this.dom.ramBar) this.dom.ramBar.style.width = "0%";
    if (this.dom.batteryInfo) this.dom.batteryInfo.textContent = "—";
    if (this.dom.osInfo) this.dom.osInfo.textContent = "—";
    if (this.dom.hostInfo) this.dom.hostInfo.textContent = "—";
    if (this.dom.uptimeInfo) this.dom.uptimeInfo.textContent = "—";
  }

  setExpanded(expanded) {
    this.isExpanded = Boolean(expanded);
    if (this.isExpanded) {
      this.pollIntervalMs = 2000;
      this.startPolling();
      this.renderSparklines();
    } else {
      clearInterval(this.timer);
      this.timer = null;
    }
  }

  startPolling() {
    clearInterval(this.timer);
    this.fetchMetrics();
    this.timer = setInterval(() => this.fetchMetrics(), this.pollIntervalMs);
  }

  async fetchMetrics() {
    if (!isTauri()) return;
    const stats = await invokeCommand("get_system_stats");
    if (stats) this.applyMetrics(stats);
  }

  setRing(el, pct) {
    if (!el) return;
    const c = 2 * Math.PI * 15.5;
    el.style.strokeDasharray = `${c}`;
    el.style.strokeDashoffset = `${c * (1 - Math.max(0, Math.min(100, pct)) / 100)}`;
  }

  applyMetrics(stats) {
    const cpuVal = Math.max(0, Math.round(stats.cpu_usage || 0));
    if (this.dom.cpuPercent) this.dom.cpuPercent.textContent = `${cpuVal}%`;
    if (this.dom.cpuBar) this.dom.cpuBar.style.width = `${Math.min(100, cpuVal)}%`;
    if (this.dom.coresCount) this.dom.coresCount.textContent = `${stats.cpu_count || "—"} cores`;

    const totalGb = stats.total_memory ? (stats.total_memory / 1073741824).toFixed(1) : "0.0";
    const usedGb = stats.used_memory ? (stats.used_memory / 1073741824).toFixed(1) : "0.0";
    const ramPct = stats.total_memory > 0 ? Math.round((stats.used_memory / stats.total_memory) * 100) : 0;
    if (this.dom.ramPercent) this.dom.ramPercent.textContent = `${ramPct}%`;
    if (this.dom.ramBar) this.dom.ramBar.style.width = `${ramPct}%`;
    if (this.dom.ramUsageText) this.dom.ramUsageText.textContent = `${usedGb} / ${totalGb} GB terpakai`;

    if (stats.disk_total > 0) {
      const totalDiskGb = Math.round(stats.disk_total / 1073741824);
      const freeGb = Math.round(stats.disk_free / 1073741824);
      const diskPct = Math.min(100, Math.max(0, Math.round(((stats.disk_total - stats.disk_free) / stats.disk_total) * 100)));
      if (this.dom.diskPercent) this.dom.diskPercent.textContent = `${diskPct}%`;
      if (this.dom.diskSub) {
        this.dom.diskSub.textContent = `${freeGb} GB bebas`;
        this.dom.diskSub.title = `${freeGb} GB bebas dari ${totalDiskGb} GB (C:)`;
      }
      if (this.dom.diskBar) this.dom.diskBar.style.width = `${diskPct}%`;
      if (this.quotaRingsEnabled) this.setRing(this.dom.diskRing, diskPct);
    }

    const bat = stats.battery || {};
    const hasBat = bat.available !== false && bat.has_battery !== false && bat.percentage != null;
    const batPct = hasBat ? bat.percentage : 0;
    const charging = Boolean(bat.is_charging);
    if (this.dom.batteryInfo) {
      this.dom.batteryInfo.textContent = bat.available === false
        ? "Tidak terbaca"
        : !hasBat
          ? (charging ? "AC (mengisi)" : "AC (tanpa baterai)")
          : `${batPct}% ${charging ? "(mengisi)" : "(baterai)"}`;
    }
    if (this.quotaRingsEnabled) this.setRing(this.dom.batteryRing, batPct);
    if (this.dom.batteryRing) {
      this.dom.batteryRing.style.stroke = batPct <= 10 ? "#ff3b30" : batPct <= 20 ? "#ff9500" : "#93ff92";
    }

    if (stats.os_name && this.dom.osInfo) this.dom.osInfo.textContent = stats.os_name;
    if (stats.hostname && this.dom.hostInfo) this.dom.hostInfo.textContent = stats.hostname;
    // OS • host line ellipsizes in the narrow card; full text on hover.
    if (this.dom.osInfo && this.dom.osInfo.parentElement) {
      this.dom.osInfo.parentElement.title = [stats.os_name, stats.hostname].filter(Boolean).join(" • ");
    }
    if (stats.uptime && this.dom.uptimeInfo) {
      this.dom.uptimeInfo.textContent = `${Math.floor(stats.uptime / 3600)}h ${Math.floor((stats.uptime % 3600) / 60)}m`;
    }

    this.cpuHistory.push(cpuVal);
    this.ramHistory.push(ramPct);
    if (this.cpuHistory.length > this.historyLength) this.cpuHistory.shift();
    if (this.ramHistory.length > this.historyLength) this.ramHistory.shift();
    if (this.isExpanded) this.renderSparklines();
  }

  renderSparklines() {
    this.drawSparkline(this.dom.cpuSparkline, this.cpuHistory, "rgba(147,255,146,0.95)", "rgba(147,255,146,0.13)");
    this.drawSparkline(this.dom.ramSparkline, this.ramHistory, "rgba(69,163,255,0.95)", "rgba(69,163,255,0.13)");
  }

  drawSparkline(canvas, data, strokeColor, fillColor) {
    if (!canvas || data.length < 2) return;
    const ctx = canvas.getContext("2d");
    const w = canvas.width, h = canvas.height;
    ctx.clearRect(0, 0, w, h);
    const step = w / (data.length - 1);
    ctx.beginPath();
    data.forEach((val, i) => {
      const x = i * step;
      const y = h - (Math.max(0, Math.min(100, val)) / 100) * (h - 6) - 3;
      if (i === 0) ctx.moveTo(x, y); else ctx.lineTo(x, y);
    });
    ctx.strokeStyle = strokeColor;
    ctx.lineWidth = 1.6;
    ctx.lineCap = "round";
    ctx.lineJoin = "round";
    ctx.stroke();
    ctx.lineTo(w, h); ctx.lineTo(0, h); ctx.closePath();
    ctx.fillStyle = fillColor;
    ctx.fill();
  }
}
