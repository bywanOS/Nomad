import { openWorkspaceWindow } from "./tauri-bridge.js";
/**
 * Task Manager (To-Do) Widget - Anti-Slop Premium Edition + Notion Workspace
 * Features:
 * - Direct inline task creation & editing
 * - Time / Deadline support (dueTime e.g. 14:00)
 * - Priority cycler (High, Medium, Low)
 * - Activity progress ring indicator
 * - Full Notion-style Task Workspace modal for bulk management, sorting, inline table editing
 * - LocalStorage persistence
 */

export class TaskManager {
  constructor(options = {}) {
    this.showToast = options.showToast || console.log;
    this.storageKey = "notchflow_tasks_data";
    this.currentFilter = "all";
    this.workspaceSearchQuery = "";
    this.workspaceFilter = "all";

    this.tasks = this.loadTasks();

    this.dom = {
      input: document.getElementById("task-title-input"),
      timeInput: document.getElementById("task-time-input"),
      priorityToggle: document.getElementById("task-priority-toggle"),
      btnAdd: document.getElementById("btn-add-task"),
      listContainer: document.getElementById("tasks-list-container"),
      filterBtns: document.querySelectorAll(".task-filter-btn"),
      completionText: document.getElementById("task-completion-text"),
      progressRing: document.getElementById("task-progress-ring"),
      progressPercent: document.getElementById("task-progress-percent"),
      btnClearCompleted: document.getElementById("btn-clear-completed"),
      btnAiShortcut: document.getElementById("btn-task-ai-shortcut"),
      btnOpenWorkspace: document.getElementById("btn-open-workspace"),
      workspaceModal: document.getElementById("task-workspace-modal"),
      workspaceCloseBtn: document.getElementById("btn-close-workspace"),
      workspaceSearchInput: document.getElementById("workspace-search-input"),
      workspaceTableBody: document.getElementById("workspace-table-body"),
      workspaceAddRowBtn: document.getElementById("btn-workspace-add-row"),
      workspaceFilterBtns: document.querySelectorAll(".workspace-filter-btn")
    };

    this.init();
  }

  init() {
    if (this.tasks.length === 0) {
      this.tasks = [
        { id: "1", title: "Review animasi pill & notch physics", priority: "high", dueTime: "10:00", completed: false, createdAt: Date.now() - 3600000 },
        { id: "2", title: "Coba Wanna: masukkan task dengan bahasa santai", priority: "medium", dueTime: "14:30", completed: false, createdAt: Date.now() - 1800000 },
        { id: "3", title: "Cek jadwal adzan & hitung mundur waktu shalat", priority: "low", dueTime: "18:00", completed: true, createdAt: Date.now() - 7200000 }
      ];
      this.saveTasks();
    }

    this.setupEventListeners();
    this.renderTasks();
  }

