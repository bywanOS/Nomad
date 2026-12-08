// External services, same sources as the Tauri build: MyQuran (Kemenag)
// prayer times, Open-Meteo weather, LRCLIB lyrics, Gemini agent, and the
// GitHub latest.json updater check. All blocking calls run on threads.
use serde_json::{json, Value};
use std::time::Duration;

fn agent() -> ureq::Agent {
    // Jangan panic di thread fetch: kalau TLS gagal, error harus sampai
    // ke UI sebagai fallback jujur, bukan nyangkut "dimuat" selamanya.
    let mut b = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(8))
        .timeout_read(Duration::from_secs(15))
        .user_agent("NOMAD/0.6");
    if let Ok(tls) = ureq::native_tls::TlsConnector::new() {
        b = b.tls_connector(std::sync::Arc::new(tls));
    }
    b.build()
}

pub fn city_coords(city: &str) -> (f64, f64) {
    match city.to_lowercase().as_str() {
        "jakarta" => (-6.2088, 106.8456),
        "bogor" => (-6.5971, 106.806),
        "tangerang" => (-6.1783, 106.6319),
        "bekasi" => (-6.2383, 106.9756),
        "bandung" => (-6.9175, 107.6191),
        "surabaya" => (-7.2575, 112.7521),
        "yogyakarta" => (-7.7956, 110.3695),
        "medan" => (3.5952, 98.6722),
        "makassar" => (-5.1477, 119.4327),
        "denpasar" => (-8.6705, 115.2126),
        "semarang" => (-6.9667, 110.4167),
        "palembang" => (-2.9761, 104.7754),
        "batam" => (1.0456, 104.0305),
        _ => (-6.4025, 106.7942), // Depok
    }
}

pub fn qibla_bearing(lat: f64, lon: f64) -> i32 {
    let rad = |d: f64| d * std::f64::consts::PI / 180.0;
    let kaaba_lat = rad(21.4225);
    let d_lon = rad(39.8262 - lon);
    let y = d_lon.sin();
    let x = rad(lat).cos() * kaaba_lat.tan() - rad(lat).sin() * d_lon.cos();
    let deg = y.atan2(x) * 180.0 / std::f64::consts::PI;
    ((deg + 360.0) % 360.0).round() as i32
}

/// Returns [Subuh, Dzuhur, Ashar, Maghrib, Isya] as "HH:MM" from MyQuran.
pub fn fetch_prayer(city: &str, y: i32, m: u32, d: u32) -> Result<[String; 5], String> {
    let a = agent();
    let search: Value = a
        .get(&format!("https://api.myquran.com/v2/sholat/kota/cari/{}", urlencode(city)))
        .call().map_err(|e| e.to_string())?
        .into_json().map_err(|e| e.to_string())?;
    let id = search["data"][0]["id"].as_str().ok_or("kota tidak ditemukan")?.to_string();
    let sched: Value = a
        .get(&format!("https://api.myquran.com/v2/sholat/jadwal/{id}/{y}/{m}/{d}"))
        .call().map_err(|e| e.to_string())?
        .into_json().map_err(|e| e.to_string())?;
    let j = &sched["data"]["jadwal"];
    let get = |k: &str| j[k].as_str().unwrap_or("--:--").to_string();
    Ok([get("subuh"), get("dzuhur"), get("ashar"), get("maghrib"), get("isya")])
}

pub struct Weather { pub temp: f64, pub humidity: f64, pub code: i32, pub wind: f64, pub max: f64, pub min: f64, pub is_day: bool, pub hourly: Vec<(u8, f64, i32, bool)> }

