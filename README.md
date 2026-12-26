<div align="center">

<img src="src/cropped-notch.svg" alt="Nomad — pill notch di tepi atas layar" width="420">

# Nomad

**Notch desktop Windows yang gw gambar sendiri, ala Dynamic Island.**
Pill kecil di tepi atas layar gw, melebar jadi halaman pas gw hover.

![Windows](https://img.shields.io/badge/Windows-desktop-1a1a1a?style=flat-square)
![Tauri 2](https://img.shields.io/badge/Tauri-2-1a1a1a?style=flat-square)
![Rust](https://img.shields.io/badge/Rust-WebView2-1a1a1a?style=flat-square)
![Live](https://img.shields.io/badge/live%20di%20laptop%20gw-0.6.113%2Bg-e50914?style=flat-square)

[Download](#download) · [Halaman](#halaman) · [MVP](#mvp) · [Stack](#stack) ·
[Jalanin](#jalanin-dari-source) · [Struktur repo](#struktur-repo)

</div>

---

Gw bikin Nomad karena gw pengen notch di desktop Windows gw sendiri —
pill kecil yang tinggal di tepi atas layar, melebar jadi halaman pas gw
hover. Halamannya cuma kebuka lewat hover, bukan klik.

Desain visualnya gw gambar sendiri sebagai scene SVG (di Affinity), dan
target gw sederhana: UI-nya sedekat mungkin sama desain SVG asli gw
(target 99%), pakai ikon asli gw, bukan ikon gambar ulang.

## Download

| Platform | Get it |
|---|---|
| **Windows** | [Halaman release GitHub](https://github.com/bywanOS/Nomad/releases) — release publik terakhir di situ v0.6.11. Yang live di laptop gw sekarang 0.6.113+g, belum gw jadikan release publik. |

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

Di luar pill-nya ada **Nomades** — jendela tugas/catatan/kalender gw yang
terpisah dari notch, tampilannya List, Kanban, Calendar, Timeline.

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

- Gw belum berani bilang Nomad bebas freeze. Bukti live freeze-nya hilang
  dan murottal nggak skip itu masih gw tunggu, RAM pill-nya juga belum
  terbukti. Jadi jangan percaya klaim mulus dari siapa pun, termasuk gw,
  sebelum buktinya ada.
- Prototype `index.html` versi awal gw buat pakai Antigravity dan banyak
  bug-nya. Repo ini gw bangun ulang bersih di Tauri, cuma memakai ulang
  maksud desain gw sendiri — bukan menambal prototype lama.

<div align="center">

Trio gw: **Nomad–Caravan–Oasis** · [bywan.my.id](https://bywan.my.id)

</div>