  setupEventListeners() {
    // Add task on button click or Enter key
    if (this.dom.btnAdd) {
      this.dom.btnAdd.addEventListener("click", () => this.addTask());
    }

    if (this.dom.input) {
      this.dom.input.addEventListener("keydown", (e) => {
        if (e.key === "Enter") {
          e.preventDefault();
          this.addTask();
        }
      });
    }

    // Interactive Priority Cycler Button
    const priorities = ["medium", "high", "low"];
    const labels = { high: "High", medium: "Medium", low: "Low" };
    if (this.dom.priorityToggle) {
      this.dom.priorityToggle.addEventListener("click", () => {
        const cur = this.dom.priorityToggle.dataset.priority || "medium";
        const next = priorities[(priorities.indexOf(cur) + 1) % priorities.length];
        this.dom.priorityToggle.dataset.priority = next;
        this.dom.priorityToggle.className = `priority-cycle-btn priority-${next}`;
        const lbl = this.dom.priorityToggle.querySelector(".p-label");
        if (lbl) lbl.textContent = labels[next];
      });
    }

    // Filter Buttons
    if (this.dom.filterBtns) {
      this.dom.filterBtns.forEach((btn) => {
        btn.addEventListener("click", (e) => {
          this.currentFilter = e.currentTarget.dataset.filter;
          this.dom.filterBtns.forEach((b) => b.classList.remove("active"));
          e.currentTarget.classList.add("active");
          this.renderTasks();
        });
      });
    }

    // Clear completed tasks
    if (this.dom.btnClearCompleted) {
      this.dom.btnClearCompleted.addEventListener("click", () => {
        const initialCount = this.tasks.length;
        this.tasks = this.tasks.filter((t) => !t.completed);
        if (this.tasks.length < initialCount) {
          this.saveTasks();
          this.renderTasks();
          this.showToast("Task selesai dibersihkan");
        }
      });
    }

    // AI shortcut button
    if (this.dom.btnAiShortcut) {
      this.dom.btnAiShortcut.addEventListener("click", () => {
        if (window.nomadApp) {
          window.nomadApp.setActiveTab("agent");
          const promptInput = document.getElementById("agent-prompt-input");
          if (promptInput) {
            promptInput.focus();
          }
        }
      });
    }

    // Notion Workspace Modal triggers
    if (this.dom.btnOpenWorkspace) {
      this.dom.btnOpenWorkspace.addEventListener("click", () => {
        this.openWorkspace();
      });
    }

    if (this.dom.workspaceCloseBtn) {
      this.dom.workspaceCloseBtn.addEventListener("click", () => {
        this.closeWorkspace();
      });
    }

    if (this.dom.workspaceSearchInput) {
      this.dom.workspaceSearchInput.addEventListener("input", (e) => {
        this.workspaceSearchQuery = e.target.value.toLowerCase().trim();
        this.renderWorkspaceTable();
      });
    }

    if (this.dom.workspaceFilterBtns) {
      this.dom.workspaceFilterBtns.forEach((btn) => {
        btn.addEventListener("click", (e) => {
          this.workspaceFilter = e.currentTarget.dataset.filter;
          this.dom.workspaceFilterBtns.forEach((b) => b.classList.remove("active"));
          e.currentTarget.classList.add("active");
          this.renderWorkspaceTable();
        });
      });
    }

    if (this.dom.workspaceAddRowBtn) {
      this.dom.workspaceAddRowBtn.addEventListener("click", () => {
        this.addWorkspaceRow();
      });
    }

    // Close on backdrop click or ESC
    if (this.dom.workspaceModal) {
      this.dom.workspaceModal.addEventListener("click", (e) => {
        if (e.target === this.dom.workspaceModal) {
          this.closeWorkspace();
        }
      });
    }

    document.addEventListener("keydown", (e) => {
      if (e.key === "Escape" && this.dom.workspaceModal && !this.dom.workspaceModal.classList.contains("hidden")) {
        this.closeWorkspace();
      }
    });

    window.addEventListener("storage", () => {
      this.tasks = this.loadTasks();
      this.renderTasks();
    });
  }

  loadTasks() {
    try {
      const raw = localStorage.getItem(this.storageKey);
      if (raw) return JSON.parse(raw);
    } catch (e) {
      console.warn("Failed to load tasks:", e);
    }
    return [];
  }

  saveTasks() {
    try {
      localStorage.setItem(this.storageKey, JSON.stringify(this.tasks));
      window.dispatchEvent(new Event("storage"));
    } catch (e) {
      console.warn("Failed to save tasks:", e);
    }
  }

