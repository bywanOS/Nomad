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
    this.apiKey = localStorage.getItem(this.storageKey) || "";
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
      this.dom.apiKeyInput.value = this.apiKey;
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
        const val = this.dom.apiKeyInput.value.trim();
        this.apiKey = val;
        localStorage.setItem(this.storageKey, val);
        if (this._closeApiKeyModal) this._closeApiKeyModal();
        else this.dom.apiKeyModal.classList.add("hidden");
        this.showToast(val ? "Gemini API Key tersimpan, Mr Wan." : "API Key dihapus, gw pakai parser lokal.");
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

  async handleUserPrompt(customText = null) {
    const text = customText || (this.dom.input ? this.dom.input.value.trim() : "");
    if (!text) return;

    if (this.dom.input) this.dom.input.value = "";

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
    // If user provided a Gemini API Key, try calling Gemini 2.5 Flash
    if (this.apiKey) {
      try {
        return await this.callGeminiApi(prompt);
      } catch (e) {
        console.warn("[Wanna] Gemini API failed, falling back to local NLP parser:", e);
      }
    }

    // High quality local Indonesian rule-based NLP parser
    return this.parseLocalIndonesian(prompt);
  }

  async callGeminiApi(prompt) {
    const history = this.memory.slice(-8).map((m) => `${m.role === "user" ? "Mr Wan" : "Wanna"}: ${m.text}`).join("\n");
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

    const url = `https://generativelanguage.googleapis.com/v1beta/models/gemini-2.5-flash:generateContent?key=${this.apiKey}`;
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

    const res = await fetch(url, {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify(payload)
    });

    if (!res.ok) {
      throw new Error(`Gemini HTTP error ${res.status}`);
    }

    const data = await res.json();
    const rawText = data?.candidates?.[0]?.content?.parts?.[0]?.text;
    if (rawText) {
      return JSON.parse(rawText);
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
