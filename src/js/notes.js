import { iconSvg } from "./icons.js";
/**
 * Quick Notes Widget - Anti-Slop Premium Edition
 * Features: Instant live search, auto-saving markdown scratchpad,
 * AI Task conversion, formatting tools, and local persistence.
 */

export class QuickNotes {
  constructor(options = {}) {
    this.showToast = options.showToast || console.log;
    this.storageKey = "notchflow_notes_data";

    this.notes = this.loadNotes();
    this.activeNoteId = this.notes.length > 0 ? this.notes[0].id : null;
    this.searchQuery = "";

    this.dom = {
      listContainer: document.getElementById("notes-list-container"),
      btnNew: document.getElementById("btn-new-note"),
      textarea: document.getElementById("note-content-input"),
      searchInput: document.getElementById("note-search-input"),
      stats: document.getElementById("note-stats"),
      saveStatus: document.getElementById("note-save-status"),
      btnBold: document.getElementById("btn-note-bold"),
      btnBullet: document.getElementById("btn-note-bullet"),
      btnTime: document.getElementById("btn-note-time"),
      btnTask: document.getElementById("btn-note-task"),
      btnAiConvert: document.getElementById("btn-ai-convert-task"),
      btnCopy: document.getElementById("btn-copy-note"),
      btnDelete: document.getElementById("btn-del-note")
    };

    this.saveTimeout = null;
    this.clipboardEnabled = true;
    this.init();
  }

  init() {
    this.setupEventListeners();
    this.renderClipStrip();
    this.renderNotesList();
    this.loadActiveNote();
  }

  setupEventListeners() {
    if (this.dom.btnNew) {
      this.dom.btnNew.addEventListener("click", () => {
        this.flushSave();
        this.createNote("Catatan Baru", "");
      });
    }

    if (this.dom.searchInput) {
      this.dom.searchInput.addEventListener("input", (e) => {
        this.searchQuery = e.target.value.toLowerCase().trim();
        this.renderNotesList();
      });
    }

    if (this.dom.textarea) {
      this.dom.textarea.addEventListener("input", () => {
        this.ensureActiveNote();
        if (this.dom.saveStatus) {
          this.dom.saveStatus.textContent = "Menyimpan...";
        }
        this.updateStats();

        clearTimeout(this.saveTimeout);
        this.saveTimeout = setTimeout(() => {
          this.saveCurrentNote();
        }, 300);
      });
    }

    // Click-to-copy: double-click a note in the list copies its content.
    if (this.dom.listContainer) {
      this.dom.listContainer.addEventListener("dblclick", () => {
        const content = this.dom.textarea ? this.dom.textarea.value : "";
        if (content && navigator.clipboard && navigator.clipboard.writeText) {
          navigator.clipboard.writeText(content)
            .then(() => { this.pushClip(content); this.showToast("Catatan kesalin, Mr Wan."); })
            .catch(() => this.showToast("Clipboard tidak bisa diakses di sini."));
        }
      });
    }

    if (this.dom.btnCopy) {
      this.dom.btnCopy.addEventListener("click", () => {
        const content = this.dom.textarea ? this.dom.textarea.value : "";
        if (!content) return;
        navigator.clipboard.writeText(content).then(() => {
          this.pushClip(content); this.showToast("Catatan kesalin, Mr Wan.");
        }).catch(() => {
          this.showToast("Gagal menyalin catatan");
        });
      });
    }

    if (this.dom.btnDelete) {
      this.dom.btnDelete.addEventListener("click", () => {
        this.deleteActiveNote();
      });
    }

    // Formatting tools
    if (this.dom.btnBold) this.dom.btnBold.addEventListener("click", () => this.insertFormat("**", "**"));
    if (this.dom.btnBullet) this.dom.btnBullet.addEventListener("click", () => this.insertFormat("\n• ", ""));
    if (this.dom.btnTime) {
      this.dom.btnTime.addEventListener("click", () => {
        const now = new Date();
        const timeStr = ` [${now.toLocaleDateString("id-ID")} ${now.toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' })}] `;
        this.insertFormat(timeStr, "");
      });
    }
    if (this.dom.btnTask) this.dom.btnTask.addEventListener("click", () => this.insertFormat("\n- [ ] ", ""));

    // Send Note to Cat AI Agent
    if (this.dom.btnAiConvert) {
      this.dom.btnAiConvert.addEventListener("click", () => {
        this.flushSave();
        const content = this.dom.textarea ? this.dom.textarea.value.trim() : "";
        if (!content) {
          this.showToast("Catatan masih kosong cuy!");
          return;
        }
        const app = window.nomadApp;
        if (app && app.wanna) {
          app.setActiveTab("agent");
          app.wanna.handleUserPrompt("Tolong ubah catatan ini jadi to-do list:\n" + content);
        } else {
          this.showToast("Wanna belum siap, coba lagi sebentar lagi, Mr Wan.");
        }
      });
    }
  }

