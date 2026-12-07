/**
 * NOMAD - Wanna Agent Module
 * Persona: Wanna, casual Indonesian ("gw"), calls the owner "Mr Wan".
 * Catty avatar = Mr Wan's original icon-cat.svg path (icons.js), red pupils.
 * Features:
 * - Natural Language parsing to tasks (title, priority)
 * - Automatic direct addition to TaskManager & LocalStorage
 * - Simple local conversation memory (last 20 turns, localStorage)
 * - Works with Gemini API (user API key from modal/settings) or local NLP fallback
 */

import { iconSvg } from "./icons.js";

export class WannaAgent {
  constructor(options = {}) {
    this.taskManager = options.taskManager || null;
    this.showToast = options.showToast || console.log;
    this.storageKey = "nomad_gemini_api_key";
    this._queue = Promise.resolve();
    this._busy = false;
    this.onProcessing = options.onProcessing || (() => {});
    this.persona = "wanna"; this.callName = "Mr Wan"; this.greetingLang = "id";
    this.memoryKey = "nomad_wanna_memory";
    this.memory = this.loadMemory();

    this.dom = {
      chatFeed: document.getElementById("agent-chat-feed"),
      input: document.getElementById("agent-prompt-input"),
      btnSend: document.getElementById("btn-agent-send"),
      btnApiKey: document.getElementById("btn-agent-settings"),
      apiKeyModal: document.getElementById("agent-apikey-modal"),
      apiKeyInput: document.getElementById("agent-apikey-input"),
      btnSaveApiKey: document.getElementById("btn-save-apikey"),
      btnCloseApiKey: document.getElementById("btn-close-apikey"),
      catAvatar: document.getElementById("agent-cat-avatar"),
      quickPrompts: document.querySelectorAll(".agent-quick-chip")
    };

    this.init();
  }

  init() {
    this.setupEventListeners();
    this.restoreMemory();
  }

  setPersona(persona, callName, greetingLang) {
    if (persona) this.persona = persona;
    if (callName) this.callName = callName;
    if (greetingLang) this.greetingLang = greetingLang;
  }
  personaName() { return this.persona === "allfaa" ? "ALLFAA" : "Wanna"; }

  /** Single source of truth for the Gemini key: localStorage, re-read
   *  on every use so Settings/modal changes apply without restart. */
  get apiKey() {
    try { return localStorage.getItem(this.storageKey) || ""; } catch (e) { return ""; }
  }

  setApiKey(val) {
    const key = String(val || "").trim();
    try {
      if (key) localStorage.setItem(this.storageKey, key);
      else localStorage.removeItem(this.storageKey);
    } catch (e) {}
    if (window.nomadApp && window.nomadApp.settings) window.nomadApp.settings.applyToDOM();
    return key;
  }

  /** Really clear memory: RAM, chat feed, and storage. */
  clearMemory() {
    this.memory = [];
    try { localStorage.removeItem(this.memoryKey); } catch (e) {}
    if (this.dom.chatFeed) {
      this.dom.chatFeed.innerHTML = "";
      this.appendMessage("agent", `Halo ${this.callName}, gw ${this.personaName()}. Ingatan lama udah gw hapus bersih. Tumpahin aja tugasnya, langsung gw catat ke to-do.`, false);
    }
    this.setCatState("neutral");
  }

  loadMemory() {
    try {
      const raw = localStorage.getItem(this.memoryKey);
      const parsed = raw ? JSON.parse(raw) : [];
      return Array.isArray(parsed) ? parsed.slice(-20) : [];
    } catch (e) { return []; }
  }

  saveMemory() {
    try { localStorage.setItem(this.memoryKey, JSON.stringify(this.memory.slice(-20))); } catch (e) {}
  }

  remember(role, text) {
    this.memory.push({ role, text, at: Date.now() });
    this.memory = this.memory.slice(-20);
    this.saveMemory();
  }

  restoreMemory() {
    if (!this.dom.chatFeed || this.memory.length === 0) return;
    this.dom.chatFeed.innerHTML = "";
    this.memory.forEach((m) => this.appendMessage(m.role === "user" ? "user" : "agent", m.text, false));
  }

