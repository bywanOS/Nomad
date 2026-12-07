use std::sync::Mutex;
use sysinfo::System;
use tauri::{
    menu::{MenuBuilder, MenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    Manager, PhysicalPosition, PhysicalSize, Position, State,
};

#[derive(serde::Serialize, serde::Deserialize, Clone, Debug)]
pub struct BatteryStatus {
    /// None when there is no battery or the reading failed.
    pub percentage: Option<u8>,
    pub is_charging: bool,
    pub has_battery: bool,
    pub ac_line: bool,
    /// False when the OS reading itself failed (unknown, not fake).
    pub available: bool,
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Debug)]
pub struct WifiStatus {
    pub connected: bool,
    /// None when connected but signal strength was not reported.
    pub signal: Option<u32>,
    pub level: u8,
    pub ssid: String,
    /// False when the reading failed/timed out (unknown, not fake).
    pub available: bool,
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Debug)]
pub struct MediaSessionInfo {
    pub is_active: bool,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub source_app: String,
    pub is_playing: bool,
    /// SMTC timeline position/duration in seconds (0 = not reported).
    pub position_sec: f64,
    pub duration_sec: f64,
    pub can_seek: bool,
}

impl MediaSessionInfo {
    fn inactive() -> Self {
        MediaSessionInfo {
            is_active: false,
            title: String::new(),
            artist: String::new(),
            album: String::new(),
            source_app: String::new(),
            is_playing: false,
            position_sec: 0.0,
            duration_sec: 0.0,
            can_seek: false,
        }
    }
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Debug)]
pub struct ShelfFile {
    pub path: String,
    pub name: String,
    pub size: u64,
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Debug)]
pub struct SystemStats {
    pub total_memory: u64,
    pub used_memory: u64,
    pub cpu_usage: f32,
    pub cpu_count: usize,
    pub os_name: String,
    pub hostname: String,
    pub uptime: u64,
    pub battery: BatteryStatus,
    pub disk_free: u64,
    pub disk_total: u64,
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Debug)]
pub struct VolumeStatus {
    /// Master volume 0.0..=1.0
    pub level: f32,
    /// Master volume 0..=100
    pub percent: u8,
    pub muted: bool,
    pub available: bool,
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Debug)]
pub struct BrightnessStatus {
    /// Internal-panel brightness 0..=100, None when the panel does not
    /// expose WMI brightness (most external monitors).
    pub percent: Option<u8>,
    pub available: bool,
}

pub struct AppState {
    pub sys: Mutex<System>,
}

#[repr(C)]
#[derive(Default, Debug, Clone, Copy)]
struct Win32SystemPowerStatus {
    ac_line_status: u8,
    battery_flag: u8,
    battery_life_percent: u8,
    system_status_flag: u8,
    battery_life_time: u32,
    battery_full_life_time: u32,
}

#[cfg(target_os = "windows")]
fn fetch_battery_status() -> BatteryStatus {
    unsafe {
        #[link(name = "kernel32")]
        extern "system" {
            fn GetSystemPowerStatus(lpSystemPowerStatus: *mut Win32SystemPowerStatus) -> i32;
        }

        let mut status = Win32SystemPowerStatus::default();
        if GetSystemPowerStatus(&mut status) != 0 {
            let has_battery = status.battery_flag != 128 && status.battery_life_percent <= 100;
            let is_charging = has_battery && (status.battery_flag & 8) != 0;
            let percentage = if has_battery {
                Some(status.battery_life_percent)
            } else {
                None
            };
            let ac_line = status.ac_line_status == 1;

            return BatteryStatus {
                percentage,
                is_charging,
                has_battery,
                ac_line,
                available: true,
            };
        }
    }

    BatteryStatus {
        percentage: None,
        is_charging: false,
        has_battery: false,
        ac_line: false,
        available: false,
    }
}

#[cfg(not(target_os = "windows"))]
fn fetch_battery_status() -> BatteryStatus {
    BatteryStatus {
        percentage: None,
        is_charging: false,
        has_battery: false,
        ac_line: false,
        available: false,
    }
}

#[cfg(target_os = "windows")]
fn send_media_key(key: u8) {
    unsafe {
        #[link(name = "user32")]
        extern "system" {
            fn keybd_event(bVk: u8, bScan: u8, dwFlags: u32, dwExtraInfo: usize);
        }
        keybd_event(key, 0, 0, 0);
        keybd_event(key, 0, 2, 0); // 2 = KEYEVENTF_KEYUP
    }
}

fn log_debug(msg: &str) {
    use std::io::Write;
    let path = std::env::temp_dir().join("nomad_debug.log");
    if let Ok(mut file) = std::fs::OpenOptions::new().create(true).append(true).open(path) {
        let _ = writeln!(file, "[{}] {}", std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs(), msg);
    }
}

#[tauri::command]
fn get_battery_status() -> BatteryStatus {
    let status = fetch_battery_status();
    log_debug(&format!("get_battery_status called: pct={:?}, charging={}, has_bat={}", status.percentage, status.is_charging, status.has_battery));
    status
}

