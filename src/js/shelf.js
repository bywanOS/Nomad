/**
 * NOMAD - Shelf page (new): drop files, keep a list, remove / open folder.
 * Sources: Tauri drag-drop event (real paths) + HTML5 drop fallback (names
 * only, no path in browser). ZIP / Share are marked "belum" — not faked.
 */

import { isTauri, listenTauriEvent, openPath, pickFilesNative } from "./tauri-bridge.js";
import { iconSvg } from "./icons.js";

export class Shelf {
  constructor(options = {}) {
    this.showToast = options.showToast || console.log;
    this.storageKey = "nomad_shelf_items";
    this.items = this.load();
    this.dom = {
      zone: document.getElementById("shelf-dropzone"),
      list: document.getElementById("shelf-list"),
      empty: document.getElementById("shelf-empty"),
      count: document.getElementById("shelf-count"),
      btnClear: document.getElementById("btn-shelf-clear")
    };
    this.init();
  }

  load() {
    try {
      const parsed = JSON.parse(localStorage.getItem(this.storageKey) || "[]");
      // Pathless items (old browser fallback) can never be opened;
      // drop them instead of keeping dead rows forever.
      return Array.isArray(parsed) ? parsed.filter((i) => i && i.path) : [];
    } catch (e) { return []; }
  }

  save() {
    // Only real-path items persist; pathless fallback items are
    // session-only and labelled as such.
    try {
      localStorage.setItem(this.storageKey, JSON.stringify(this.items.filter((i) => i.path)));
    } catch (e) {}
  }

  init() {
    this.render();
    const zone = this.dom.zone;
    if (zone) {
      ["dragenter", "dragover"].forEach((ev) => zone.addEventListener(ev, (e) => {
        e.preventDefault();
        zone.classList.add("drag-over");
      }));
      ["dragleave", "drop"].forEach((ev) => zone.addEventListener(ev, (e) => {
        e.preventDefault();
        zone.classList.remove("drag-over");
      }));
      zone.addEventListener("drop", (e) => {
        const files = e.dataTransfer && e.dataTransfer.files;
        if (files && files.length) {
          [...files].forEach((f) => this.addItem({ name: f.name, path: f.path || "", size: f.size || 0 }));
        }
      });
      zone.addEventListener("click", () => this.pickFiles());
    }
    if (this.dom.btnClear) {
      this.dom.btnClear.addEventListener("click", () => {
        this.items = [];
        this.save();
        this.render();
      });
    }
    // Tauri native drag-drop gives real filesystem paths.
    if (isTauri()) {
      listenTauriEvent("tauri://drag-drop", (event) => {
        const paths = (event && event.payload && event.payload.paths) || [];
        paths.forEach((p) => this.addItem({ name: p.split(/[\\/]/).pop(), path: p, size: 0 }));
        if (paths.length) this.showToast(`${paths.length} file masuk Shelf, Mr Wan.`);
      });
      listenTauriEvent("tauri://drag-enter", () => { if (zone) zone.classList.add("drag-over"); });
      listenTauriEvent("tauri://drag-leave", () => { if (zone) zone.classList.remove("drag-over"); });
    }
  }

  async pickFiles() {
    if (isTauri()) {
      const picked = await pickFilesNative();
      if (picked === null) {
        this.showToast("Dialog pilih file belum bisa dibuka, Mr Wan. Drop file dari Explorer aja.");
        return;
      }
      picked.forEach((f) => this.addItem({ name: f.name, path: f.path, size: f.size || 0 }));
      if (picked.length) this.showToast(`${picked.length} file masuk Shelf, Mr Wan.`);
      return;
    }
    // Browser fallback: names only, no path. Session-only, not saved,
    // and the row says so instead of offering a dead Folder button.
    const input = document.createElement("input");
    input.type = "file";
    input.multiple = true;
    input.onchange = () => {
      [...input.files].forEach((f) => this.addItem({ name: f.name, path: "", size: f.size || 0 }));
    };
    input.click();
  }

  addItem(item) {
    if (item.path && this.items.some((i) => i.path === item.path)) return;
    if (!item.path && this.items.some((i) => i.name === item.name)) return;
    this.items.unshift({ id: Date.now().toString(36) + Math.random().toString(36).slice(2, 6), addedAt: Date.now(), ...item });
    this.save();
    this.render();
  }

  removeItem(id) {
    this.items = this.items.filter((i) => i.id !== id);
    this.save();
    this.render();
  }

  fmtSize(bytes) {
    if (!bytes) return "";
    if (bytes < 1024) return `${bytes} B`;
    if (bytes < 1048576) return `${(bytes / 1024).toFixed(1)} KB`;
    return `${(bytes / 1048576).toFixed(1)} MB`;
  }

  render() {
    if (this.dom.count) this.dom.count.textContent = `${this.items.length} file`;
    if (this.dom.empty) this.dom.empty.style.display = this.items.length ? "none" : "flex";
    if (this.dom.btnClear) this.dom.btnClear.disabled = this.items.length === 0;
    if (!this.dom.list) return;
    this.dom.list.innerHTML = "";
    this.items.forEach((item) => {
      const row = document.createElement("div");
      row.className = "shelf-item";
      const ext = (item.name.split(".").pop() || "").slice(0, 4).toUpperCase();
      row.innerHTML = `
        <span class="shelf-ext">${ext.replace(/</g, "")}</span>
        <span class="shelf-meta">
          <span class="shelf-name"></span>
          <span class="shelf-sub">${this.fmtSize(item.size)}${item.path ? "" : " • sesi ini saja, tidak disimpan"}</span>
        </span>
        ${item.path ? `<button class="mini-btn" data-act="open" title="Buka folder">${iconSvg("folder-open", 13)}Folder</button>` : ""}
        <button class="mini-btn danger" data-act="del" title="Hapus dari Shelf">${iconSvg("x", 11)}</button>`;
      row.querySelector(".shelf-name").textContent = item.name;
      row.querySelector('[data-act="del"]').addEventListener("click", () => this.removeItem(item.id));
      const openBtn = row.querySelector('[data-act="open"]');
      if (openBtn && item.path) {
        openBtn.addEventListener("click", async () => {
          const folder = item.path.replace(/[\\/][^\\/]*$/, "");
          const ok = await openPath(folder || item.path);
          if (!ok) this.showToast("Foldernya belum bisa dibuka, Mr Wan.");
        });
      }
      this.dom.list.appendChild(row);
    });
  }
}