  setupEventListeners() {
    if (this.dom.btnSend) {
      this.dom.btnSend.addEventListener("click", () => this.handleUserPrompt());
    }

    if (this.dom.input) {
      this.dom.input.addEventListener("keydown", (e) => {
        if (e.key === "Enter" && !e.shiftKey) {
          e.preventDefault();
          this.handleUserPrompt();
        }
      });
    }

    const openApiKeyModal = () => {
      this.dom.apiKeyInput.value = this.apiKey; // fresh from storage
      this.dom.apiKeyModal.classList.remove("hidden");
      if (window.nomadApp) window.nomadApp.setModalOpen(true);
      setTimeout(() => this.dom.apiKeyInput.focus(), 60);
    };
    const closeApiKeyModal = () => {
      this.dom.apiKeyModal.classList.add("hidden");
      if (window.nomadApp) window.nomadApp.setModalOpen(false);
    };
    this._closeApiKeyModal = closeApiKeyModal;
    if (this.dom.btnApiKey && this.dom.apiKeyModal) {
      this.dom.btnApiKey.addEventListener("click", openApiKeyModal);
    }
    if (this.dom.btnCloseApiKey && this.dom.apiKeyModal) {
      this.dom.btnCloseApiKey.addEventListener("click", closeApiKeyModal);
    }
    if (this.dom.apiKeyModal) {
      this.dom.apiKeyModal.addEventListener("click", (e) => {
        if (e.target === this.dom.apiKeyModal) closeApiKeyModal();
      });
      document.addEventListener("keydown", (e) => {
        if (e.key === "Escape" && !this.dom.apiKeyModal.classList.contains("hidden")) closeApiKeyModal();
        if (e.key === "Enter" && !this.dom.apiKeyModal.classList.contains("hidden") && document.activeElement === this.dom.apiKeyInput) {
          this.dom.btnSaveApiKey && this.dom.btnSaveApiKey.click();
        }
      });
    }

    if (this.dom.btnSaveApiKey) {
      this.dom.btnSaveApiKey.addEventListener("click", () => {
        const val = this.setApiKey(this.dom.apiKeyInput.value);
        if (this._closeApiKeyModal) this._closeApiKeyModal();
        else this.dom.apiKeyModal.classList.add("hidden");
        this.showToast(val ? "Gemini API Key tersimpan, langsung kepakai, Mr Wan." : "API Key dihapus, gw pakai parser lokal.");
      });
    }

    if (this.dom.quickPrompts) {
      this.dom.quickPrompts.forEach(chip => {
        chip.addEventListener("click", () => {
          if (this.dom.input) {
            this.dom.input.value = chip.dataset.prompt || chip.textContent.trim();
            this.handleUserPrompt();
          }
        });
      });
    }
  }

  handleUserPrompt(customText = null) {
    const text = customText || (this.dom.input ? this.dom.input.value.trim() : "");
    if (!text) return Promise.resolve();
    if (this.dom.input && !customText) this.dom.input.value = "";
    // Serialize: a second send queues behind the first instead of
    // racing it (replies/tasks stay in order, cat state stays sane).
    const run = this._queue.then(() => this._handleUserPromptNow(text));
    this._queue = run.catch(() => {});
    return run;
  }

  async _handleUserPromptNow(text) {
    this._busy = true;
    if (this.dom.btnSend) this.dom.btnSend.disabled = true;

    // 1. Render User Message
    this.appendMessage("user", text);
    this.remember("user", text);
    this.onProcessing(true);

    // 2. Animate cat avatar (blink / look active)
    this.setCatState("thinking");

    // 3. Process with AI or Smart Fallback
    try {
      const response = await this.processPrompt(text);
      this.setCatState("happy");
      this.appendMessage("agent", response.reply);
      this.remember("agent", response.reply);

      // 4. If tasks were generated, insert directly into TaskManager!
      if (response.tasks && response.tasks.length > 0 && this.taskManager) {
        let addedCount = 0;
        response.tasks.forEach(t => {
          this.taskManager.tasks.unshift({
            id: Date.now().toString() + Math.random().toString(36).substr(2, 4),
            title: t.title,
            priority: t.priority || "medium",
            completed: false,
            createdAt: Date.now()
          });
          addedCount++;
        });

        this.taskManager.saveTasks();
        this.taskManager.renderTasks();
        this.showToast(`${addedCount} task gw masukin ke to-do, Mr Wan.`);
      }
    } catch (err) {
      console.error("[Wanna] Error:", err);
      this.setCatState("neutral");
      this.appendMessage("agent", "Aduh Mr Wan, ada kendala pas gw proses. Coba ulangi lagi ya.");
    } finally {
      this._busy = false;
      if (this.dom.btnSend) this.dom.btnSend.disabled = false;
      this.onProcessing(false);
    }
  }