#[cfg(target_os = "windows")]
fn fetch_wifi_status() -> WifiStatus {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x08000000;

    let output = std::process::Command::new("netsh")
        .args(&["wlan", "show", "interfaces"])
        .creation_flags(CREATE_NO_WINDOW)
        .output();

    if let Ok(out) = output {
        let text = String::from_utf8_lossy(&out.stdout);
        let mut signal_val: Option<u32> = None;
        let mut is_connected = false;
        let mut ssid_val = String::new();

        for line in text.lines() {
            let lower = line.to_lowercase();
            if lower.contains("state") || lower.contains("status") || lower.contains("keadaan") {
                if lower.contains("connected") || lower.contains("terhubung") {
                    is_connected = true;
                }
            }
            let trimmed = line.trim();
            if ssid_val.is_empty()
                && trimmed.to_lowercase().starts_with("ssid")
                && !trimmed.to_lowercase().starts_with("bssid")
            {
                if let Some(colon_idx) = trimmed.find(':') {
                    ssid_val = trimmed[colon_idx + 1..].trim().to_string();
                }
            }
            if let Some(pct_idx) = line.find('%') {
                let prefix = &line[..pct_idx];
                if let Some(colon_idx) = prefix.rfind(':') {
                    let num_str = prefix[colon_idx + 1..].trim();
                    if let Ok(num) = num_str.parse::<u32>() {
                        signal_val = Some(num);
                    }
                } else if let Some(last_token) = prefix.split_whitespace().last() {
                    if let Ok(num) = last_token.parse::<u32>() {
                        signal_val = Some(num);
                    }
                }
            }
        }

        if let Some(sig) = signal_val {
            let level = if sig == 0 {
                0
            } else if sig <= 33 {
                1
            } else if sig <= 66 {
                2
            } else {
                3
            };
            return WifiStatus {
                connected: true,
                signal: Some(sig),
                level,
                ssid: ssid_val,
                available: true,
            };
        }

        if is_connected {
            // Connected but netsh reported no signal: say so.
            return WifiStatus {
                connected: true,
                signal: None,
                level: 0,
                ssid: ssid_val,
                available: true,
            };
        }
    }

    WifiStatus {
        connected: false,
        signal: None,
        level: 0,
        ssid: String::new(),
        available: true,
    }
}

#[cfg(not(target_os = "windows"))]
fn fetch_wifi_status() -> WifiStatus {
    WifiStatus {
        connected: false,
        signal: None,
        level: 0,
        ssid: String::new(),
        available: false,
    }
}

#[tauri::command]
async fn get_wifi_status() -> WifiStatus {
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let status = fetch_wifi_status();
        let _ = tx.send(status);
    });
    if let Ok(status) = rx.recv_timeout(std::time::Duration::from_millis(600)) {
        return status;
    }
    // Timed out: unknown, never a fake "connected 70%".
    WifiStatus {
        connected: false,
        signal: None,
        level: 0,
        ssid: String::new(),
        available: false,
    }
}