  addTask(customTitle = null, customPriority = null, customDueTime = null) {
    const title = customTitle || (this.dom.input ? this.dom.input.value.trim() : "");
    if (!title) return;

    let priority = customPriority;
    if (!priority && this.dom.priorityToggle) {
      priority = this.dom.priorityToggle.dataset.priority || "medium";
    }

    let dueTime = customDueTime;
    if (dueTime === null && this.dom.timeInput) {
      dueTime = this.dom.timeInput.value.trim();
    }

    const newTask = {
      id: Date.now().toString() + Math.random().toString(36).substr(2, 4),
      title,
      priority: priority || "medium",
      dueTime: dueTime || "",
      completed: false,
      createdAt: Date.now()
    };

    this.tasks.unshift(newTask);
    if (this.dom.input) this.dom.input.value = "";
    if (this.dom.timeInput) this.dom.timeInput.value = "";

    this.saveTasks();
    this.renderTasks();
    this.showToast("Task berhasil ditambahkan");
  }

  toggleTask(id) {
    const task = this.tasks.find((t) => t.id === id);
    if (task) {
      task.completed = !task.completed;
      this.saveTasks();
      this.renderTasks();
      this.renderWorkspaceTable();
    }
  }

  deleteTask(id) {
    this.tasks = this.tasks.filter((t) => t.id !== id);
    this.saveTasks();
    this.renderTasks();
    this.renderWorkspaceTable();
  }

  editTask(id, newTitle) {
    const trimmed = (newTitle || "").trim();
    if (!trimmed) return;
    const task = this.tasks.find((t) => t.id === id);
    if (task && task.title !== trimmed) {
      task.title = trimmed;
      this.saveTasks();
      this.renderTasks();
      this.renderWorkspaceTable();
    }
  }

  setTaskTime(id, newTime) {
    const task = this.tasks.find((t) => t.id === id);
    if (task) {
      task.dueTime = newTime || "";
      this.saveTasks();
      this.renderTasks();
      this.renderWorkspaceTable();
    }
  }

  cycleTaskPriority(id) {
    const priorities = ["low", "medium", "high"];
    const task = this.tasks.find((t) => t.id === id);
    if (task) {
      const idx = priorities.indexOf(task.priority);
      task.priority = priorities[(idx + 1) % priorities.length];
      this.saveTasks();
      this.renderTasks();
      this.renderWorkspaceTable();
    }
  }