  clipHistory() {
    try { return JSON.parse(localStorage.getItem("nomad_clip_history") || "[]"); } catch (e) { return []; }
  }

  setClipboardEnabled(enabled) {
    this.clipboardEnabled = Boolean(enabled);
    if (!this.clipboardEnabled) {
      try { localStorage.removeItem("nomad_clip_history"); } catch (e) {}
    }
    this.renderClipStrip();
  }

  pushClip(text) {
    if (!this.clipboardEnabled) return;
    const t = String(text).trim();
    if (!t) return;
    const hist = [t, ...this.clipHistory().filter((x) => x !== t)].slice(0, 3);
    try { localStorage.setItem("nomad_clip_history", JSON.stringify(hist)); } catch (e) {}
    this.renderClipStrip();
  }

  renderClipStrip() {
    const strip = document.getElementById("clip-strip");
    if (!strip) return;
    const hist = this.clipHistory();
    strip.innerHTML = hist.length
      ? hist.map((t, i) => `<button class="clip-item" data-clip="${i}" title="Klik buat salin lagi">${t.replace(/</g, "&lt;").slice(0, 42)}</button>`).join("")
      : `<div class="card-sub">Belum ada salinan.</div>`;
    strip.querySelectorAll("[data-clip]").forEach((btn) => {
      btn.addEventListener("click", () => {
        const text = hist[parseInt(btn.dataset.clip, 10)];
        if (text && navigator.clipboard) {
          navigator.clipboard.writeText(text).then(() => this.showToast("Kesalin lagi, Mr Wan."));
        }
      });
    });
  }

  /** Best-effort: pull current clipboard text into the strip when Note opens. */
  async refreshClipboard() {
    if (!this.clipboardEnabled) return;
    try {
      if (navigator.clipboard && navigator.clipboard.readText) {
        const text = await navigator.clipboard.readText();
        if (text && text.trim()) this.pushClip(text);
      }
    } catch (e) { /* permission denied: strip keeps local history */ }
  }

  loadNotes() {
    try {
      const raw = localStorage.getItem(this.storageKey);
      if (raw) return JSON.parse(raw);
    } catch (e) {
      console.warn("Failed to load notes from localStorage:", e);
    }
    return [];
  }

  saveNotes() {
    try {
      localStorage.setItem(this.storageKey, JSON.stringify(this.notes));
    } catch (e) {
      console.warn("Failed to save notes to localStorage:", e);
    }
  }

  /** First keystroke with no notes yet creates the note instead of
   *  typing into a void that saveCurrentNote would silently drop. */
  ensureActiveNote() {
    if (this.notes.some((n) => n.id === this.activeNoteId)) return;
    const note = {
      id: Date.now().toString(36) + Math.random().toString(36).slice(2, 7),
      title: "Catatan Baru",
      content: this.dom.textarea ? this.dom.textarea.value : "",
      updatedAt: Date.now()
    };
    this.notes.unshift(note);
    this.activeNoteId = note.id;
    this.saveNotes();
    this.renderNotesList();
  }

  /** Persist pending edits now (switch/delete/convert must not lose
   *  the last <300ms of typing to the debounce). */
  flushSave() {
    clearTimeout(this.saveTimeout);
    this.saveTimeout = null;
    if (this.dom.textarea && this.notes.some((n) => n.id === this.activeNoteId)) {
      this.saveCurrentNote();
    }
  }