#[cfg(target_os = "windows")]
fn fetch_media_session_raw() -> MediaSessionInfo {
    use windows::Media::Control::{
        GlobalSystemMediaTransportControlsSessionManager,
        GlobalSystemMediaTransportControlsSessionPlaybackStatus,
    };

    let res: windows::core::Result<MediaSessionInfo> = (|| {
        let async_op = GlobalSystemMediaTransportControlsSessionManager::RequestAsync()?;
        let manager = async_op.get()?;

        let mut target_session = manager.GetCurrentSession().ok();

        if target_session.is_none() {
            if let Ok(sessions) = manager.GetSessions() {
                // Find a session that is actively playing (Chrome, Edge, Spotify, VLC, Firefox, etc.)
                for s in &sessions {
                    if let Ok(pb) = s.GetPlaybackInfo() {
                        if let Ok(st) = pb.PlaybackStatus() {
                            if st == GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing {
                                target_session = Some(s.clone());
                                break;
                            }
                        }
                    }
                }
                // Fallback: take first session with available metadata
                if target_session.is_none() {
                    for s in &sessions {
                        if let Ok(props_async) = s.TryGetMediaPropertiesAsync() {
                            if let Ok(props) = props_async.get() {
                                if let Ok(t) = props.Title() {
                                    if !t.to_string().is_empty() {
                                        target_session = Some(s.clone());
                                        break;
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }

        let session = match target_session {
            Some(s) => s,
            None => {
                return Ok(MediaSessionInfo::inactive());
            }
        };

        let media_props_async = session.TryGetMediaPropertiesAsync()?;
        let media_props = media_props_async.get()?;

        let is_playing = if let Ok(pb) = session.GetPlaybackInfo() {
            pb.PlaybackStatus().map(|s| s == GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing).unwrap_or(false)
        } else {
            false
        };

        let title = media_props.Title().map(|s| s.to_string()).unwrap_or_default();
        let artist = media_props.Artist().map(|s| s.to_string()).unwrap_or_default();
        let album = media_props.AlbumTitle().map(|s| s.to_string()).unwrap_or_default();
        let source_app = session.SourceAppUserModelId().map(|s| s.to_string()).unwrap_or_default();

        // Timeline (position/duration) + seek capability, when the
        // source app reports them. TimeSpan.Duration is 100ns ticks.
        let (mut position_sec, mut duration_sec) = (0.0_f64, 0.0_f64);
        if let Ok(timeline) = session.GetTimelineProperties() {
            let start = timeline.StartTime().map(|t| t.Duration).unwrap_or(0);
            let end = timeline.EndTime().map(|t| t.Duration).unwrap_or(0);
            let pos = timeline.Position().map(|t| t.Duration).unwrap_or(0);
            if end > start {
                duration_sec = (end - start) as f64 / 10_000_000.0;
                position_sec = ((pos - start).max(0)) as f64 / 10_000_000.0;
                // Position is stamped at LastUpdatedTime; advance it
                // while playing so the frontend estimate starts fresh.
                if is_playing {
                    if let Ok(updated) = timeline.LastUpdatedTime() {
                        let now_ticks = std::time::SystemTime::now()
                            .duration_since(std::time::UNIX_EPOCH)
                            .map(|d| (d.as_secs() as i64 + 11_644_473_600) * 10_000_000
                                + (d.subsec_nanos() / 100) as i64)
                            .unwrap_or(updated.UniversalTime);
                        let drift = (now_ticks - updated.UniversalTime).max(0) as f64 / 10_000_000.0;
                        if drift < duration_sec {
                            position_sec = (position_sec + drift).min(duration_sec);
                        }
                    }
                }
            }
        }
        let can_seek = session
            .GetPlaybackInfo()
            .and_then(|pb| pb.Controls())
            .and_then(|controls| controls.IsPlaybackPositionEnabled())
            .unwrap_or(false)
            && duration_sec > 0.0;

        Ok(MediaSessionInfo {
            is_active: !title.is_empty(),
            title,
            artist,
            album,
            source_app,
            is_playing,
            position_sec,
            duration_sec,
            can_seek,
        })
    })();

    res.unwrap_or_else(|_| MediaSessionInfo::inactive())
}

#[tauri::command]
async fn get_media_session() -> MediaSessionInfo {
    #[cfg(target_os = "windows")]
    {
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let info = fetch_media_session_raw();
            let _ = tx.send(info);
        });
        if let Ok(info) = rx.recv_timeout(std::time::Duration::from_millis(1500)) {
            return info;
        }
    }
    MediaSessionInfo::inactive()
}

/// Seek the current SMTC session to an absolute position (seconds).
/// Returns false when there is no session or the app rejects seeking.
#[tauri::command]
async fn media_seek(position_sec: f64) -> bool {
    #[cfg(target_os = "windows")]
    {
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let _ = tx.send(seek_media_session(position_sec));
        });
        if let Ok(ok) = rx.recv_timeout(std::time::Duration::from_millis(2000)) {
            return ok;
        }
        return false;
    }
    #[allow(unreachable_code)]
    false
}

#[cfg(target_os = "windows")]
fn seek_media_session(position_sec: f64) -> bool {
    use windows::Media::Control::{
        GlobalSystemMediaTransportControlsSessionManager,
        GlobalSystemMediaTransportControlsSessionPlaybackStatus,
    };
    let res: windows::core::Result<bool> = (|| {
        let manager = GlobalSystemMediaTransportControlsSessionManager::RequestAsync()?.get()?;
        let mut target = manager.GetCurrentSession().ok();
        if target.is_none() {
            if let Ok(sessions) = manager.GetSessions() {
                for s in &sessions {
                    let playing = s
                        .GetPlaybackInfo()
                        .and_then(|pb| pb.PlaybackStatus())
                        .map(|st| st == GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing)
                        .unwrap_or(false);
                    if playing {
                        target = Some(s.clone());
                        break;
                    }
                }
            }
        }
        let session = match target {
            Some(s) => s,
            None => return Ok(false),
        };
        let start_ticks = session
            .GetTimelineProperties()
            .and_then(|t| t.StartTime())
            .map(|t| t.Duration)
            .unwrap_or(0);
        let ticks = start_ticks + (position_sec.max(0.0) * 10_000_000.0) as i64;
        let accepted = session.TryChangePlaybackPositionAsync(ticks)?.get()?;
        Ok(accepted)
    })();
    res.unwrap_or(false)
}

#[tauri::command]
fn media_play_pause() -> Result<bool, String> {
    #[cfg(target_os = "windows")]
    {
        send_media_key(0xB3); // VK_MEDIA_PLAY_PAUSE
        return Ok(true);
    }
    #[allow(unreachable_code)]
    Ok(false)
}

#[tauri::command]
fn media_next() -> Result<bool, String> {
    #[cfg(target_os = "windows")]
    {
        send_media_key(0xB0); // VK_MEDIA_NEXT_TRACK
        return Ok(true);
    }
    #[allow(unreachable_code)]
    Ok(false)
}

#[tauri::command]
fn media_prev() -> Result<bool, String> {
    #[cfg(target_os = "windows")]
    {
        send_media_key(0xB1); // VK_MEDIA_PREV_TRACK
        return Ok(true);
    }
    #[allow(unreachable_code)]
    Ok(false)
}

#[cfg(target_os = "windows")]
fn get_c_drive_disk_space() -> (u64, u64) {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;

    unsafe {
        #[link(name = "kernel32")]
        extern "system" {
            fn GetDiskFreeSpaceExW(
                lpDirectoryName: *const u16,
                lpFreeBytesAvailableToCaller: *mut u64,
                lpTotalNumberOfBytes: *mut u64,
                lpTotalNumberOfFreeBytes: *mut u64,
            ) -> i32;
        }

        let path: Vec<u16> = OsStr::new("C:\\").encode_wide().chain(Some(0)).collect();
        let mut free = 0u64;
        let mut total = 0u64;
        if GetDiskFreeSpaceExW(path.as_ptr(), &mut free, &mut total, std::ptr::null_mut()) != 0 {
            return (free, total);
        }
    }
    (15_000_000_000, 512_000_000_000)
}

#[cfg(not(target_os = "windows"))]
fn get_c_drive_disk_space() -> (u64, u64) {
    (15_000_000_000, 512_000_000_000)
}

#[cfg(target_os = "windows")]
fn shell_open(target: &str) {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;

    #[link(name = "shell32")]
    extern "system" {
        fn ShellExecuteW(
            hwnd: isize,
            operation: *const u16,
            file: *const u16,
            parameters: *const u16,
            directory: *const u16,
            show_cmd: i32,
        ) -> isize;
    }

    let wide_op: Vec<u16> = OsStr::new("open").encode_wide().chain(std::iter::once(0)).collect();
    let wide_target: Vec<u16> = OsStr::new(target).encode_wide().chain(std::iter::once(0)).collect();
    unsafe {
        ShellExecuteW(0, wide_op.as_ptr(), wide_target.as_ptr(), std::ptr::null(), std::ptr::null(), 1);
    }
}

#[tauri::command]
fn open_path(path: String) -> Result<bool, String> {
    if path.trim().is_empty() {
        return Ok(false);
    }
    #[cfg(target_os = "windows")]
    {
        shell_open(&path);
        return Ok(true);
    }
    #[allow(unreachable_code)]
    Ok(false)
}

#[tauri::command]
fn launch_app(name: String) -> Result<bool, String> {
    #[cfg(target_os = "windows")]
    {
        let target = match name.as_str() {
            "explorer" => "explorer.exe",
            "downloads" => "shell:Downloads",
            "calc" => "calc.exe",
            "taskmgr" => "taskmgr.exe",
            "settings" => "ms-settings:",
            "terminal" | "cmd" => "cmd.exe",
            "browser" => "https://google.com",
            "notepad" => "notepad.exe",
            "music" => "spotify:",
            "snipping" => "ms-screenclip:",
            _ => return Ok(false),
        };

        shell_open(target);
        return Ok(true);
    }
    #[allow(unreachable_code)]
    Ok(false)
}

#[tauri::command]
fn get_system_stats(state: State<'_, AppState>) -> Result<SystemStats, String> {
    log_debug("get_system_stats called");
    let mut sys = state.sys.lock().map_err(|e| e.to_string())?;

    sys.refresh_cpu_all();
    sys.refresh_memory();

    let total_memory = sys.total_memory();
    let used_memory = sys.used_memory();
    let cpu_usage = sys.global_cpu_usage();
    let cpu_count = sys.cpus().len();

    let os_name = System::long_os_version().unwrap_or_else(|| "Windows".to_string());
    let hostname = System::host_name().unwrap_or_else(|| "Desktop".to_string());
    let uptime = System::uptime();
    let battery = fetch_battery_status();
    let (disk_free, disk_total) = get_c_drive_disk_space();

    Ok(SystemStats {
        total_memory,
        used_memory,
        cpu_usage,
        cpu_count,
        os_name,
        hostname,
        uptime,
        battery,
        disk_free,
        disk_total,
    })
}

#[tauri::command]
fn set_notch_expanded(
    window: tauri::WebviewWindow,
    expanded: bool,
    width: Option<u32>,
    height: Option<u32>,
    custom_width: Option<u32>,
    custom_height: Option<u32>,
    offset_x: Option<i32>,
) {
    if let Ok(Some(monitor)) = window.primary_monitor() {
        let mon_pos = monitor.position();
        let mon_size = monitor.size();
        let scale = monitor.scale_factor();

        let default_w = if expanded { 732 } else { 232 };
        let default_h = if expanded { 282 } else { 34 };

        // `width`/`height` is the current frontend contract;
        // `custom_width`/`custom_height` kept for older callers.
        let target_w = width.or(custom_width).unwrap_or(default_w).clamp(80, 1200);
        let target_h = height.or(custom_height).unwrap_or(default_h).clamp(24, 800);

        let phys_w = (target_w as f64 * scale).round() as u32;
        let phys_h = (target_h as f64 * scale).round() as u32;

        let center_x = mon_pos.x + ((mon_size.width as i32 - phys_w as i32) / 2);
        let off_x = (offset_x.unwrap_or(0) as f64 * scale).round() as i32;
        let max_x = (mon_pos.x + mon_size.width as i32 - phys_w as i32).max(mon_pos.x);
        let x = (center_x + off_x).clamp(mon_pos.x, max_x);
        let y = mon_pos.y;

        let _ = window.set_size(tauri::Size::Physical(PhysicalSize::new(phys_w, phys_h)));
        let _ = window.set_position(Position::Physical(PhysicalPosition { x, y }));
    }
}

/// Return idle pages to the OS after the pill collapses, so the
/// always-on-top notch sits at the smallest working set WebView2 allows.
#[tauri::command]
fn trim_memory() {
    #[cfg(target_os = "windows")]
    unsafe {
        use windows::Win32::System::ProcessStatus::EmptyWorkingSet;
        use windows::Win32::System::Threading::GetCurrentProcess;
        let _ = EmptyWorkingSet(GetCurrentProcess());
    }
}

#[tauri::command]
fn set_always_on_top(window: tauri::WebviewWindow, enable: bool) -> Result<bool, String> {
    window.set_always_on_top(enable).map_err(|e| e.to_string())?;
    Ok(enable)
}

#[tauri::command]
fn set_click_through(window: tauri::WebviewWindow, enable: bool) -> Result<bool, String> {
    window.set_ignore_cursor_events(enable).map_err(|e| e.to_string())?;
    Ok(enable)
}

#[tauri::command]
fn minimize_window(window: tauri::WebviewWindow) {
    log_debug("minimize_window called");
    let _ = window.minimize();
}

#[tauri::command]
fn close_window(app_handle: tauri::AppHandle) {
    log_debug("close_window called");
    app_handle.exit(0);
    std::process::exit(0);
}

#[tauri::command]
fn get_autostart_status() -> bool {
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        use std::process::Command;
        const CREATE_NO_WINDOW: u32 = 0x08000000;

        if let Ok(output) = Command::new("reg")
            .creation_flags(CREATE_NO_WINDOW)
            .args(["query", "HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\Run", "/v", "NOMAD"])
            .output()
        {
            return output.status.success();
        }
    }
    false
}

#[tauri::command]
fn set_autostart(enable: bool) -> Result<bool, String> {
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        use std::process::Command;
        const CREATE_NO_WINDOW: u32 = 0x08000000;

        if enable {
            let current_exe = std::env::current_exe().map_err(|e| e.to_string())?;
            let exe_str = current_exe.to_string_lossy().to_string();
            let val = format!("\"{}\"", exe_str);
            let status = Command::new("reg")
                .creation_flags(CREATE_NO_WINDOW)
                .args([
                    "add",
                    "HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\Run",
                    "/v",
                    "NOMAD",
                    "/t",
                    "REG_SZ",
                    "/d",
                    &val,
                    "/f",
                ])
                .status()
                .map_err(|e| e.to_string())?;
            return Ok(status.success());
        } else {
            let _ = Command::new("reg")
                .creation_flags(CREATE_NO_WINDOW)
                .args([
                    "delete",
                    "HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\Run",
                    "/v",
                    "NOMAD",
                    "/f",
                ])
                .status();
            return Ok(false);
        }
    }
    #[cfg(not(target_os = "windows"))]
    Ok(false)
}

#[tauri::command]
fn lock_workstation() -> Result<(), String> {
    #[cfg(target_os = "windows")]
    unsafe {
        #[link(name = "user32")]
        extern "system" {
            fn LockWorkStation() -> i32;
        }
        LockWorkStation();
    }
    Ok(())
}

#[tauri::command]
fn open_screen_clip() -> Result<(), String> {
    #[cfg(target_os = "windows")]
    shell_open("ms-screenclip:");
    Ok(())
}

#[tauri::command]
fn open_windows_settings() -> Result<(), String> {
    #[cfg(target_os = "windows")]
    shell_open("ms-settings:");
    Ok(())
}

#[tauri::command]
fn toggle_keep_awake(enable: bool) -> Result<bool, String> {
    #[cfg(target_os = "windows")]
    unsafe {
        #[link(name = "kernel32")]
        extern "system" {
            fn SetThreadExecutionState(esFlags: u32) -> u32;
        }

        // ES_CONTINUOUS = 0x80000000
        // ES_SYSTEM_REQUIRED = 0x00000001
        // ES_DISPLAY_REQUIRED = 0x00000002
        if enable {
            SetThreadExecutionState(0x80000000 | 0x00000001 | 0x00000002);
            Ok(true)
        } else {
            SetThreadExecutionState(0x80000000);
            Ok(false)
        }
    }
    #[cfg(not(target_os = "windows"))]
    Ok(false)
}


// --- Volume (Core Audio endpoint) + brightness (WMI) for the HUD ---

#[cfg(target_os = "windows")]
fn with_endpoint_volume<T, F>(f: F) -> Result<T, String>
where
    F: FnOnce(&windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume) -> Result<T, String>,
{
    use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
    use windows::Win32::Media::Audio::{
        eConsole, eRender, IMMDeviceEnumerator, MMDeviceEnumerator,
    };
    use windows::Win32::System::Com::{
        CoCreateInstance, CoInitializeEx, CLSCTX_ALL, COINIT_MULTITHREADED,
    };

    unsafe {
        // Runs on a spawned thread (see callers), so MTA init is safe here.
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let enumerator: IMMDeviceEnumerator =
            CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).map_err(|e| e.to_string())?;
        let device = enumerator
            .GetDefaultAudioEndpoint(eRender, eConsole)
            .map_err(|e| e.to_string())?;
        let volume: IAudioEndpointVolume =
            device.Activate(CLSCTX_ALL, None).map_err(|e| e.to_string())?;
        f(&volume)
    }
}