pub fn fetch_weather(city: &str) -> Result<Weather, String> {
    let (lat, lon) = city_coords(city);
    let url = format!("https://api.open-meteo.com/v1/forecast?latitude={lat}&longitude={lon}&current=temperature_2m,relative_humidity_2m,weather_code,wind_speed_10m,is_day&hourly=temperature_2m,weather_code,is_day&forecast_days=2&daily=temperature_2m_max,temperature_2m_min&timezone=auto");
    let mut last_err = String::new();
    for _ in 0..2 {
        match agent().get(&url).call() {
            Ok(resp) => match resp.into_json::<Value>() {
                Ok(v) => {
                    let c = &v["current"];
                    if c["temperature_2m"].as_f64().is_none() {
                        last_err = "respons cuaca kosong".into();
                        continue;
                    }
                    // Grafik per jam: 12 jam ke depan dari jam sekarang (data asli).
                    let cur_hour = c["time"].as_str().unwrap_or("").get(11..13)
                        .and_then(|h| h.parse::<usize>().ok()).unwrap_or(0);
                    let times = v["hourly"]["time"].as_array();
                    let temps = v["hourly"]["temperature_2m"].as_array();
                    let codes = v["hourly"]["weather_code"].as_array();
                    let days = v["hourly"]["is_day"].as_array();
                    let mut hourly = Vec::new();
                    if let (Some(times), Some(temps)) = (times, temps) {
                        for i in cur_hour..(cur_hour + 12).min(times.len()).min(temps.len()) {
                            if let (Some(t), Some(temp)) = (times[i].as_str(), temps[i].as_f64()) {
                                if let Ok(hh) = t.get(11..13).unwrap_or("0").parse::<u8>() {
                                    let code = codes.and_then(|a| a.get(i)).and_then(|x| x.as_i64()).unwrap_or(0) as i32;
                                    let day = days.and_then(|a| a.get(i)).and_then(|x| x.as_i64()).unwrap_or(1) != 0;
                                    hourly.push((hh, temp, code, day));
                                }
                            }
                        }
                    }
                    return Ok(Weather {
                        temp: c["temperature_2m"].as_f64().unwrap_or(0.0),
                        humidity: c["relative_humidity_2m"].as_f64().unwrap_or(0.0),
                        code: c["weather_code"].as_i64().unwrap_or(0) as i32,
                        wind: c["wind_speed_10m"].as_f64().unwrap_or(0.0),
                        max: v["daily"]["temperature_2m_max"][0].as_f64().unwrap_or(0.0),
                        min: v["daily"]["temperature_2m_min"][0].as_f64().unwrap_or(0.0),
                        is_day: c["is_day"].as_i64().unwrap_or(1) != 0,
                        hourly,
                    });
                }
                Err(e) => last_err = e.to_string(),
            },
            Err(e) => last_err = e.to_string(),
        }
    }
    Err(last_err)
}

pub fn weather_label(code: i32) -> &'static str {
    match code {
        0 => "Cerah", 1..=2 => "Cerah berawan", 3 => "Berawan", 45 | 48 => "Berkabut",
        51..=57 => "Gerimis", 61..=67 => "Hujan", 80..=82 => "Hujan deras",
        95..=99 => "Badai petir", _ => "Berawan",
    }
}

#[derive(Clone, Debug)]
pub struct LyricLine { pub at: f64, pub text: String }

fn clean_title(t: &str) -> String {
    // Judul SMTC sering kotor: "Lagu (Official Video) [4K] ft. X" -> "Lagu"
    let mut out = String::new(); let mut depth = 0i32;
    for c in t.chars() {
        match c { '(' | '[' => depth += 1, ')' | ']' => depth = (depth - 1).max(0),
            _ if depth == 0 => out.push(c), _ => {} }
    }
    let low = out.to_lowercase();
    for cut in [" feat.", " ft.", " featuring", " - official", " |"] {
        if let Some(i) = low.find(cut) { out.truncate(i); break; }
    }
    out.trim().trim_end_matches('-').trim().to_string()
}

fn parse_lrc(lrc: &str) -> Vec<LyricLine> {
    let mut lines = Vec::new();
    for raw in lrc.lines() {
        let mut rest = raw.trim();
        let mut times = Vec::new();
        while rest.starts_with('[') {
            let Some(end) = rest.find(']') else { break };
            let tag = &rest[1..end];
            let mut parts = tag.split(':');
            let (Some(m), Some(sec)) = (parts.next(), parts.next()) else { break };
            let (Ok(m), Ok(sec)) = (m.parse::<f64>(), sec.parse::<f64>()) else { break };
            times.push(m * 60.0 + sec);
            rest = rest[end + 1..].trim_start();
        }
        if times.is_empty() { continue; }
        for at in times { lines.push(LyricLine { at, text: rest.trim().to_string() }); }
    }
    lines.sort_by(|a, b| a.at.partial_cmp(&b.at).unwrap_or(std::cmp::Ordering::Equal));
    lines
}