  appendMessage(sender, text, scroll = true) {
    if (!this.dom.chatFeed) return;

    const msg = document.createElement("div");
    msg.className = `agent-msg agent-msg-${sender}`;

    if (sender === "agent") {
      msg.innerHTML = `
        <div class="agent-msg-avatar">${iconSvg("cat", 16)}</div>
        <div class="agent-bubble">${this.formatText(text)}</div>
      `;
    } else {
      msg.innerHTML = `<div class="agent-bubble">${this.escapeHtml(text)}</div>`;
    }

    this.dom.chatFeed.appendChild(msg);
    if (scroll) this.dom.chatFeed.scrollTop = this.dom.chatFeed.scrollHeight;
  }

  setCatState(state) {
    if (!this.dom.catAvatar) return;
    this.dom.catAvatar.className = `cat-avatar state-${state}`;
    const holo = document.getElementById("agent-holo");
    if (holo) holo.hidden = state !== "thinking";
  }

  formatText(txt) {
    return this.escapeHtml(txt)
      .replace(/\*\*(.*?)\*\*/g, "<strong>$1</strong>")
      .replace(/\n/g, "<br/>");
  }

  escapeHtml(str) {
    return str.replace(/[&<>'"]/g, 
      tag => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', "'": '&#39;', '"': '&quot;' }[tag] || tag)
    );
  }

  async processPrompt(prompt) {
    const key = this.apiKey; // fresh read: modal/Settings edits apply now
    if (key) {
      try {
        return await this.callGeminiApi(prompt, key);
      } catch (e) {
        console.warn("[Wanna] Gemini API failed, falling back to local NLP parser:", e);
        const local = this.parseLocalIndonesian(prompt);
        const why = e && e.name === "AbortError" ? "Gemini kelamaan jawab" : "Gemini lagi gagal";
        return { ...local, reply: `(${why}, gw jatuh ke parser lokal dulu ya, ${this.callName}.)\n${local.reply}` };
      }
    }
    return this.parseLocalIndonesian(prompt);
  }

  async callGeminiApi(prompt, key) {
    const history = this.memory.slice(0, -1).slice(-8).map((m) => `${m.role === "user" ? "Mr Wan" : "Wanna"}: ${m.text}`).join("\n");
    const systemPrompt = `You are ${this.personaName()}, ${this.callName}'s personal agent inside Nomad. Speak ${this.greetingLang === 'en' ? 'casual English' : 'casual Indonesian'}, refer to yourself as "gw", call the user "Mr Wan". Short, direct, no filler. Recent conversation:\n${history}
Analyze the user's message. If they mention tasks to add or things they need to get done, extract them into structured task items.
Format your output strictly as a JSON object:
{
  "reply": "Casual Indonesian reply as Wanna: use gw, call him Mr Wan, short and direct, no emoji spam.",
  "tasks": [
    {
      "title": "Clear concise action item",
      "priority": "high" | "medium" | "low"
    }
  ]
}
If no tasks are mentioned (just casual chatter or question), "tasks" should be empty array [].`;

    const url = "https://generativelanguage.googleapis.com/v1beta/models/gemini-2.5-flash:generateContent";
    const payload = {
      contents: [
        {
          role: "user",
          parts: [{ text: `${systemPrompt}\n\nUser Input: ${prompt}` }]
        }
      ],
      generationConfig: {
        responseMimeType: "application/json"
      }
    };

    const controller = new AbortController();
    const timeout = setTimeout(() => controller.abort(), 20000);
    let res;
    try {
      res = await fetch(url, {
        method: "POST",
        // Key in header, never in the URL/query string.
        headers: { "Content-Type": "application/json", "x-goog-api-key": key },
        body: JSON.stringify(payload),
        signal: controller.signal
      });
    } finally {
      clearTimeout(timeout);
    }

    if (!res.ok) {
      throw new Error(`Gemini HTTP error ${res.status}`);
    }

    const data = await res.json();
    const rawText = data && data.candidates && data.candidates[0] && data.candidates[0].content
      && data.candidates[0].content.parts && data.candidates[0].content.parts[0]
      && data.candidates[0].content.parts[0].text;
    if (rawText) {
      const parsed = JSON.parse(rawText);
      if (!parsed || typeof parsed.reply !== "string") throw new Error("Gemini reply malformed");
      parsed.tasks = Array.isArray(parsed.tasks)
        ? parsed.tasks.filter((t) => t && typeof t.title === "string" && t.title.trim())
        : [];
      return parsed;
    }
    throw new Error("Empty Gemini response");
  }

  parseLocalIndonesian(prompt) {
    const lower = prompt.toLowerCase();
    const tasks = [];

    // Check for breakdown commands: "pecahin", "breakdown", "bagi task"
    if (lower.includes("pecah") || lower.includes("breakdown") || lower.includes("bagi")) {
      const topic = prompt.replace(/(pecahin|breakdown|bagi|task|dong|cuy|tolong)/gi, "").trim() || "Projek";
      tasks.push(
        { title: `Riset & rancang alur: ${topic}`, priority: "high" },
        { title: `Eksekusi implementasi inti: ${topic}`, priority: "medium" },
        { title: `Testing & review checklist: ${topic}`, priority: "low" }
      );
      return {
        reply: `Siap Mr Wan. **"${topic}"** udah gw pecah jadi 3 sub-task dan langsung gw masukin ke to-do. Beresin yang prioritas tinggi dulu ya.`,
        tasks
      };
    }

    // Split multiple tasks by comma, "sama", "terus", "dan", "lalu", newlines, or numbered bullets
    const rawItems = prompt
      .replace(/^(masukin|tambahin|buatkan|catat|tuliskan|to-do|todo|task|tolong|cuy)\s*[:,\-]?\s*/i, "")
      .split(/(?:,|\bdan\b|\bsama\b|\bterus\b|\blalu\b|\n|\d+[\.\)])\s*/i)
      .map(s => s.trim())
      .filter(s => s.length > 2);

    if (rawItems.length > 0) {
      rawItems.forEach(item => {
        let priority = "medium";
        let cleaned = item;

        if (/\b(urgent|darurat|penting|harus|high|segera|cepat)\b/i.test(item)) {
          priority = "high";
          cleaned = item.replace(/\b(urgent|darurat|penting|harus|high|segera|cepat)\b/gi, "").trim();
        } else if (/\b(santai|low|nanti|kapan-kapan|ringan)\b/i.test(item)) {
          priority = "low";
          cleaned = item.replace(/\b(santai|low|nanti|kapan-kapan|ringan)\b/gi, "").trim();
        }

        // Capitalize first letter
        cleaned = cleaned.charAt(0).toUpperCase() + cleaned.slice(1);
        if (cleaned.length > 2) {
          tasks.push({ title: cleaned, priority });
        }
      });
    }

    if (tasks.length > 0) {
      const taskNames = tasks.map(t => `• ${t.title} [${t.priority.toUpperCase()}]`).join("\n");
      return {
        reply: `Beres Mr Wan, ${tasks.length} task udah gw masukin ke to-do:\n\n${taskNames}`,
        tasks
      };
    }

    const lastUser = [...this.memory].reverse().find((m) => m.role === "user" && m.text !== prompt);
    return {
      reply: lastUser
        ? `Gw di sini, Mr Wan. Tadi terakhir soal "${lastUser.text.slice(0, 60)}". Mau lanjut itu, atau tumpahin task baru aja, contoh: *masukin task: deploy jam 3 sore priority high, review PR, beli kopi*.`
        : "Halo Mr Wan, gw Wanna. Tumpahin aja tugasnya di sini, contoh: *masukin task: deploy jam 3 sore priority high, review PR, beli kopi*. Langsung gw catat ke to-do.",
      tasks: []
    };
  }
}

// Back-compat alias (old name)
export const CatAgent = WannaAgent;