#[cfg(target_os = "windows")]
fn fetch_volume_status() -> VolumeStatus {
    let result = with_endpoint_volume(|volume| unsafe {
        let level = volume
            .GetMasterVolumeLevelScalar()
            .map_err(|e| e.to_string())?;
        let muted = volume.GetMute().map_err(|e| e.to_string())?.as_bool();
        Ok(VolumeStatus {
            level,
            percent: (level.clamp(0.0, 1.0) * 100.0).round() as u8,
            muted,
            available: true,
        })
    });
    result.unwrap_or(VolumeStatus {
        level: 0.0,
        percent: 0,
        muted: false,
        available: false,
    })
}

#[tauri::command]
async fn get_volume() -> VolumeStatus {
    #[cfg(target_os = "windows")]
    {
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let _ = tx.send(fetch_volume_status());
        });
        if let Ok(status) = rx.recv_timeout(std::time::Duration::from_millis(1500)) {
            return status;
        }
    }
    VolumeStatus {
        level: 0.0,
        percent: 0,
        muted: false,
        available: false,
    }
}

#[tauri::command]
async fn set_volume(percent: u8) -> Result<VolumeStatus, String> {
    #[cfg(target_os = "windows")]
    {
        let level = (percent.min(100) as f32) / 100.0;
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let result = with_endpoint_volume(|volume| unsafe {
                volume
                    .SetMasterVolumeLevelScalar(level, std::ptr::null())
                    .map_err(|e| e.to_string())
            });
            let _ = tx.send(result);
        });
        match rx.recv_timeout(std::time::Duration::from_millis(1500)) {
            Ok(Ok(())) => return Ok(get_volume().await),
            Ok(Err(e)) => return Err(e),
            Err(_) => return Err("set_volume timed out".to_string()),
        }
    }
    #[allow(unreachable_code)]
    Err("set_volume is only supported on Windows".to_string())
}