/// Lirik sinkron LRCLIB untuk media SMTC platform apa pun (Spotify/YouTube/
/// browser/dll — yang penting judul+artis+durasi dari sesi media Windows).
/// Return (baris, tersinkron?). Plain lyrics = timing estimasi merata.
pub fn fetch_lyrics(title: &str, artist: &str, album: &str, duration: f64)
    -> Result<(Vec<LyricLine>, bool), String> {
    let title = clean_title(title);
    let artist = artist.split(',').next().unwrap_or(artist).trim();
    if title.is_empty() { return Err("judul kosong".into()); }
    // 1) exact get dengan durasi (paling akurat sinkronnya)
    if duration > 5.0 {
        let url = format!("https://lrclib.net/api/get?track_name={}&artist_name={}&album_name={}&duration={}",
            urlencode(&title), urlencode(artist), urlencode(album), duration.round() as i64);
        if let Ok(resp) = agent().get(&url).call() {
            if let Ok(v) = resp.into_json::<Value>() {
                if let Some(lrc) = v["syncedLyrics"].as_str() {
                    let lines = parse_lrc(lrc);
                    if !lines.is_empty() { return Ok((lines, true)); }
                }
            }
        }
    }
    // 2) search: pilih kandidat synced dengan durasi paling dekat
    let q = urlencode(&format!("{title} {artist}"));
    let v: Value = agent().get(&format!("https://lrclib.net/api/search?q={q}"))
        .call().map_err(|e| e.to_string())?
        .into_json().map_err(|e| e.to_string())?;
    let arr = v.as_array().ok_or("lirik tidak ditemukan")?;
    let mut best: Option<(&Value, f64)> = None;
    for cand in arr.iter().take(12) {
        if cand["syncedLyrics"].as_str().is_none() { continue; }
        let d = cand["duration"].as_f64().unwrap_or(0.0);
        let diff = if duration > 5.0 && d > 0.0 { (d - duration).abs() } else { 999.0 };
        if best.map(|(_, bd)| diff < bd).unwrap_or(true) { best = Some((cand, diff)); }
    }
    if let Some((cand, _)) = best {
        let lines = parse_lrc(cand["syncedLyrics"].as_str().unwrap_or(""));
        if !lines.is_empty() { return Ok((lines, true)); }
    }
    // 3) fallback plain: timing estimasi merata sepanjang lagu
    for cand in arr.iter().take(5) {
        if let Some(plain) = cand["plainLyrics"].as_str() {
            let texts: Vec<String> = plain.lines().map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty()).collect();
            if texts.is_empty() { continue; }
            let total = if duration > 5.0 { duration } else { texts.len() as f64 * 4.0 };
            let step = total / texts.len() as f64;
            return Ok((texts.into_iter().enumerate()
                .map(|(i, text)| LyricLine { at: i as f64 * step, text }).collect(), false));
        }
    }
    Err("lirik tidak ditemukan".into())
}

pub fn gemini_chat(key: &str, persona: &str, address: &str, history: &[(bool, String)], msg: &str) -> Result<String, String> {
    if key.trim().is_empty() { return Err("API key Gemini belum diisi, Mr Wan. Isi di Settings Agent.".into()); }
    let system = format!(
        "Kamu {persona}, agent/friend di dalam Nomad, notch app milik {address}. \
         Bahasa Indonesia santai, pakai 'gw', panggil dia {address}. Jawab singkat, konkret, \
         jangan mengarang fakta. Kamu di pill kecil, jadi ringkas."
    );
    let mut contents: Vec<Value> = Vec::new();
    for (from_user, text) in history.iter().rev().take(12).rev() {
        contents.push(json!({"role": if *from_user {"user"} else {"model"}, "parts":[{"text": text}]}));
    }
    contents.push(json!({"role":"user","parts":[{"text": msg}]}));
    let body = json!({
        "systemInstruction": {"parts":[{"text": system}]},
        "contents": contents,
    });
    let v: Value = agent()
        .post("https://generativelanguage.googleapis.com/v1beta/models/gemini-2.5-flash:generateContent")
        .set("x-goog-api-key", key.trim())
        .send_json(body).map_err(|e| format!("Gemini gagal: {e}"))?
        .into_json().map_err(|e| e.to_string())?;
    v["candidates"][0]["content"]["parts"][0]["text"]
        .as_str().map(|s| s.trim().to_string())
        .ok_or_else(|| "Gemini tidak memberi jawaban.".to_string())
}

pub struct UpdateInfo { pub version: String, pub url: String, pub sha256: String, pub notes: String }

fn parse_version(s: &str) -> Option<Vec<u64>> {
    let core = s.trim().trim_start_matches('v').split(['-', '+']).next()?;
    if core.is_empty() { return None; }
    core.split('.').map(|p| p.parse::<u64>().ok()).collect()
}

/// True only when `candidate` is strictly newer than `current`.
/// 0.4.6 vs 0.6.2 must be false: never downgrade.
pub fn is_newer(candidate: &str, current: &str) -> bool {
    match (parse_version(candidate), parse_version(current)) {
        (Some(mut a), Some(mut b)) => {
            let n = a.len().max(b.len());
            a.resize(n, 0); b.resize(n, 0);
            a > b
        }
        _ => false,
    }
}

