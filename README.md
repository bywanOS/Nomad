<div align="center">

<img src="src/cropped-notch.svg" alt="Nomad — pill notch di tepi atas layar" width="420">

# Nomad

**Notch desktop Windows ala Dynamic Island.**
Pill kecil di tepi atas layar, melebar jadi halaman pas di-hover.

![Windows](https://img.shields.io/badge/Windows-desktop-1a1a1a?style=flat-square)
![Tauri 2](https://img.shields.io/badge/Tauri-2-1a1a1a?style=flat-square)
![Rust](https://img.shields.io/badge/Rust-WebView2-1a1a1a?style=flat-square)
[![Release](https://img.shields.io/badge/release-v0.6.11-e50914?style=flat-square)](https://github.com/bywanOS/Nomad/releases/latest)

[Download](#download) · [Halaman](#halaman) · [MVP](#mvp) · [Stack](#stack) ·
[Jalanin](#jalanin-dari-source) · [Struktur repo](#struktur-repo)

</div>

---

Nomad adalah app **"notch" desktop Windows** (gaya Dynamic Island) yang
tinggal di tepi atas layar. Pill kecilnya melebar jadi halaman pas
di-hover — halaman cuma kebuka lewat hover, bukan klik.

Desain visualnya digambar sendiri oleh pemiliknya sebagai scene SVG (di
Affinity), dan target app ini sederhana: UI yang sedekat mungkin sama
desain SVG aslinya (target 99%), pakai ikon aslinya, bukan ikon gambar
ulang.

## Download

| Platform | Get it |
|---|---|
| **Windows** | [NOMAD-setup-0.6.11.msi](https://github.com/bywanOS/Nomad/releases/download/v0.6.11/NOMAD-setup-0.6.11.msi) — installer dari [release v0.6.11](https://github.com/bywanOS/Nomad/releases/tag/v0.6.11) |

## Halaman

**Idle** — yang tampil pas pill lagi diam:

| | | | | |
|---|---|---|---|---|
| Waktu & tanggal | Cuaca & waktu | Notifikasi waktu salat | Waktu & lirik | Waktu & notifikasi salat |

**Pages** — yang kebuka pas pill melebar:

| Halaman | Isinya |
|---|---|
| **Home** | Media dan lirik |
| **Dashboard** | Cuaca, quick toggles, quick apps |
| **Health** | Air dan relaksasi mata |
| **System** | Info sistem |
| **Note** | Catatan |
| **Settings** | Pengaturan |
| **Shelf** | Rak file |
| **Task** | Tugas |

Quick toggles di Dashboard: mobile hotspot, Bluetooth, airplane mode,
always awake (cegah sleep), screenshot, dark/light mode.

## MVP

Ruang lingkup MVP-nya: **Pill + Home (media) + Shelf + Todo + Pomodoro +
Weather + System**, plus varian idle. Sisanya menyusul.

## Stack

| Lapisan | Pilihan |
|---|---|
| Shell | **Tauri 2** — backend Rust + frontend WebView2. Window transparan, borderless, always-on-top, nempel di tengah atas layar |
| Frontend | HTML/CSS/JS polos atau framework ringan, tanpa UI kit berat. Visualnya digerakkan SVG |
| Windows | Crate `windows` (Win32 + WinRT), diekspos ke frontend sebagai Tauri commands dan events |

## Jalanin dari source

```bash
npm install
npm run tauri dev
```

Script lain di [`package.json`](package.json): `npm run build` (vite build),
`npm run build:app` (tauri build tanpa bundle), `npm run bundle`
(tauri build penuh).

## Struktur repo

| Folder | Isinya |
|---|---|
| [`src/`](src/) | Frontend: `index.html`, `workspace.html`, styles, js, dan aset SVG desain aslinya |
| [`src-tauri/`](src-tauri/) | Backend Rust (Tauri 2) |
| [`docs/`](docs/) | Halaman docs (GitHub Pages) |
| [`scripts/`](scripts/) | Script pendukung (termasuk bebasin port sebelum dev) |
| [`win32/`](win32/) | Bagian Win32 |
| [`AGENTS.md`](AGENTS.md) | Identitas project dan kesepakatan kerja buat agent |

## Catatan jujur

Prototype `index.html` versi awal dibuat pakai Antigravity dan banyak
bug-nya. Repo ini dibangun ulang bersih di Tauri, cuma memakai ulang maksud
desain pemiliknya — bukan menambal prototype lama.

<div align="center">

Bagian dari trio **Nomad–Caravan–Oasis** · [bywan.my.id](https://bywan.my.id)

</div>
