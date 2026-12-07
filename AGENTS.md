# NOMAD: project identity

NOMAD is a Windows desktop "notch" app (Dynamic Island style) that lives at the top edge of the screen. A small pill expands into pages on hover. Owner: Alwan Faiq, freelance designer (branding, motion, illustration). He wrote the visual design himself as SVG scenes (made in Affinity).

Language: talk to the owner in casual Indonesian. Code, comments, commit messages and docs in English.

## Goal
Ship an app whose UI matches the owner's SVG designs as close as possible (target: 99%), using his original icons, not redrawn ones. Pages open from the pill by hover only.

## Stack (decided)
- Tauri 2 (Rust backend + WebView2 frontend). Transparent, borderless, always-on-top window docked at the top center of the display.
- Frontend: plain HTML/CSS/JS or a light framework; no heavy UI kit. SVG-driven visuals.
- Windows integration via the `windows` crate (Win32 + WinRT). Expose features to the frontend as Tauri commands and events.

## Screens designed so far (SVG)
Idle: time and date; weather and time; prayer-time notification; time and lyric; time and prayer notification.
Pages: Home (media and lyrics), Dashboard (weather, quick toggles, quick apps), Health (water and eye relaxation), System, Note, Settings, Shelf, Task.

## Dashboard quick toggles
Mobile hotspot, Bluetooth, airplane mode, always awake (prevent sleep), screenshot, dark/light mode.

## MVP scope
Pill + Home (media) + Shelf + Todo + Pomodoro + Weather + System, plus idle variants. Everything else is later. See `docs/roadmap.md`.

## Known history
An earlier `index.html` prototype was built with Antigravity and had many bugs. Do not patch it blindly; rebuild cleanly in Tauri, reusing only the owner's own design intent. See `docs/known-issues.md`.

## Working agreements
- Read `.agents/rules/` before starting any task.
- Prefer small, verifiable steps. Run the app (`npm run tauri dev`) after each step and report what you observed.
- Ask the owner before changing the visual design. Never restyle SVG-derived elements.
