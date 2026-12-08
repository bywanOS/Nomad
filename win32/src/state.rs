// Persistent local state: one JSON file in %APPDATA%\NOMAD (Windows) or
// ~/.config/NOMAD. Replaces the Tauri build's localStorage. No fake seed
// data: a fresh install starts empty and honest.
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(default)]
pub struct Settings {
    pub mode: i32,            // 0 Notch, 1 Capsule, 2 Island
    pub position: i32,        // 0 left, 1 center, 2 right
    pub transparency: f32,    // 0..30 (%)
    pub radius: f32,
    pub accent: i32,
    pub theme: i32,
    pub time_format: i32,     // 0 "19.59", 1 "19:59", 2 12h, 3 seconds
    pub idle_left: i32,       // block ids, see ui
    pub idle_center: i32,
    pub idle_right: i32,
    pub hover_delay_ms: i32,
    pub away_line: bool,
    pub standby: bool,
    pub modules: [bool; 9],   // dashboard..agent visibility
    pub wave: bool,
    pub lyrics: bool,
    pub hud_volume: bool,
    pub media_controls: bool,
    pub prayer_city: String,
    pub prayer_method: String,
    pub adhan: bool,
    pub remind_before_min: i32,
    pub verse: bool,
    pub quran_surah: i32,
    pub quran_qari: i32,      // 0..5, equran.id 01..06
    pub quran_ayah: i32,      // ayat terakhir, buat lanjut
    pub qibla: bool,
    pub hijri: bool,
    pub water_target_ml: i32,
    pub water_interval_min: i32,
    pub bottle_ml: i32,
    pub focus_min: i32,
    pub break_min: i32,
    pub health_sound: bool,
    pub persona: i32,         // 0 Wanna, 1 ALLFAA
    pub agent_status_pill: bool,
    pub gemini_key: String,
    pub autostart: bool,
    pub always_on_top: bool,
    pub click_through_idle: bool,
    pub trim_memory: bool,
    pub scroll_pages: bool,
    pub greeting_lang: i32,
    pub address: String,
    pub day_progress: bool,
    pub clipboard_copy: bool,
    pub quota_rings: bool,
    pub keep_awake: bool,
    pub quick_toggles: [bool; 12], // toggle mana yang tampil di Dash
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            mode: 1, position: 1, transparency: 6.0, radius: 26.0, accent: 0, theme: 0,
            time_format: 0, idle_left: 0, idle_center: 1, idle_right: 7,
            hover_delay_ms: 350, away_line: true, standby: true,
            modules: [true; 9], wave: true, lyrics: true, hud_volume: true,
            media_controls: true, prayer_city: "Depok".into(), prayer_method: "Kemenag".into(),
            adhan: true, remind_before_min: 10, verse: true, quran_surah: 36, quran_qari: 4, quran_ayah: 1, qibla: true, hijri: true,
            water_target_ml: 2400, water_interval_min: 45, bottle_ml: 600,
            focus_min: 25, break_min: 5, health_sound: true,
            persona: 0, agent_status_pill: true, gemini_key: String::new(),
            autostart: false, always_on_top: true, click_through_idle: false,
            trim_memory: true, scroll_pages: false, greeting_lang: 0,
            address: "Mr Wan".into(), day_progress: true, clipboard_copy: true,
            quota_rings: true, keep_awake: false,
            quick_toggles: [true,true,true,true,true,true,false,false,false,false,false,false],
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct Task { pub title: String, pub done: bool, pub priority: i32, pub deadline: String }

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct Note { pub title: String, pub body: String }

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct ShelfItem { pub path: String, pub name: String, pub size: u64 }

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct ChatMsg { pub from_user: bool, pub text: String }

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct AppData {
    pub settings: Settings,
    pub tasks: Vec<Task>,
    pub notes: Vec<Note>,
    pub shelf: Vec<ShelfItem>,
    pub chats: Vec<ChatMsg>,
    pub water_ml: i32,
    pub water_date: String,
    pub pomodoro_done_today: i32,
    pub pomodoro_date: String,
    pub prayer_cache: Vec<String>,
    pub prayer_cache_date: String,
    pub prayer_cache_city: String,
}

pub fn data_dir() -> PathBuf {
    if let Ok(appdata) = std::env::var("APPDATA") {
        return PathBuf::from(appdata).join("NOMAD");
    }
    if let Ok(home) = std::env::var("HOME") {
        return PathBuf::from(home).join(".config").join("NOMAD");
    }
    PathBuf::from(".nomad")
}

pub fn data_path() -> PathBuf { data_dir().join("nomad.json") }

impl AppData {
    pub fn load() -> AppData {
        // Screenshot/review runs must not touch real data.
        if std::env::var("NOMAD_DEMO").is_ok() { return demo(); }
        let path = data_path();
        if let Ok(text) = std::fs::read_to_string(&path) {
            if let Ok(data) = serde_json::from_str::<AppData>(&text) { return data; }
        }
        AppData::default()
    }
    pub fn save(&self) {
        if std::env::var("NOMAD_DEMO").is_ok() { return; }
        let dir = data_dir();
        let _ = std::fs::create_dir_all(&dir);
        if let Ok(text) = serde_json::to_string_pretty(self) {
            let tmp = dir.join("nomad.json.tmp");
            if std::fs::write(&tmp, text).is_ok() { let _ = std::fs::rename(&tmp, data_path()); }
        }
    }
}

/// Labelled demo data, only for screenshot review (NOMAD_DEMO=1).
fn demo() -> AppData {
    let mut d = AppData::default();
    d.tasks = vec![
        Task { title: "Revisi logo klien".into(), done: false, priority: 2, deadline: "16.00".into() },
        Task { title: "Kirim invoice".into(), done: false, priority: 1, deadline: "".into() },
        Task { title: "Review carousel".into(), done: true, priority: 0, deadline: "".into() },
    ];
    d.notes = vec![Note { title: "Ide carousel".into(), body: "Hook, konsep, grid, warna, aplikasi.".into() }];
    d.water_ml = 1200;
    d.chats = vec![
        ChatMsg { from_user: true, text: "cek bagian ini ya, jangan numpuk.".into() },
        ChatMsg { from_user: false, text: "siap, bukti screenshot dan angkanya gw kirim.".into() },
    ];
    d
}