/// Win32 updater manifest only. Schema: {version, url, sha256, notes}.
/// The old Tauri latest.json (platforms.windows-x86_64, NSIS 0.4.6) is
/// rejected on purpose: installing it over 0.6.x is a downgrade.
/// SHA256 is required and verified before running.
pub fn check_update(current: &str) -> Result<Option<UpdateInfo>, String> {
    let v: Value = agent()
        .get("https://github.com/bywanOS/Nomad/releases/latest/download/latest.json")
        .call().map_err(|e| format!("Update belum tersedia, coba lagi sebentar lagi. ({e})"))?
        .into_json().map_err(|e| e.to_string())?;
    let version = v["version"].as_str().unwrap_or("").trim_start_matches('v').to_string();
    if !is_newer(&version, current) { return Ok(None); }
    // Top-level url+sha256 only; no Tauri platforms fallback.
    let url = v["url"].as_str().unwrap_or("").to_string();
    let sha256 = v["sha256"].as_str().unwrap_or("").to_string();
    if url.is_empty() || sha256.is_empty() { return Ok(None); }
    Ok(Some(UpdateInfo {
        version,
        url,
        sha256,
        notes: v["notes"].as_str().unwrap_or("").to_string(),
    }))
}

pub fn urlencode(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => out.push(b as char),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

/// Download installer, verify SHA256 when the manifest provides one,
/// then launch it (NSIS passive) and let the caller exit.
pub fn download_and_install(info: &UpdateInfo) -> Result<(), String> {
    use sha2::{Digest, Sha256};
    use std::io::Read;
    // Second gate at install time, in case a stale manifest slips through.
    if !is_newer(&info.version, env!("CARGO_PKG_VERSION")) {
        return Err(format!("Update v{} ditolak: bukan versi lebih baru.", info.version));
    }
    if info.sha256.is_empty() {
        return Err("Update ditolak: manifest tanpa sha256.".into());
    }
    let mut resp = agent().get(&info.url).call().map_err(|e| format!("Unduh update gagal: {e}"))?;
    let mut bytes = Vec::new();
    resp.into_reader().take(200_000_000).read_to_end(&mut bytes).map_err(|e| e.to_string())?;
    {
        let digest = format!("{:x}", Sha256::digest(&bytes));
        if !digest.eq_ignore_ascii_case(&info.sha256) {
            return Err("Update ditolak: hash tidak cocok.".into());
        }
    }
    let ext = if info.url.to_lowercase().ends_with(".msi") { "msi" } else { "exe" };
    let path = std::env::temp_dir().join(format!("NOMAD-{}-setup.{}", info.version, ext));
    std::fs::write(&path, &bytes).map_err(|e| e.to_string())?;
    if ext == "msi" { std::process::Command::new("msiexec").arg("/i").arg(&path).spawn().map_err(|e| e.to_string())?; } else { std::process::Command::new(&path).arg("/S").spawn().map_err(|e| e.to_string())?; }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::is_newer;
    #[test]
    fn never_downgrades() {
        assert!(!is_newer("0.4.6", "0.6.2"));
        assert!(!is_newer("0.6.2", "0.6.2"));
        assert!(!is_newer("v0.6.1", "0.6.2"));
        assert!(is_newer("0.6.3", "0.6.2"));
        assert!(is_newer("0.7.0", "0.6.9"));
        assert!(is_newer("1.0", "0.9.9"));
        assert!(!is_newer("", "0.6.2"));
        assert!(!is_newer("abc", "0.6.2"));
    }
}

// --- Qur'an (equran.id API v2): teks Arab + Latin + terjemahan Indonesia
// + audio murottal PER AYAT 6 qari. Audio per ayat = sinkron ayat di pill
// persis, tanpa tebak timestamp audio full.
pub const QARI_NAMES: [&str; 6] = [
    "Abdullah Al-Juhany", "Abdul Muhsin Al-Qasim", "Abdurrahman as-Sudais",
    "Ibrahim Al-Dossari", "Misyari Rasyid Al-Afasi", "Yasser Al-Dosari",
];

#[derive(Clone, Debug)]
pub struct QuranAyah {
    pub nomor: i32, pub arab: String, pub latin: String, pub indo: String,
    pub audio: [String; 6],
}
#[derive(Clone, Debug)]
pub struct QuranSurah {
    pub nomor: i32, pub nama: String, pub nama_latin: String,
    pub jumlah_ayat: i32, pub arti: String, pub ayat: Vec<QuranAyah>,
}
#[derive(Clone, Debug)]
pub struct QuranSurahInfo { pub nomor: i32, pub nama_latin: String, pub jumlah_ayat: i32 }

pub fn fetch_quran_surah(nomor: i32) -> Result<QuranSurah, String> {
    let nomor = nomor.clamp(1, 114);
    let mut last_err = String::new();
    for _ in 0..2 {
        match agent().get(&format!("https://equran.id/api/v2/surat/{nomor}")).call() {
            Ok(resp) => match resp.into_json::<Value>() {
                Ok(v) => {
                    let d = &v["data"];
                    let ayat_arr = match d["ayat"].as_array() {
                        Some(a) if !a.is_empty() => a.clone(),
                        _ => { last_err = "respons Qur'an kosong".into(); continue; }
                    };
                    let ayat = ayat_arr.iter().map(|a| {
                        let mut audio: [String; 6] = Default::default();
                        for i in 0..6 {
                            audio[i] = a["audio"][format!("{:02}", i + 1)].as_str().unwrap_or("").to_string();
                        }
                        QuranAyah {
                            nomor: a["nomorAyat"].as_i64().unwrap_or(0) as i32,
                            arab: a["teksArab"].as_str().unwrap_or("").to_string(),
                            latin: a["teksLatin"].as_str().unwrap_or("").to_string(),
                            indo: a["teksIndonesia"].as_str().unwrap_or("").to_string(),
                            audio,
                        }
                    }).collect();
                    return Ok(QuranSurah {
                        nomor: d["nomor"].as_i64().unwrap_or(nomor as i64) as i32,
                        nama: d["nama"].as_str().unwrap_or("").to_string(),
                        nama_latin: d["namaLatin"].as_str().unwrap_or("").to_string(),
                        jumlah_ayat: d["jumlahAyat"].as_i64().unwrap_or(0) as i32,
                        arti: d["arti"].as_str().unwrap_or("").to_string(),
                        ayat,
                    });
                }
                Err(e) => last_err = e.to_string(),
            },
            Err(e) => last_err = e.to_string(),
        }
    }
    Err(format!("Qur'an gagal dimuat: {last_err}"))
}

pub fn fetch_quran_list() -> Result<Vec<QuranSurahInfo>, String> {
    let v: Value = agent().get("https://equran.id/api/v2/surat")
        .call().map_err(|e| format!("Daftar surah gagal: {e}"))?
        .into_json().map_err(|e| e.to_string())?;
    let arr = v["data"].as_array().ok_or("daftar surah kosong")?;
    let list: Vec<QuranSurahInfo> = arr.iter().map(|d| QuranSurahInfo {
        nomor: d["nomor"].as_i64().unwrap_or(0) as i32,
        nama_latin: d["namaLatin"].as_str().unwrap_or("").to_string(),
        jumlah_ayat: d["jumlahAyat"].as_i64().unwrap_or(0) as i32,
    }).collect();
    if list.len() < 100 { return Err("daftar surah tidak lengkap".into()); }
    Ok(list)
}

/// Unduh audio ayat ke cache lokal (sekali, lalu offline). RAM ringan:
/// file di disk, diputar MCI streaming dari file.
pub fn quran_audio_file(url: &str, qari: i32, surah: i32, ayah: i32) -> Result<std::path::PathBuf, String> {
    if url.is_empty() { return Err("audio ayat ini tidak tersedia buat qari itu".into()); }
    let base = std::env::var_os("LOCALAPPDATA").map(std::path::PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    let dir = base.join("NOMAD").join("quran-cache");
    let _ = std::fs::create_dir_all(&dir);
    let path = dir.join(format!("{:02}-{:03}-{:03}.mp3", qari + 1, surah, ayah));
    if std::fs::metadata(&path).map(|m| m.len() > 2048).unwrap_or(false) {
        return Ok(path);
    }
    use std::io::Read;
    let mut resp = agent().get(url).call().map_err(|e| format!("Unduh murottal gagal: {e}"))?;
    let mut bytes = Vec::new();
    resp.into_reader().take(30_000_000).read_to_end(&mut bytes).map_err(|e| e.to_string())?;
    if bytes.len() < 2048 { return Err("audio murottal kosong dari server".into()); }
    let tmp = path.with_extension("mp3.tmp");
    std::fs::write(&tmp, &bytes).map_err(|e| e.to_string())?;
    let _ = std::fs::rename(&tmp, &path);
    Ok(path)
}