  renderTasks() {
    if (!this.dom.listContainer) return;
    this.dom.listContainer.innerHTML = "";

    let filtered = this.tasks;
    if (this.currentFilter === "pending") {
      filtered = this.tasks.filter((t) => !t.completed);
    } else if (this.currentFilter === "completed") {
      filtered = this.tasks.filter((t) => t.completed);
    }

    if (filtered.length === 0) {
      const emptyEl = document.createElement("div");
      emptyEl.className = "tasks-empty-state";
      emptyEl.innerHTML = `
        <svg width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="rgba(255,255,255,0.2)" stroke-width="1.8">
          <polyline points="9 11 12 14 22 4"/><path d="M21 12v7a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h11"/>
        </svg>
        <span style="font-size: 10px; color: rgba(255,255,255,0.4); margin-top: 6px;">
          ${this.currentFilter === "completed" ? "Belum ada task selesai" : "Semua to-do selesai! Mantap cuy."}
        </span>
      `;
      this.dom.listContainer.appendChild(emptyEl);
    } else {
      filtered.forEach((task) => {
        const item = document.createElement("div");
        item.className = `task-card ${task.completed ? "task-completed" : ""} priority-${task.priority || "medium"}`;

        // Checkbox button
        const checkBtn = document.createElement("button");
        checkBtn.className = `task-checkbox-custom ${task.completed ? "checked" : ""}`;
        checkBtn.setAttribute("type", "button");
        checkBtn.setAttribute("aria-label", "Tandai selesai");
        checkBtn.innerHTML = task.completed
          ? `<svg width="9" height="9" viewBox="0 0 24 24" fill="none" stroke="#000000" stroke-width="3.5" stroke-linecap="round" stroke-linejoin="round"><polyline points="20 6 9 17 4 12"/></svg>`
          : "";
        checkBtn.addEventListener("click", (e) => {
          e.stopPropagation();
          this.toggleTask(task.id);
        });

        // Content area
        const contentBox = document.createElement("div");
        contentBox.className = "task-content-box";

        const titleText = document.createElement("span");
        titleText.className = "task-title-text";
        titleText.textContent = task.title;
        titleText.title = "Klik untuk edit langsung";
        titleText.addEventListener("click", (e) => {
          e.stopPropagation();
          const input = document.createElement("input");
          input.type = "text";
          input.className = "task-title-inline-edit";
          input.value = task.title;

          const saveEdit = () => {
            const val = input.value.trim();
            if (val && val !== task.title) {
              this.editTask(task.id, val);
            } else {
              this.renderTasks();
            }
          };

          input.addEventListener("keydown", (evt) => {
            if (evt.key === "Enter") {
              input.blur();
            } else if (evt.key === "Escape") {
              input.value = task.title;
              this.renderTasks();
            }
          });

          input.addEventListener("blur", saveEdit);

          contentBox.replaceChild(input, titleText);
          input.focus();
          input.select();
        });

        contentBox.appendChild(titleText);

        // Due time tag if exists
        if (task.dueTime) {
          const timeBadge = document.createElement("span");
          timeBadge.className = "task-time-badge";
          timeBadge.innerHTML = `<svg width="8" height="8" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.5"><circle cx="12" cy="12" r="10"/><polyline points="12 6 12 12 16 14"/></svg> ${task.dueTime}`;
          timeBadge.title = "Klik untuk atur jam";
          timeBadge.addEventListener("click", (e) => {
            e.stopPropagation();
            const timeInp = document.createElement("input");
            timeInp.type = "time";
            timeInp.className = "task-time-inline-edit";
            timeInp.value = task.dueTime || "12:00";
            timeInp.addEventListener("change", () => {
              this.setTaskTime(task.id, timeInp.value);
            });
            timeInp.addEventListener("blur", () => {
              this.renderTasks();
            });
            contentBox.replaceChild(timeInp, timeBadge);
            timeInp.focus();
            if (timeInp.showPicker) {
              try { timeInp.showPicker(); } catch (err) {}
            }
          });
          contentBox.appendChild(timeBadge);
        }

        // Priority Badge
        const pBadge = document.createElement("button");
        pBadge.className = `task-card-priority-badge badge-${task.priority || "medium"}`;
        pBadge.textContent = task.priority ? task.priority.toUpperCase() : "MED";
        pBadge.title = "Klik untuk ubah prioritas";
        pBadge.addEventListener("click", (e) => {
          e.stopPropagation();
          this.cycleTaskPriority(task.id);
        });

        // Delete button
        const delBtn = document.createElement("button");
        delBtn.className = "task-delete-btn";
        delBtn.setAttribute("type", "button");
        delBtn.innerHTML = `✕`;
        delBtn.title = "Hapus task";
        delBtn.addEventListener("click", (e) => {
          e.stopPropagation();
          this.deleteTask(task.id);
        });

        item.appendChild(checkBtn);
        item.appendChild(contentBox);
        item.appendChild(pBadge);
        item.appendChild(delBtn);

        this.dom.listContainer.appendChild(item);
      });
    }

    this.updateStats();
  }

  updateStats() {
    const total = this.tasks.length;
    const completed = this.tasks.filter((t) => t.completed).length;
    const pct = total === 0 ? 0 : Math.round((completed / total) * 100);

    if (this.dom.completionText) {
      this.dom.completionText.textContent = `${completed}/${total} selesai`;
    }

    if (this.dom.progressPercent) {
      this.dom.progressPercent.textContent = `${pct}%`;
    }

    if (this.dom.progressRing) {
      const radius = 18;
      const circumference = 2 * Math.PI * radius;
      this.dom.progressRing.style.strokeDasharray = `${circumference} ${circumference}`;
      const offset = circumference - (pct / 100) * circumference;
      this.dom.progressRing.style.strokeDashoffset = offset;
    }
  }

  // ================= NOTION WORKSPACE SYSTEM =================
  openWorkspace() {
    openWorkspaceWindow();
  }