#[cfg(target_os = "windows")]
fn run_powershell(script: &str) -> Option<String> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x08000000;

    let output = std::process::Command::new("powershell")
        .args(["-NoProfile", "-NonInteractive", "-Command", script])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    Some(String::from_utf8_lossy(&output.stdout).trim().to_string())
}

#[cfg(target_os = "windows")]
fn fetch_brightness_status() -> BrightnessStatus {
    // WMI brightness only exists on internal laptop panels; external
    // monitors return nothing and we report available=false honestly.
    let script = "(Get-CimInstance -Namespace root/WMI -ClassName WmiMonitorBrightness \
                  -ErrorAction Stop | Select-Object -First 1).CurrentBrightness";
    if let Some(text) = run_powershell(script) {
        if let Ok(percent) = text.parse::<u8>() {
            return BrightnessStatus {
                percent: Some(percent.min(100)),
                available: true,
            };
        }
    }
    BrightnessStatus {
        percent: None,
        available: false,
    }
}

#[tauri::command]
async fn get_brightness() -> BrightnessStatus {
    #[cfg(target_os = "windows")]
    {
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let _ = tx.send(fetch_brightness_status());
        });
        if let Ok(status) = rx.recv_timeout(std::time::Duration::from_millis(4000)) {
            return status;
        }
    }
    BrightnessStatus {
        percent: None,
        available: false,
    }
}