  createNote(title, content) {
    const newNote = {
      id: Date.now().toString(36) + Math.random().toString(36).slice(2, 7),
      title: title || "Catatan Baru",
      content: content || "",
      updatedAt: Date.now()
    };
    this.notes.unshift(newNote);
    this.activeNoteId = newNote.id;
    this.saveNotes();
    this.renderNotesList();
    this.loadActiveNote();
    if (this.dom.textarea) this.dom.textarea.focus();
  }

  loadActiveNote() {
    const activeNote = this.notes.find((n) => n.id === this.activeNoteId);
    if (activeNote && this.dom.textarea) {
      this.dom.textarea.value = activeNote.content;
      this.updateStats();
      if (this.dom.saveStatus) this.dom.saveStatus.textContent = "Tersimpan otomatis ●";
    } else if (this.dom.textarea) {
      this.dom.textarea.value = "";
      this.updateStats();
    }
  }

  saveCurrentNote() {
    const activeNote = this.notes.find((n) => n.id === this.activeNoteId);
    if (activeNote && this.dom.textarea) {
      activeNote.content = this.dom.textarea.value;
      activeNote.updatedAt = Date.now();

      // Derive title from first line
      const firstLine = activeNote.content.trim().split("\n")[0].replace(/^[#\s\-\*]+/, "").trim();
      activeNote.title = firstLine ? firstLine.substring(0, 28) : "Catatan Tanpa Judul";

      this.saveNotes();
      this.renderNotesList();
      if (this.dom.saveStatus) this.dom.saveStatus.textContent = "Tersimpan otomatis ●";
    }
  }

  deleteActiveNote() {
    if (!this.activeNoteId) return;
    clearTimeout(this.saveTimeout);
    this.saveTimeout = null;
    this.notes = this.notes.filter((n) => n.id !== this.activeNoteId);
    this.activeNoteId = this.notes.length > 0 ? this.notes[0].id : null;
    this.saveNotes();
    this.renderNotesList();
    this.loadActiveNote();
    this.showToast("Catatan dihapus");
  }

  renderNotesList() {
    if (!this.dom.listContainer) return;
    this.dom.listContainer.innerHTML = "";

    const filtered = this.notes.filter((n) => 
      n.title.toLowerCase().includes(this.searchQuery) || 
      n.content.toLowerCase().includes(this.searchQuery)
    );

    if (filtered.length === 0) {
      const empty = document.createElement("div");
      empty.className = "notes-empty";
      empty.innerHTML = "Belum ada catatan.<br>Klik <b>Baru</b> buat mulai.";
      this.dom.listContainer.appendChild(empty);
      return;
    }

    filtered.forEach((note) => {
      const item = document.createElement("div");
      item.className = `note-item ${note.id === this.activeNoteId ? "active" : ""}`;

      const title = document.createElement("span");
      title.className = "note-item-title";
      title.textContent = note.title;

      const delBtn = document.createElement("button");
      delBtn.className = "btn-del-note-item";
      delBtn.innerHTML = iconSvg("x", 11);
      delBtn.title = "Hapus catatan";
      delBtn.addEventListener("click", (e) => {
        e.stopPropagation();
        this.activeNoteId = note.id;
        this.deleteActiveNote();
      });

      item.appendChild(title);
      item.appendChild(delBtn);

      item.addEventListener("click", () => {
        if (note.id !== this.activeNoteId) this.flushSave();
        this.activeNoteId = note.id;
        this.renderNotesList();
        this.loadActiveNote();
      });

      this.dom.listContainer.appendChild(item);
    });
  }

  updateStats() {
    if (!this.dom.textarea || !this.dom.stats) return;
    const text = this.dom.textarea.value;
    const chars = text.length;
    const words = text.trim() === "" ? 0 : text.trim().split(/\s+/).length;
    this.dom.stats.textContent = `${words} kata · ${chars} karakter`;
  }

  insertFormat(prefix, suffix = "") {
    const textarea = this.dom.textarea;
    if (!textarea) return;
    this.ensureActiveNote();
    const start = textarea.selectionStart;
    const end = textarea.selectionEnd;
    const val = textarea.value;

    const selected = val.substring(start, end);
    const replacement = prefix + selected + suffix;

    textarea.value = val.substring(0, start) + replacement + val.substring(end);
    textarea.focus();
    textarea.setSelectionRange(start + prefix.length, end + prefix.length);

    this.saveCurrentNote();
    this.updateStats();
  }
}
