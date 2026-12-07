import { iconSvg } from "./icons.js";
const STORAGE_KEY = "notchflow_tasks_data";
let tasks = [];
let currentFilter = "all";
let searchQuery = "";

function loadTasks() {
  try {
    const raw = localStorage.getItem(STORAGE_KEY);
    if (raw) tasks = JSON.parse(raw);
    else tasks = [];
  } catch (e) {
    tasks = [];
  }
}

function saveTasks() {
  try {
    localStorage.setItem(STORAGE_KEY, JSON.stringify(tasks));
    window.dispatchEvent(new Event("storage"));
  } catch (e) {
    console.warn("saveTasks error:", e);
  }
}

function render() {
  const tbody = document.getElementById("ws-table-body");
  if (!tbody) return;
  tbody.innerHTML = "";

  let filtered = tasks;
  if (currentFilter === "pending") filtered = filtered.filter(t => !t.completed);
  if (currentFilter === "completed") filtered = filtered.filter(t => t.completed);

  if (searchQuery) {
    filtered = filtered.filter(t => (t.title || "").toLowerCase().includes(searchQuery));
  }

  if (filtered.length === 0) {
    const tr = document.createElement("tr");
    tr.innerHTML = `<td colspan="5" style="text-align: center; padding: 48px; color: rgba(255,255,255,0.3); font-size: 12px;">Tidak ada to-do yang cocok</td>`;
    tbody.appendChild(tr);
  } else {
    filtered.forEach(task => {
      const tr = document.createElement("tr");
      tr.className = `ws-row ${task.completed ? "completed" : ""}`;

      // Checkbox
      const tdCheck = document.createElement("td");
      tdCheck.style.textAlign = "center";
      const checkBtn = document.createElement("button");
      checkBtn.type = "button";
      checkBtn.className = `ws-check-btn ${task.completed ? "checked" : ""}`;
      checkBtn.innerHTML = task.completed
        ? `<svg width="10" height="10" viewBox="0 0 24 24" fill="none" stroke="#000000" stroke-width="3.5" stroke-linecap="round" stroke-linejoin="round"><polyline points="20 6 9 17 4 12"/></svg>`
        : "";
      checkBtn.onclick = () => {
        task.completed = !task.completed;
        saveTasks();
        render();
      };
      tdCheck.appendChild(checkBtn);

      // Title - Inline Editing (Zero prompts!)
      const tdTitle = document.createElement("td");
      const titleSpan = document.createElement("span");
      titleSpan.className = "ws-title-cell";
      titleSpan.textContent = task.title;
      titleSpan.title = "Klik untuk edit langsung";
      titleSpan.onclick = () => {
        const input = document.createElement("input");
        input.type = "text";
        input.className = "ws-inline-input";
        input.value = task.title;

        const commit = () => {
          const val = input.value.trim();
          if (val && val !== task.title) {
            task.title = val;
            saveTasks();
          }
          render();
        };

        input.onkeydown = (e) => {
          if (e.key === "Enter") input.blur();
          else if (e.key === "Escape") render();
        };
        input.onblur = commit;

        tdTitle.innerHTML = "";
        tdTitle.appendChild(input);
        input.focus();
        input.select();
      };
      tdTitle.appendChild(titleSpan);

      // Deadline (time)
      const tdDue = document.createElement("td");
      const dueInput = document.createElement("input");
      dueInput.type = "time";
      dueInput.className = "ws-time-input";
      dueInput.value = task.dueTime || "";
      dueInput.onchange = (e) => {
        task.dueTime = e.target.value;
        saveTasks();
      };
      tdDue.appendChild(dueInput);

      // Priority pill
      const tdPri = document.createElement("td");
      const priBtn = document.createElement("button");
      priBtn.type = "button";
      const pri = (task.priority || "medium").toLowerCase();
      priBtn.className = `ws-badge ws-badge-${pri}`;
      priBtn.textContent = pri.toUpperCase();
      priBtn.title = "Klik untuk ganti prioritas";
      priBtn.onclick = () => {
        const cycle = { low: "medium", medium: "high", high: "low" };
        task.priority = cycle[pri] || "medium";
        saveTasks();
        render();
      };
      tdPri.appendChild(priBtn);

      // Delete action
      const tdDel = document.createElement("td");
      tdDel.style.textAlign = "center";
      const delBtn = document.createElement("button");
      delBtn.type = "button";
      delBtn.className = "ws-btn-del";
      delBtn.innerHTML = iconSvg("x", 11);
      delBtn.title = "Hapus task ini";
      delBtn.onclick = () => {
        tasks = tasks.filter(t => t.id !== task.id);
        saveTasks();
        render();
      };
      tdDel.appendChild(delBtn);

      tr.appendChild(tdCheck);
      tr.appendChild(tdTitle);
      tr.appendChild(tdDue);
      tr.appendChild(tdPri);
      tr.appendChild(tdDel);

      tbody.appendChild(tr);
    });
  }

  updateFooter();
}

function updateFooter() {
  const total = tasks.length;
  const completed = tasks.filter(t => t.completed).length;
  const pct = total === 0 ? 0 : Math.round((completed / total) * 100);

  const statEl = document.getElementById("ws-stat-text");
  const fillEl = document.getElementById("ws-progress-fill");
  if (statEl) statEl.textContent = `${completed} dari ${total} selesai (${pct}%)`;
  if (fillEl) fillEl.style.width = `${pct}%`;
}

function addNewRow() {
  const newTask = {
    id: Date.now().toString() + Math.random().toString(36).substr(2, 4),
    title: "Task Baru",
    priority: "medium",
    dueTime: "",
    completed: false,
    createdAt: Date.now()
  };
  tasks.unshift(newTask);
  saveTasks();
  render();

  const firstTitleCell = document.querySelector("#ws-table-body .ws-title-cell");
  if (firstTitleCell) {
    firstTitleCell.click();
  }
}

document.addEventListener("DOMContentLoaded", () => {

  const btnAdd = document.getElementById("btn-add-row");
  if (btnAdd) btnAdd.onclick = addNewRow;

  const btnExport = document.getElementById("btn-ws-export");
  if (btnExport) {
    btnExport.onclick = () => {
      // Local JSON backup download (cloud sync removed).
      const blob = new Blob([JSON.stringify(tasks, null, 2)], { type: "application/json" });
      const a = document.createElement("a");
      a.href = URL.createObjectURL(blob);
      a.download = "nomad-tasks-backup.json";
      a.click();
      URL.revokeObjectURL(a.href);
    };
  }

  const searchInput = document.getElementById("ws-search-input");
  if (searchInput) {
    searchInput.oninput = (e) => {
      searchQuery = e.target.value.toLowerCase().trim();
      render();
    };
  }

  document.querySelectorAll(".ws-filter-btn:not(#btn-ws-export)").forEach(btn => {
    btn.onclick = () => {
      document.querySelectorAll(".ws-filter-btn:not(#btn-ws-export)").forEach(b => b.classList.remove("active"));
      btn.classList.add("active");
      currentFilter = btn.dataset.filter;
      render();
    };
  });

  window.addEventListener("storage", () => {
    loadTasks();
    render();
  });

  loadTasks();
  render();
});