#[tauri::command]
async fn set_brightness(percent: u8) -> Result<BrightnessStatus, String> {
    #[cfg(target_os = "windows")]
    {
        // `percent` is a clamped u8, so interpolating it cannot inject script.
        let value = percent.min(100);
        let script = format!(
            "$m = Get-CimInstance -Namespace root/WMI -ClassName WmiMonitorBrightnessMethods \
             -ErrorAction Stop | Select-Object -First 1; \
             Invoke-CimMethod -InputObject $m -MethodName WmiSetBrightness \
             -Arguments @{{Timeout = 1; Brightness = {value}}} | Out-Null; 'ok'"
        );
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let _ = tx.send(run_powershell(&script));
        });
        match rx.recv_timeout(std::time::Duration::from_millis(6000)) {
            Ok(Some(_)) => {
                return Ok(BrightnessStatus {
                    percent: Some(value),
                    available: true,
                })
            }
            Ok(None) => {
                return Err(
                    "WMI brightness not available on this display".to_string(),
                )
            }
            Err(_) => return Err("set_brightness timed out".to_string()),
        }
    }
    #[allow(unreachable_code)]
    Err("set_brightness is only supported on Windows".to_string())
}

/// Native multi-file picker for Shelf (Windows OpenFileDialog via
/// PowerShell STA, same pattern as brightness). None = unavailable,
/// empty vec = user cancelled.
#[tauri::command]
async fn pick_files() -> Option<Vec<ShelfFile>> {
    #[cfg(target_os = "windows")]
    {
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let _ = tx.send(pick_files_windows());
        });
        // The user may browse for a while; wait up to 10 minutes.
        if let Ok(result) = rx.recv_timeout(std::time::Duration::from_secs(600)) {
            return result;
        }
        return None;
    }
    #[allow(unreachable_code)]
    None
}

