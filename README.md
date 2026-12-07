# ⚡ Lightweight Notch (NotchFlow)

Aplikasi desktop *interactive top notch* ultra-ringan untuk Windows, terinspirasi oleh **Poni** (Notch for Windows). Dibangun menggunakan **Tauri v2** dan **Vanilla HTML/CSS/JavaScript (ES6+)** murni tanpa framework berat (React/Vue/Angular), menghasilkan konsumsi memori (RAM) yang sangat minim (< 30-40 MB) serta performa 60 FPS yang responsif.

---

## ✨ Fitur Utama

### 1. 🪟 Desain & Perilaku Window
- **Floating Top Notch:** Terletak di bagian atas tengah layar, menyerupai Dynamic Island / MacBook Notch.
- **Transparan & Borderless:** `decorations: false`, `transparent: true`, dan `shadow: false`.
- **Always on Top & Skip Taskbar:** `alwaysOnTop: true` (selalu melayang di atas jendela lain) dan `skipTaskbar: true` (tidak mengotori taskbar Windows).
- **Glassmorphism Modern:** Efek frosted glass (`backdrop-filter: blur(28px) saturate(180%)`), specular border reflection, dan ambient glow.
- **Smart Morphing:**
  - **Collapsed (Pill Notch):** Menampilkan jam real-time, status hardware lens/dot, live mini stats CPU/RAM, atau countdown Pomodoro saat berjalan.
  - **Expanded (Dashboard):** Melayang ke bawah secara mulus saat di-hover atau diklik, dengan tombol Pin (kunci terbuka) dan tombol collapse.

---

### 2. 🎛️ 5 Modul Widget Unggulan

| Widget | Keterangan Fitur |
|---|---|
| 🎵 **Media Player** | • Spinning vinyl record animation dengan glowing album backdrop.<br>• Real-time **Audio Spectrum Visualizer** berbasis Canvas HTML5.<br>• Built-in **Procedural Web Audio Synth** (bisa langsung memutar 4 preset lagu ambient/synthwave lofi tanpa perlu file MP3 eksternal!).<br>• Scrub bar interaktif, kontrol playback (Prev, Play/Pause, Next, Shuffle, Repeat), dan slider volume.<br>• Ticker judul lagu & equalizer animasi otomatis muncul di notch kecil saat collapsed. |
| ⏱️ **Pomodoro Timer** | • 3 mode fokus: **Focus (25m)**, **Short Break (5m)**, dan **Long Break (15m)**.<br>• Dial lingkaran SVG animasi dengan gradien warna menyala.<br>• Indikator siklus sesi (1 dari 4 sesi).<br>• Synthesized chime audio notification saat sesi selesai.<br>• **Sinkronisasi ke compact notch:** Saat timer berjalan dan notch tertutup, sisa waktu hitung mundur tetap terlihat di notch atas! |
| 📝 **Quick Notes** | • Manajemen multi-catatan yang disimpan otomatis ke `localStorage`.<br>• Toolbar pemformatan cepat (Bold, Bullet List, Timestamp, Checkbox).<br>• Live counter jumlah kata dan karakter.<br>• Tombol **1-Click Copy to Clipboard** dengan notifikasi toast. |
| ✅ **Task Manager** | • Input to-do cepat dengan dukungan tombol `Enter`.<br>• Tag prioritas: High (Merah), Medium (Kuning), Low (Hijau).<br>• Checkbox kustom dengan animasi coret (*strikethrough*).<br>• Filter kategori: All, Pending, Completed, serta progress bar persentase selesai. |
| 📊 **System Tracker** | • Integrasi backend native **Rust (sysinfo)** via perintah IPC Tauri `get_system_stats`.<br>• Monitor beban CPU (%) secara real-time dan jumlah core prosesor.<br>• Monitor memori RAM (Used GB / Total GB dan persentase).<br>• **Canvas Sparkline Graph:** Grafik tren performa CPU dan RAM selama 30 detik terakhir.<br>• Informasi OS, Hostname, dan Uptime sistem.<br>• Fallback otomatis untuk simulasi jika dijalankan di browser biasa (`npm run dev`). |

---

## 📁 Struktur Proyek

```text
Lightweight-notch/
├── Poni/                         # Repositori referensi asli Poni (cloned)
├── src/                          # Frontend Vanilla HTML/CSS/JS (Super Ringan)
│   ├── index.html                # Struktur layout UI notch collapsed & expanded
│   ├── styles/
│   │   ├── main.css              # Reset, typography, glassmorphism base, toast
│   │   ├── notch.css             # Bentuk notch, transisi morph, header bar
│   │   └── widgets.css           # Styling Media, Pomodoro, Notes, Tasks, System
│   └── js/
│       ├── app.js                # App lifecycle, hover/pin notch, tab switching
│       ├── media.js              # Synthesizer musik, audio visualizer, playlist
│       ├── pomodoro.js           # Pomodoro timer, progress SVG ring, chime
│       ├── notes.js              # Quick notes, auto-save, format tools, copy
│       ├── tasks.js              # Task manager, filter status, priority tags
│       ├── system.js             # Telemetri sistem, canvas history graph
│       └── tauri-bridge.js       # Safe Tauri v2 IPC bridge & window controls
├── src-tauri/                    # Backend Native Tauri v2 (Rust)
│   ├── Cargo.toml                # Dependencies: tauri v2, sysinfo, serde
│   ├── tauri.conf.json           # Window specs: transparent, decorations: false, alwaysOnTop
│   ├── build.rs                  # Build script Tauri
│   ├── capabilities/
│   │   └── default.json          # Izin IPC dan kontrol window
│   ├── src/
│   │   ├── main.rs               # Entrypoint Windows subsystem
│   │   └── lib.rs                # Handler perintah get_system_stats & app builder
│   └── icons/                    # Asset icon aplikasi
├── package.json                  # Script npm dan dev dependencies
├── vite.config.js                # Konfigurasi bundler Vite (HMR cepat)
└── README.md                     # Dokumentasi proyek
```

---

## 🚀 Cara Menjalankan

### Prasyarat:
1. **Node.js** (v18+)
2. **Rust & Cargo** (sudah terinstal pada sistem)

### 1. Mode Web Preview (Cepat & Langsung):
Untuk mencoba tampilan UI, animasi, dan semua widget di browser secara instan tanpa perlu kompilasi native:
```bash
npm run dev
```
Buka browser di `http://localhost:1420`.

### 2. Mode Desktop Native (Tauri v2):
Untuk menjalankan aplikasi notch desktop melayang transparan:
```bash
npm run tauri dev
```

### 3. Build Versi Produksi:
Untuk membuild file `.exe` mandiri yang siap didistribusikan:
```bash
npm run tauri build
```
Hasil build akan berada di `src-tauri/target/release/`.

---

## 💡 Navigasi & Pintasan
- **Hover ke Notch:** Membuka notch menjadi dashboard widget lengkap.
- **Mouse Keluar dari Notch:** Otomatis menyusut kembali ke notch kecil (jika tidak dipin).
- **Tombol Pin (📌):** Mengunci notch agar tetap terbuka permanen saat Anda ingin terus mencatat atau bekerja.
- **Drag Notch:** Drag area header atas (`data-tauri-drag-region`) untuk menggeser posisi window.
- **Tombol Minimize & Close:** Tersedia di pojok kanan atas header dashboard.