  closeWorkspace() {
    if (!this.dom.workspaceModal) return;
    this.dom.workspaceModal.classList.add("hidden");
    this.renderTasks();
  }

  addWorkspaceRow() {
    this.addTask("Task baru tanpa judul", "medium", "");
    this.renderWorkspaceTable();
  }

  renderWorkspaceTable() {
    if (!this.dom.workspaceTableBody) return;
    this.dom.workspaceTableBody.innerHTML = "";

    let list = this.tasks;

    if (this.workspaceFilter === "pending") {
      list = list.filter((t) => !t.completed);
    } else if (this.workspaceFilter === "completed") {
      list = list.filter((t) => t.completed);
    }

    if (this.workspaceSearchQuery) {
      list = list.filter((t) => t.title.toLowerCase().includes(this.workspaceSearchQuery));
    }

    if (list.length === 0) {
      const emptyRow = document.createElement("tr");
      emptyRow.innerHTML = `<td colspan="5" style="text-align: center; color: rgba(255,255,255,0.3); padding: 18px; font-size: 11px;">Tidak ada task yang cocok</td>`;
      this.dom.workspaceTableBody.appendChild(emptyRow);
      return;
    }

    list.forEach((task) => {
      const row = document.createElement("tr");
      row.className = `ws-row ${task.completed ? "ws-completed" : ""}`;

      // Checkbox cell
      const tdCheck = document.createElement("td");
      tdCheck.style.width = "36px";
      tdCheck.style.textAlign = "center";
      const cb = document.createElement("input");
      cb.type = "checkbox";
      cb.checked = task.completed;
      cb.className = "ws-checkbox";
      cb.addEventListener("change", () => this.toggleTask(task.id));
      tdCheck.appendChild(cb);

      // Title cell (inline editable)
      const tdTitle = document.createElement("td");
      tdTitle.className = "ws-title-cell";
      const titleSpan = document.createElement("span");
      titleSpan.contentEditable = "true";
      titleSpan.className = "ws-editable-title";
      titleSpan.textContent = task.title;
      titleSpan.addEventListener("blur", (e) => {
        this.editTask(task.id, e.target.textContent);
      });
      titleSpan.addEventListener("keydown", (e) => {
        if (e.key === "Enter") {
          e.preventDefault();
          titleSpan.blur();
        }
      });
      tdTitle.appendChild(titleSpan);

      // Time / Deadline cell
      const tdTime = document.createElement("td");
      tdTime.style.width = "90px";
      const timeInp = document.createElement("input");
      timeInp.type = "time";
      timeInp.className = "ws-time-input";
      timeInp.value = task.dueTime || "";
      timeInp.addEventListener("change", (e) => {
        this.setTaskTime(task.id, e.target.value);
      });
      tdTime.appendChild(timeInp);

      // Priority cell
      const tdPriority = document.createElement("td");
      tdPriority.style.width = "80px";
      const pBtn = document.createElement("button");
      pBtn.className = `ws-p-badge badge-${task.priority || "medium"}`;
      pBtn.textContent = (task.priority || "med").toUpperCase();
      pBtn.addEventListener("click", () => {
        this.cycleTaskPriority(task.id);
      });
      tdPriority.appendChild(pBtn);

      // Delete cell
      const tdDel = document.createElement("td");
      tdDel.style.width = "36px";
      tdDel.style.textAlign = "center";
      const delBtn = document.createElement("button");
      delBtn.className = "ws-del-btn";
      delBtn.innerHTML = "✕";
      delBtn.addEventListener("click", () => this.deleteTask(task.id));
      tdDel.appendChild(delBtn);

      row.appendChild(tdCheck);
      row.appendChild(tdTitle);
      row.appendChild(tdTime);
      row.appendChild(tdPriority);
      row.appendChild(tdDel);

      this.dom.workspaceTableBody.appendChild(row);
    });
  }
}