#[cfg(target_os = "windows")]
fn pick_files_windows() -> Option<Vec<ShelfFile>> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x08000000;
    let script = "Add-Type -AssemblyName System.Windows.Forms;         $d = New-Object System.Windows.Forms.OpenFileDialog;         $d.Multiselect = $true; $d.Title = 'Pilih file buat Shelf Nomad';         if ($d.ShowDialog() -eq [System.Windows.Forms.DialogResult]::OK) {           $d.FileNames | ForEach-Object { $_ } }";
    let output = std::process::Command::new("powershell")
        .args(["-NoProfile", "-NonInteractive", "-STA", "-Command", script])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&output.stdout);
    let files = text
        .lines()
        .map(|l| l.trim().to_string())
        .filter(|l| !l.is_empty())
        .map(|path| {
            let name = std::path::Path::new(&path)
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_else(|| path.clone());
            let size = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
            ShelfFile { path, name, size }
        })
        .collect();
    Some(files)
}

#[tauri::command]
fn open_workspace_window(app_handle: tauri::AppHandle) -> Result<(), String> {
    if let Some(win) = app_handle.get_webview_window("workspace") {
        let _ = win.show();
        let _ = win.unminimize();
        let _ = win.set_focus();
        return Ok(());
    }

    let win = tauri::WebviewWindowBuilder::new(
        &app_handle,
        "workspace",
        tauri::WebviewUrl::App("workspace.html".into()),
    )
    .title("NOMAD - Task Workspace")
    .inner_size(960.0, 620.0)
    .min_inner_size(680.0, 440.0)
    .resizable(true)
    .decorations(true)
    .center()
    .always_on_top(false)
    .build()
    .map_err(|e| e.to_string())?;

    let _ = win.show();
    let _ = win.set_focus();
    Ok(())
}

