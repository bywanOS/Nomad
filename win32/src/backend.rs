// Backend ported from Tauri v0.4.6 lib.rs: same Windows integrations,
// Tauri command layer removed. Functions are plain Rust now.
#![allow(dead_code)]
use std::sync::Mutex;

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

pub struct AppState { pub cpu_prev: Mutex<Option<(u64,u64,u64)>> }
impl AppState { pub fn new()->Self{Self{cpu_prev:Mutex::new(None)}} }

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
pub fn fetch_battery_status() -> BatteryStatus {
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
pub fn fetch_battery_status() -> BatteryStatus {
    BatteryStatus {
        percentage: None,
        is_charging: false,
        has_battery: false,
        ac_line: false,
        available: false,
    }
}

#[cfg(target_os = "windows")]
pub fn send_media_key(key: u8) {
    unsafe {
        #[link(name = "user32")]
        extern "system" {
            fn keybd_event(bVk: u8, bScan: u8, dwFlags: u32, dwExtraInfo: usize);
        }
        keybd_event(key, 0, 0, 0);
        keybd_event(key, 0, 2, 0); // 2 = KEYEVENTF_KEYUP
    }
}

pub fn log_debug(msg: &str) {
    use std::io::Write;
    let path = std::env::temp_dir().join("nomad_debug.log");
    if let Ok(mut file) = std::fs::OpenOptions::new().create(true).append(true).open(path) {
        let _ = writeln!(file, "[{}] {}", std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs(), msg);
    }
}

pub fn get_battery_status() -> BatteryStatus {
    let status = fetch_battery_status();
    log_debug(&format!("get_battery_status called: pct={:?}, charging={}, has_bat={}", status.percentage, status.is_charging, status.has_battery));
    status
}

#[cfg(target_os = "windows")]
pub fn fetch_wifi_status() -> WifiStatus {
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
pub fn fetch_wifi_status() -> WifiStatus {
    WifiStatus {
        connected: false,
        signal: None,
        level: 0,
        ssid: String::new(),
        available: false,
    }
}

pub fn get_wifi_status() -> WifiStatus {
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
pub fn fetch_media_session_raw() -> MediaSessionInfo {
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

pub fn get_media_session() -> MediaSessionInfo {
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
pub fn media_seek(position_sec: f64) -> bool {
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
pub fn seek_media_session(position_sec: f64) -> bool {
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

pub fn media_play_pause() -> Result<bool, String> {
    #[cfg(target_os = "windows")]
    {
        send_media_key(0xB3); // VK_MEDIA_PLAY_PAUSE
        return Ok(true);
    }
    #[allow(unreachable_code)]
    Ok(false)
}

pub fn media_next() -> Result<bool, String> {
    #[cfg(target_os = "windows")]
    {
        send_media_key(0xB0); // VK_MEDIA_NEXT_TRACK
        return Ok(true);
    }
    #[allow(unreachable_code)]
    Ok(false)
}

pub fn media_prev() -> Result<bool, String> {
    #[cfg(target_os = "windows")]
    {
        send_media_key(0xB1); // VK_MEDIA_PREV_TRACK
        return Ok(true);
    }
    #[allow(unreachable_code)]
    Ok(false)
}

#[cfg(target_os = "windows")]
pub fn get_c_drive_disk_space() -> (u64, u64) {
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
pub fn get_c_drive_disk_space() -> (u64, u64) {
    (15_000_000_000, 512_000_000_000)
}

#[cfg(target_os = "windows")]
pub fn shell_open(target: &str) {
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

pub fn open_path(path: String) -> Result<bool, String> {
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

pub fn launch_app(name: String) -> Result<bool, String> {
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

pub fn get_system_stats(state: &AppState) -> Result<SystemStats, String> {
    #[cfg(target_os="windows")]
    unsafe {
        #[repr(C)] struct Mem { len:u32, load:u32, total:u64, avail:u64, total_pf:u64, avail_pf:u64, total_virt:u64, avail_virt:u64, avail_ext:u64 }
        #[repr(C)] #[derive(Default,Clone,Copy)] struct Ft{lo:u32,hi:u32}
        impl Ft{fn v(self)->u64{((self.hi as u64)<<32)|self.lo as u64}}
        extern "system" { fn GlobalMemoryStatusEx(m:*mut Mem)->i32; fn GetSystemTimes(i:*mut Ft,k:*mut Ft,u:*mut Ft)->i32; fn GetTickCount64()->u64; fn GetComputerNameW(b:*mut u16,n:*mut u32)->i32; }
        let mut m=Mem{len:64,load:0,total:0,avail:0,total_pf:0,avail_pf:0,total_virt:0,avail_virt:0,avail_ext:0};
        GlobalMemoryStatusEx(&mut m);
        let (mut idle,mut kern,mut user)=(Ft::default(),Ft::default(),Ft::default());
        GetSystemTimes(&mut idle,&mut kern,&mut user);
        let cur=(idle.v(),kern.v(),user.v());
        let mut guard=state.cpu_prev.lock().map_err(|e|e.to_string())?;
        let cpu=if let Some(p)=*guard { let total=(cur.1-p.1)+(cur.2-p.2); if total>0 { (100.0*(1.0-(cur.0-p.0) as f32/total as f32)).clamp(0.0,100.0)} else {0.0} } else {0.0};
        *guard=Some(cur);
        let mut name=[0u16;64]; let mut n=64u32; GetComputerNameW(name.as_mut_ptr(),&mut n);
        let (disk_free,disk_total)=get_c_drive_disk_space();
        return Ok(SystemStats{total_memory:m.total,used_memory:m.total.saturating_sub(m.avail),cpu_usage:cpu,cpu_count:std::thread::available_parallelism().map(|v|v.get()).unwrap_or(1),os_name:"Windows".into(),hostname:String::from_utf16_lossy(&name[..n as usize]),uptime:GetTickCount64()/1000,battery:fetch_battery_status(),disk_free,disk_total});
    }
    #[allow(unreachable_code)] Err("system stats Windows only".into())
}

pub fn trim_memory() {
    #[cfg(target_os = "windows")]
    unsafe {
        use windows::Win32::Foundation::CloseHandle;
        use windows::Win32::System::Diagnostics::ToolHelp::{
            CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W,
            TH32CS_SNAPPROCESS,
        };
        use windows::Win32::System::ProcessStatus::EmptyWorkingSet;
        use windows::Win32::System::Threading::{
            GetCurrentProcess, GetCurrentProcessId, OpenProcess, PROCESS_SET_QUOTA,
        };

        let _ = EmptyWorkingSet(GetCurrentProcess());

        let Ok(snapshot) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else {
            return;
        };
        let mut entries: Vec<(u32, u32, String)> = Vec::new();
        let mut entry = PROCESSENTRY32W {
            dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };
        if Process32FirstW(snapshot, &mut entry).is_ok() {
            loop {
                let name = String::from_utf16_lossy(
                    &entry.szExeFile[..entry
                        .szExeFile
                        .iter()
                        .position(|&c| c == 0)
                        .unwrap_or(entry.szExeFile.len())],
                );
                entries.push((entry.th32ProcessID, entry.th32ParentProcessID, name));
                if Process32NextW(snapshot, &mut entry).is_err() {
                    break;
                }
            }
        }
        let _ = CloseHandle(snapshot);

        // BFS descendants of this process (host -> browser -> GPU/
        // renderer/utilities), trim only WebView2 processes.
        let mut frontier = vec![GetCurrentProcessId()];
        let mut seen = std::collections::HashSet::new();
        while let Some(parent) = frontier.pop() {
            for (pid, ppid, name) in &entries {
                if *ppid == parent && seen.insert(*pid) {
                    frontier.push(*pid);
                    if name.eq_ignore_ascii_case("msedgewebview2.exe") {
                        if let Ok(handle) = OpenProcess(PROCESS_SET_QUOTA, false, *pid) {
                            let _ = EmptyWorkingSet(handle);
                            let _ = CloseHandle(handle);
                        }
                    }
                }
            }
        }
    }
}

pub fn get_autostart_status() -> bool {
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
            if !output.status.success() { return false; }
            let text = String::from_utf8_lossy(&output.stdout).to_lowercase();
            let own = std::env::current_exe()
                .map(|p| p.to_string_lossy().to_lowercase()).unwrap_or_default();
            return !own.is_empty() && text.contains(&own);
        }
    }
    false
}

pub fn set_autostart(enable: bool) -> Result<bool, String> {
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

pub fn lock_workstation() -> Result<(), String> {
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

pub fn open_screen_clip() -> Result<(), String> {
    #[cfg(target_os = "windows")]
    shell_open("ms-screenclip:");
    Ok(())
}

pub fn open_windows_settings() -> Result<(), String> {
    #[cfg(target_os = "windows")]
    shell_open("ms-settings:");
    Ok(())
}

pub fn toggle_keep_awake(enable: bool) -> Result<bool, String> {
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
pub fn with_endpoint_volume<T, F>(f: F) -> Result<T, String>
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
pub fn fetch_volume_status() -> VolumeStatus {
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

pub fn get_volume() -> VolumeStatus {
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

pub fn set_volume(percent: u8) -> Result<VolumeStatus, String> {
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
            Ok(Ok(())) => return Ok(get_volume()),
            Ok(Err(e)) => return Err(e),
            Err(_) => return Err("set_volume timed out".to_string()),
        }
    }
    #[allow(unreachable_code)]
    Err("set_volume is only supported on Windows".to_string())
}

#[cfg(target_os = "windows")]
pub fn run_powershell(script: &str) -> Option<String> {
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
pub fn fetch_brightness_status() -> BrightnessStatus {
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

pub fn get_brightness() -> BrightnessStatus {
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

pub fn set_brightness(percent: u8) -> Result<BrightnessStatus, String> {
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
pub fn pick_files() -> Option<Vec<ShelfFile>> {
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
pub fn pick_files_windows() -> Option<Vec<ShelfFile>> {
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


// --- Murottal player: MCI (winmm) putar mp3 ayat dari cache lokal.
// Ringan, tanpa WebView2/Media Foundation berat. Alias tetap "nomadquran".
#[cfg(target_os = "windows")]
fn mci(cmd: &str) -> Result<String, String> {
    use windows::core::PCWSTR;
    use windows::Win32::Media::Multimedia::mciSendStringW;
    let wide: Vec<u16> = cmd.encode_utf16().chain([0]).collect();
    let mut buf = vec![0u16; 256];
    let rc = unsafe {
        mciSendStringW(PCWSTR(wide.as_ptr()), Some(&mut buf), None)
    };
    if rc != 0 {
        return Err(format!("MCI {rc}: {cmd}"));
    }
    let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    Ok(String::from_utf16_lossy(&buf[..len]))
}
#[cfg(not(target_os = "windows"))]
fn mci(_cmd: &str) -> Result<String, String> { Err("MCI hanya Windows".into()) }

pub fn quran_play_file(path: &std::path::Path) -> Result<(), String> {
    let _ = mci("close nomadquran");
    mci(&format!("open \"{}\" type mpegvideo alias nomadquran", path.display()))?;
    mci("set nomadquran time format milliseconds")?;
    mci("play nomadquran")?;
    Ok(())
}
pub fn quran_pause() { let _ = mci("pause nomadquran"); }
pub fn quran_resume() { let _ = mci("resume nomadquran"); }
pub fn quran_stop() {
    let _ = mci("stop nomadquran");
    let _ = mci("close nomadquran");
}
/// "playing" / "paused" / "stopped" / "" kalau tidak ada sesi.
pub fn quran_mode() -> String {
    mci("status nomadquran mode").unwrap_or_default().trim().to_string()
}
pub fn quran_position_ms() -> i64 {
    mci("status nomadquran position").ok()
        .and_then(|s| s.trim().parse().ok()).unwrap_or(0)
}
pub fn quran_length_ms() -> i64 {
    mci("status nomadquran length").ok()
        .and_then(|s| s.trim().parse().ok()).unwrap_or(0)
}

pub fn toggle_mute() -> Result<VolumeStatus, String> {
    #[cfg(target_os = "windows")]
    {
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let result = with_endpoint_volume(|volume| unsafe {
                let muted = volume.GetMute().map_err(|e| e.to_string())?.as_bool();
                volume.SetMute(!muted, std::ptr::null()).map_err(|e| e.to_string())
            });
            let _ = tx.send(result);
        });
        match rx.recv_timeout(std::time::Duration::from_millis(1500)) {
            Ok(Ok(())) => return Ok(get_volume()),
            Ok(Err(e)) => return Err(e),
            Err(_) => return Err("toggle_mute timed out".to_string()),
        }
    }
    #[allow(unreachable_code)]
    Err("toggle_mute is only supported on Windows".to_string())
}
