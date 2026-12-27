<div align="center">

<img src="src/cropped-notch.svg" alt="Nomad — pill notch di tepi atas layar" width="420">

# Nomad

**Notch On-Demand Application Desktop**

**Notch desktop untuk Windows, terinspirasi Dynamic Island.**
Pill kecil di tepi atas layar yang melebar menjadi halaman saat di-hover.

![Windows](https://img.shields.io/badge/Windows-desktop-1a1a1a?style=flat-square)
![Tauri 2](https://img.shields.io/badge/Tauri-2-1a1a1a?style=flat-square)
![Rust](https://img.shields.io/badge/Rust-WebView2-1a1a1a?style=flat-square)
![Live](https://img.shields.io/badge/live-0.6.113%2Bg-e50914?style=flat-square)

[Unduh](#unduh) · [Halaman](#halaman) · [MVP](#mvp) · [Stack](#stack) ·
[Menjalankan](#menjalankan-dari-source) · [Struktur repo](#struktur-repo) ·
[English](README.en.md)

</div>

---

Nomad (**Notch On-Demand Application Desktop**) adalah notch untuk desktop Windows — pill kecil di tepi atas layar
yang melebar menjadi halaman saat di-hover. Halaman hanya terbuka lewat
hover, bukan klik.

Desain visualnya digambar sebagai scene SVG di Affinity. Targetnya
jelas: antarmuka sedekat mungkin dengan desain SVG aslinya (target 99%),
menggunakan ikon aslinya, bukan hasil gambar ulang.

## Unduh

| Platform | Tautan |
|---|---|
| **Windows** | [Halaman release GitHub](https://github.com/bywanOS/Nomad/releases) — release publik terakhir di situ v0.6.11. Build 0.6.113+g saat ini berjalan secara lokal dan belum diterbitkan sebagai release publik. |

## Halaman

**Idle** — tampilan saat pill dalam keadaan diam:

| | | | | |
|---|---|---|---|---|
| Waktu & tanggal | Cuaca & waktu | Notifikasi waktu salat | Waktu & lirik | Waktu & notifikasi salat |

**Pages** — halaman yang terbuka saat pill melebar:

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

Di luar pill terdapat **Nomades**, jendela tugas, catatan, dan kalender
yang terpisah dari notch, dengan tampilan List, Kanban, Calendar, dan
Timeline.

## MVP

Ruang lingkup MVP-nya: **Pill + Home (media) + Shelf + Todo + Pomodoro +
Weather + System**, plus varian idle. Sisanya menyusul.

## Stack

| Lapisan | Pilihan |
|---|---|
| Shell | **Tauri 2** — backend Rust + frontend WebView2. Window transparan, borderless, always-on-top, nempel di tengah atas layar |
| Frontend | HTML/CSS/JS polos atau framework ringan, tanpa UI kit berat. Visualnya digerakkan SVG |
| Windows | Crate `windows` (Win32 + WinRT), diekspos ke frontend sebagai Tauri commands dan events |

## Menjalankan dari source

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
| [`scripts/`](scripts/) | Script pendukung (termasuk membebaskan port sebelum dev) |
| [`win32/`](win32/) | Bagian Win32 |
| [`AGENTS.md`](AGENTS.md) | Identitas project dan kesepakatan kerja untuk agent |

## Batasan yang masih dikerjakan

- Belum ada klaim bahwa Nomad bebas freeze. Bukti live bahwa freeze
  sudah hilang dan murottal tidak ter-skip masih ditunggu, dan
  penggunaan RAM pill-nya belum terbukti terukur.
- Prototype `index.html` versi awal dibuat dengan Antigravity dan
  memiliki banyak bug. Repo ini dibangun ulang secara bersih di Tauri,
  hanya memakai ulang maksud desain awalnya — bukan menambal prototype
  lama.

<div align="center">

Bagian dari trio **Nomad–Caravan–Oasis** · [bywan.my.id](https://bywan.my.id)

</div>