/// Lean WebView2 browser arguments, set before the Tauri builder creates
/// any window (the runtime only reads this env var when the WebView2
/// environment is created, and appends it to Tauri/Wry's own arguments).
///
/// Measured 2026-12-07: NOMAD process group 151.9 MB at 0% idle CPU
/// (host 47.6 + GPU 35.7 + browser/"Manager" 35.7 + renderer/"Task" 20.5
/// + Network 7.2 + Storage 3.0 + Crashpad 2.1). The separate GPU process
/// is the biggest removable overhead, so:
/// - `--in-process-gpu` folds the GPU process into the browser process.
///   GPU compositing/raster stays ON, so window transparency and the
///   morph animation keep the same rendering path. Deliberately NOT
///   `--disable-gpu` (software raster risks the transparent window and
///   animation smoothness) and NOT `--disable-gpu-sandbox` (weakens the
///   sandbox for no memory win).
/// - `--renderer-process-limit=1` keeps the pill + workspace windows on
///   one renderer instead of spawning a second one.
/// - The rest switch off browser services Nomad never uses (sync,
///   extensions, default apps, component updates, background networking,
///   translate/cast/autofill hints, back-forward cache). Page fetches
///   (weather) and the Rust-side updater are unaffected. `--mute-audio`
///   is safe: Nomad plays no audio itself, media control is external
///   (SMTC). Unknown/renamed feature names are ignored by Chromium.
#[cfg(target_os = "windows")]
fn apply_lean_webview2_args() {
    const LEAN_ARGS: &str = "--in-process-gpu \
        --renderer-process-limit=1 \
        --disable-background-networking \
        --disable-component-update \
        --disable-sync \
        --disable-extensions \
        --disable-default-apps \
        --no-first-run \
        --no-default-browser-check \
        --mute-audio \
        --disable-features=Translate,MediaRouter,OptimizationHints,AutofillServerCommunication,BackForwardCache";
    // Preserve any arguments the user/environment already set; only
    // append ours (and never stack them twice).
    match std::env::var("WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS") {
        Ok(existing) if existing.contains("--in-process-gpu") => {}
        Ok(existing) if !existing.trim().is_empty() => {
            std::env::set_var(
                "WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS",
                format!("{} {}", existing.trim(), LEAN_ARGS),
            );
        }
        _ => {
            std::env::set_var("WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS", LEAN_ARGS);
        }
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    #[cfg(target_os = "windows")]
    apply_lean_webview2_args();

    let mut initial_sys = System::new_all();
    initial_sys.refresh_all();

    tauri::Builder::default()
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_process::init())
        .manage(AppState {
            sys: Mutex::new(initial_sys),
        })
        .invoke_handler(tauri::generate_handler![
            get_system_stats,
            get_battery_status,
            get_wifi_status,
            get_media_session,
            media_play_pause,
            media_next,
            media_prev,
            media_seek,
            pick_files,
            set_notch_expanded,
            trim_memory,
            set_always_on_top,
            set_click_through,
            minimize_window,
            close_window,
            get_autostart_status,
            set_autostart,
            lock_workstation,
            open_screen_clip,
            open_windows_settings,
            toggle_keep_awake,
            launch_app,
            open_path,
            open_workspace_window,
            get_volume,
            set_volume,
            get_brightness,
            set_brightness
        ])
        .setup(|app| {
            let handle = app.handle();

            // 1. Setup System Tray Icon in Windows Notification Area (Hidden Icons "^")
            if let Some(ws_win) = handle.get_webview_window("workspace") {
                let ws_clone = ws_win.clone();
                ws_win.on_window_event(move |event| {
                    if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                        api.prevent_close();
                        let _ = ws_clone.hide();
                    }
                });
            }

            let show_item = MenuItem::with_id(handle, "toggle", "Buka NOMAD", true, None::<&str>)?;
            let settings_item = MenuItem::with_id(handle, "settings", "Pengaturan", true, None::<&str>)?;
            let quit_item = MenuItem::with_id(handle, "quit", "Keluar", true, None::<&str>)?;

            let tray_menu = MenuBuilder::new(handle)
                .item(&show_item)
                .item(&settings_item)
                .separator()
                .item(&quit_item)
                .build()?;

            let _tray = TrayIconBuilder::with_id("nomad-tray")
                .icon(app.default_window_icon().unwrap().clone())
                .menu(&tray_menu)
                .tooltip("NOMAD - Notch On-Demand")
                .show_menu_on_left_click(false)
                .on_menu_event(|app, event| {
                    match event.id.as_ref() {
                        "toggle" => {
                            if let Some(win) = app.get_webview_window("main") {
                                let _ = win.show();
                                let _ = win.set_focus();
                            }
                        }
                        "settings" => {
                            if let Some(win) = app.get_webview_window("main") {
                                let _ = win.show();
                                let _ = win.set_focus();
                                let _ = win.eval("window.notchApp?.settings?.open()");
                            }
                        }
                        "quit" => {
                            app.exit(0);
                            std::process::exit(0);
                        }
                        _ => {}
                    }
                })
                .on_tray_icon_event(|tray, event| {
                    if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = event {
                        let app = tray.app_handle();
                        if let Some(win) = app.get_webview_window("main") {
                            let _ = win.show();
                            let _ = win.set_focus();
                        }
                    }
                })
                .build(app)?;

            // 2. Position the window directly at the top center of the primary monitor & hide from taskbar
            if let Ok(Some(monitor)) = handle.primary_monitor() {
                let mon_pos = monitor.position();
                let mon_size = monitor.size();
                let scale = monitor.scale_factor();

                if let Some(window) = handle.get_webview_window("main") {
                    log_debug(&format!("Positioning main window: monitor pos={:?}, size={:?}, scale={}", mon_pos, mon_size, scale));
                    if let Ok(hwnd_obj) = window.hwnd() {
                        log_debug(&format!("window.hwnd() = {:?}", hwnd_obj));
                    }
                    let _ = window.set_skip_taskbar(true);
                    let _ = window.set_always_on_top(true);

                    // Initial idle window: small pill (232 x 34), frontend
                    // resizes per page via set_notch_expanded.
                    let phys_w = (232.0 * scale).round() as u32;
                    let phys_h = (34.0 * scale).round() as u32;

                    let x = mon_pos.x + ((mon_size.width as i32 - phys_w as i32) / 2);
                    let y = mon_pos.y; // 0 = exactly flush with the top monitor bezel!

                    let _ = window.set_size(tauri::Size::Physical(PhysicalSize::new(phys_w, phys_h)));
                    let _ = window.set_position(Position::Physical(PhysicalPosition { x, y }));
                    let _ = window.show();

                    #[cfg(target_os = "windows")]
                    if let Ok(hwnd_obj) = window.hwnd() {
                        log_debug(&format!("window.hwnd() = {:?}", hwnd_obj));
                        unsafe {
                            #[link(name = "user32")]
                            extern "system" {
                                fn ShowWindow(hWnd: isize, nCmdShow: i32) -> i32;
                                fn SetWindowPos(
                                    hWnd: isize,
                                    hWndInsertAfter: isize,
                                    X: i32,
                                    Y: i32,
                                    cx: i32,
                                    cy: i32,
                                    uFlags: u32,
                                ) -> i32;
                            }
                            ShowWindow(hwnd_obj.0 as isize, 5);
                            SetWindowPos(hwnd_obj.0 as isize, -1, x, y, phys_w as i32, phys_h as i32, 0x0040 | 0x0010);
                        }
                    }

                    log_debug(&format!("Main window initialized at ({}, {}) size {}x{}", x, y, phys_w, phys_h));
                }
            }

            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running NOMAD notch application");
}
