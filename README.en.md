<div align="center">

<img src="src/cropped-notch.svg" alt="Nomad — the notch pill at the top edge of the screen" width="420">

# Nomad

**Notch On-Demand Application Desktop**

**A desktop notch for Windows, inspired by Dynamic Island.**
A small pill at the top edge of the screen that expands into pages on hover.

![Windows](https://img.shields.io/badge/Windows-desktop-1a1a1a?style=flat-square)
![Tauri 2](https://img.shields.io/badge/Tauri-2-1a1a1a?style=flat-square)
![Rust](https://img.shields.io/badge/Rust-WebView2-1a1a1a?style=flat-square)
![Live](https://img.shields.io/badge/live-0.6.113%2Bg-e50914?style=flat-square)

[Download](#download) · [Pages](#pages) · [MVP](#mvp) · [Stack](#stack) ·
[Running](#running-from-source) · [Repository structure](#repository-structure) ·
[Bahasa Indonesia](README.md)

</div>

---

Nomad (**Notch On-Demand Application Desktop**) is a notch for the Windows desktop — a small pill at the top edge
of the screen that expands into pages on hover. Pages open on hover
only, not on click.

The visual design was drawn as SVG scenes in Affinity. The target is
clear: an interface as close as possible to the original SVG design
(99% target), using the original icons rather than redrawn ones.

## Download

| Platform | Link |
|---|---|
| **Windows** | [GitHub releases page](https://github.com/bywanOS/Nomad/releases) — the latest public release there is v0.6.11. Build 0.6.113+g currently runs locally and has not been published as a public release yet. |

## Pages

**Idle** — what the pill shows while it rests:

| | | | | |
|---|---|---|---|---|
| Time & date | Weather & time | Prayer-time notification | Time & lyric | Time & prayer notification |

**Pages** — what opens when the pill expands:

| Page | Contents |
|---|---|
| **Home** | Media and lyrics |
| **Dashboard** | Weather, quick toggles, quick apps |
| **Health** | Water and eye relaxation |
| **System** | System information |
| **Note** | Notes |
| **Settings** | Settings |
| **Shelf** | File shelf |
| **Task** | Tasks |

Dashboard quick toggles: mobile hotspot, Bluetooth, airplane mode, always
awake (prevent sleep), screenshot, dark/light mode.

Beyond the pill there is **Nomades**, a separate task, note, and
calendar window, with List, Kanban, Calendar, and Timeline views.

## MVP

The MVP scope is **Pill + Home (media) + Shelf + Todo + Pomodoro + Weather
+ System**, plus the idle variants. The rest follows later.

## Stack

| Layer | Choice |
|---|---|
| Shell | **Tauri 2** — Rust backend + WebView2 frontend. Transparent, borderless, always-on-top window docked at the top center of the display |
| Frontend | Plain HTML/CSS/JS or a light framework, no heavy UI kit. SVG-driven visuals |
| Windows | The `windows` crate (Win32 + WinRT), exposed to the frontend as Tauri commands and events |

## Running from source

```bash
npm install
npm run tauri dev
```

Other scripts in [`package.json`](package.json): `npm run build` (vite
build), `npm run build:app` (tauri build without bundling), `npm run
bundle` (full tauri build).

## Repository structure

| Folder | Contents |
|---|---|
| [`src/`](src/) | Frontend: `index.html`, `workspace.html`, styles, js, and the original SVG design assets |
| [`src-tauri/`](src-tauri/) | Rust backend (Tauri 2) |
| [`docs/`](docs/) | Docs page (GitHub Pages) |
| [`scripts/`](scripts/) | Supporting scripts (including freeing ports before dev) |
| [`win32/`](win32/) | Win32 parts |
| [`AGENTS.md`](AGENTS.md) | Project identity and working agreements for agents |

## Limitations still being worked on

- There is no claim that Nomad is freeze-free. Live proof that the
  freeze is gone and that murottal playback no longer skips is still
  pending, and the pill's RAM usage is not yet proven by measurement.
- The first `index.html` prototype was built with Antigravity and had
  many bugs. This repository was rebuilt cleanly in Tauri, reusing only
  the original design intent — not patching the old prototype.

<div align="center">

Part of the **Nomad–Caravan–Oasis** trio · [bywan.my.id](https://bywan.my.id)

</div>
