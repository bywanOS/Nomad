// NOMAD Win32 full 0.6.0 — Direct2D/DirectWrite, layered alpha window,
// backend Rust reuse dari Tauri/Slint (backend.rs/services.rs/state.rs).
// Tanpa WebView2, tanpa window region: title bar mustahil muncul.
#![windows_subsystem = "windows"]
mod backend; mod icons; mod services; mod state;
use state::{AppData, ChatMsg, Note, ShelfItem, Task};
use std::ffi::c_void;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::time::Instant;
use windows::core::{w, Interface, PCWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Foundation::Numerics::Matrix3x2;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::DirectWrite::*;
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::SystemInformation::GetLocalTime;
use windows::Win32::System::Threading::CreateMutexW;
use windows::Win32::UI::Controls::WM_MOUSELEAVE;
use windows::Win32::UI::HiDpi::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

const EAR_IDLE: f32 = 12.0; const EAR_EXP: f32 = 18.0; // persis ear SVG Slint 18x18 yang di-ACC // kuping Island morph ikut spring
const WAVE_W: f32 = 24.5; // 5 bar 2.5 + gap 2 + dot 3 (kecil persis Tauri, dipadatkan)
const PAD: f32 = 16.0; const GAP: f32 = 8.0; const CARD_PAD: f32 = 14.0; // gap satu token
const TIMER_ANIM: usize = 1; const TIMER_COLLAPSE: usize = 2;
const TIMER_CLOCK: usize = 3; const TIMER_TICK: usize = 4; const TIMER_HOVER: usize = 5; const TIMER_QURAN: usize = 6;
const TRAY_ID: u32 = 1; const WM_TRAY: u32 = WM_APP + 1;
const WM_SHOW: u32 = WM_APP + 2; const WM_ASYNC: u32 = WM_APP + 3;
const CMD_OPEN: usize = 101; const CMD_HIDE: usize = 102; const CMD_QUIT: usize = 103;
static mut NAV_TX: f32 = 0.0; static mut NAV_TW: f32 = 0.0;
const QUICK: [(&str,&str); 12] = [
 ("moon-stars","Nyala"),("lock","Kunci"),("scissors","Snip"),("squares-four","Settings"),
 ("speaker-high","Mute"),("wifi-high","Wi-Fi"),("bell","Fokus"),("sun","Cerah"),
 ("coffee","Pomodoro"),("drop","Minum"),("book-open","Murottal"),("folder-open","Explorer")];
const PAGES: [&str; 11] = ["Home","Dash","ToDo","Note","Shelf","Islamic","Qur'an","Health","System","Agent","Settings"];
const PAGE_H: [f32; 11] = [226.0,240.0,276.0,312.0,216.0,258.0,384.0,218.0,274.0,258.0,386.0];
const PRAYER_NAMES: [&str; 5] = ["Subuh","Dzuhur","Ashar","Maghrib","Isya"];
const VERSES: [&str; 7] = [
 "“Sesungguhnya bersama kesulitan ada kemudahan.” — QS. Asy-Syarh: 6",
 "“Cukuplah Allah menjadi penolong kami.” — QS. Ali 'Imran: 173",
 "“Allah tidak membebani seseorang melainkan sesuai kesanggupannya.” — QS. Al-Baqarah: 286",
 "“Maka ingatlah kepada-Ku, Aku pun akan ingat kepadamu.” — QS. Al-Baqarah: 152",
 "“Dan Dia bersama kamu di mana saja kamu berada.” — QS. Al-Hadid: 4",
 "“Sesungguhnya Allah beserta orang-orang yang sabar.” — QS. Al-Baqarah: 153",
 "“Barangsiapa bertakwa kepada Allah, Dia akan membukakan jalan keluar.” — QS. At-Talaq: 2"];
const THEMES: [(&str,(f32,f32,f32)); 11] = [
 ("Classic",(0.90,0.16,0.20)),("Midnight",(0.35,0.55,1.0)),("Tokyo Night",(0.48,0.63,1.0)),
 ("Nord",(0.53,0.75,0.82)),("Dracula",(1.0,0.47,0.78)),("Gruvbox",(0.98,0.74,0.18)),
 ("Rosé Pine",(0.92,0.60,0.69)),("Sunset",(1.0,0.48,0.25)),("Forest",(0.35,0.85,0.45)),
 ("Ocean",(0.15,0.75,0.85)),("Mono",(0.85,0.85,0.88))];
const CITIES: [&str; 14] = ["Depok","Jakarta","Bogor","Tangerang","Bekasi","Bandung","Semarang","Yogyakarta","Surabaya","Medan","Palembang","Makassar","Denpasar","Batam"];

fn log(msg: &str) {
    use std::io::Write;
    let dir = std::env::var_os("LOCALAPPDATA").map(|d| std::path::PathBuf::from(d).join("NOMAD"))
        .unwrap_or_else(|| std::path::PathBuf::from("."));
    let _ = std::fs::create_dir_all(&dir);
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(dir.join("nomad.log")) {
        let n = unsafe { GetLocalTime() };
        let _ = writeln!(f, "{:02}:{:02}:{:02} {}", n.wHour, n.wMinute, n.wSecond, msg);
    }
}
fn color(r:f32,g:f32,b:f32,a:f32)->D2D1_COLOR_F{D2D1_COLOR_F{r,g,b,a}}
fn pt(x:f32,y:f32)->D2D_POINT_2F{D2D_POINT_2F{x,y}}
fn rect(l:f32,t:f32,r:f32,b:f32)->D2D_RECT_F{D2D_RECT_F{left:l,top:t,right:r,bottom:b}}
fn lerp(a:f32,b:f32,t:f32)->f32{a+(b-a)*t}
fn smooth(t:f32)->f32{let t=t.clamp(0.0,1.0);t*t*(3.0-2.0*t)}
fn spring(cur:&mut f32,vel:&mut f32,target:f32,dt:f32,k:f32,c:f32){let a=k*(target-*cur)-c**vel;*vel+=a*dt;*cur+=*vel*dt;}
#[derive(Clone,Copy)] struct Now{y:i32,mo:u32,d:u32,dow:u32,h:u32,mi:u32,s:u32}
fn now()->Now{let n=unsafe{GetLocalTime()};Now{y:n.wYear as i32,mo:n.wMonth as u32,d:n.wDay as u32,dow:n.wDayOfWeek as u32,h:n.wHour as u32,mi:n.wMinute as u32,s:n.wSecond as u32}}
fn days_from_civil(y:i32,m:u32,d:u32)->i64{let y=if m<=2{y-1}else{y} as i64;let era=if y>=0{y}else{y-399}/400;let yoe=y-era*400;let mp=if m>2{m-3}else{m+9} as i64;let doy=(153*mp+2)/5+d as i64-1;era*146097+yoe*365+yoe/4-yoe/100+doy-719468}
fn civil_from_days(z:i64)->(i32,u32,u32){let z=z+719468;let era=if z>=0{z}else{z-146096}/146097;let doe=z-era*146097;let yoe=(doe-doe/1460+doe/36524-doe/146096)/365;let y=yoe+era*400;let doy=doe-(365*yoe+yoe/4-yoe/100);let mp=(5*doy+2)/153;let d=(doy-(153*mp+2)/5+1) as u32;let m=if mp<10{mp+3}else{mp-9} as u32;(y as i32+if m<=2{1}else{0},m,d)}
fn hijri(n:&Now)->String{let jd=days_from_civil(n.y,n.mo,n.d)+2440588;let l=jd-1948440+10632;let ny=(l-1)/10631;let l2=l-10631*ny+354;let j=((10985-l2)/5316)*((50*l2)/17719)+(l2/5670)*((43*l2)/15238);let l3=l2-((30-j)/15)*((17719*j)/50)-(j/16)*((15238*j)/43)+29;let month=(24*l3)/709;let day=l3-(709*month)/24;let year=30*ny+j-30;let months=["Muharram","Safar","Rabiulawal","Rabiulakhir","Jumadilawal","Jumadilakhir","Rajab","Sya'ban","Ramadhan","Syawal","Dzulqa'dah","Dzulhijjah"];format!("{} {} {} H",day,months[((month-1).clamp(0,11)) as usize],year)}
fn clock_str(n:&Now,fmt:i32)->String{match fmt{1=>format!("{:02}:{:02}",n.h,n.mi),2=>format!("{}:{:02} {}",if n.h%12==0{12}else{n.h%12},n.mi,if n.h<12{"AM"}else{"PM"}),3=>format!("{:02}.{:02}.{:02}",n.h,n.mi,n.s),_=>format!("{:02}.{:02}",n.h,n.mi)}}
fn today_key(n:&Now)->String{format!("{:04}-{:02}-{:02}",n.y,n.mo,n.d)}
fn prayer_next(times:&[String;5],n:&Now)->(usize,i32){let cur=n.h as i32*60+n.mi as i32;let mins:Vec<i32>=times.iter().map(|t|{let mut i=t.split(':');i.next().and_then(|v|v.parse::<i32>().ok()).unwrap_or(0)*60+i.next().and_then(|v|v.parse::<i32>().ok()).unwrap_or(0)}).collect();for(i,&at) in mins.iter().enumerate(){if at>cur{return(i,at-cur)}} (0,1440-cur+mins[0])}
fn fmt_dur(sec:f64)->String{format!("{}:{:02}",(sec/60.0) as i32,(sec%60.0) as i32)}
fn gb(b:u64)->String{format!("{:.1} GB",b as f64/1e9)}
// Clipboard Win32 via extern manual (tanpa fitur windows baru / ubah Cargo).
extern "system"{
 fn OpenClipboard(hwnd:isize)->i32; fn CloseClipboard()->i32; fn EmptyClipboard()->i32;
 fn SetClipboardData(fmt:u32,h:isize)->isize; fn GetClipboardData(fmt:u32)->isize;
 fn GlobalAlloc(flags:u32,bytes:usize)->isize; fn GlobalLock(h:isize)->*mut u16;
 fn GlobalUnlock(h:isize)->i32; fn GlobalFree(h:isize)->isize; fn GlobalSize(h:isize)->usize;
}
const CF_UNICODETEXT:u32=13;
fn clip_get()->Option<String>{unsafe{
 if OpenClipboard(0)==0{return None}
 let h=GetClipboardData(CF_UNICODETEXT);
 let out=if h==0{None}else{
  let p=GlobalLock(h);
  if p.is_null(){None}else{
   let max=(GlobalSize(h)/2).min(1_000_000);
   let mut len=0usize; while len<max&&*p.add(len)!=0{len+=1}
   let s=String::from_utf16_lossy(std::slice::from_raw_parts(p,len));
   GlobalUnlock(h); Some(s)}};
 CloseClipboard(); out}}
fn clip_set(hwnd:HWND,text:&str)->bool{unsafe{
 if OpenClipboard(hwnd.0)==0{return false}
 EmptyClipboard();
 let wide:Vec<u16>=text.encode_utf16().chain(std::iter::once(0)).collect();
 let h=GlobalAlloc(0x0002,wide.len()*2); // GMEM_MOVEABLE
 if h==0{CloseClipboard();return false}
 let p=GlobalLock(h);
 if p.is_null(){GlobalFree(h);CloseClipboard();return false}
 std::ptr::copy_nonoverlapping(wide.as_ptr(),p,wide.len());
 GlobalUnlock(h);
 let ok=SetClipboardData(CF_UNICODETEXT,h)!=0;
 if !ok{GlobalFree(h);}
 CloseClipboard(); ok}}
// Offset teks selalu byte index di batas char.
fn u16_len(s:&str,byte:usize)->u32{s[..byte.min(s.len())].encode_utf16().count() as u32}
fn byte_at_u16(s:&str,pos:u32)->usize{
 let mut acc=0u32;
 for(i,c) in s.char_indices(){if acc>=pos{return i} acc+=c.len_utf16() as u32;}
 s.len()}
fn prev_char(s:&str,i:usize)->usize{if i==0{0}else{s[..i].char_indices().last().map(|(j,_)|j).unwrap_or(0)}}
fn next_char(s:&str,i:usize)->usize{if i>=s.len(){s.len()}else{i+s[i..].chars().next().map(|c|c.len_utf8()).unwrap_or(0)}}
fn is_word(c:char)->bool{c.is_alphanumeric()||c=='_'}
fn word_left(s:&str,mut i:usize)->usize{
 while i>0{let p=prev_char(s,i);let c=s[p..i].chars().next().unwrap();
  if is_word(c){break} i=p;}
 while i>0{let p=prev_char(s,i);let c=s[p..i].chars().next().unwrap();
  if !is_word(c){break} i=p;}
 i}
fn word_right(s:&str,mut i:usize)->usize{
 while i<s.len(){let c=s[i..].chars().next().unwrap();
  if is_word(c){break} i=next_char(s,i);}
 while i<s.len(){let c=s[i..].chars().next().unwrap();
  if !is_word(c){break} i=next_char(s,i);}
 i}
fn line_start(s:&str,i:usize)->usize{s[..i].rfind('\n').map(|j|j+1).unwrap_or(0)}
fn line_end(s:&str,i:usize)->usize{s[i..].find('\n').map(|j|i+j).unwrap_or(s.len())}

enum Msg{
 Prayer(Result<[String;5],String>), Weather(Result<services::Weather,String>),
 Media(backend::MediaSessionInfo), Wifi(backend::WifiStatus),
 Lyrics(Result<(Vec<services::LyricLine>,bool),String>,String), Agent(Result<String,String>), Toast(String),
 Shelf(Vec<backend::ShelfFile>), Volume(backend::VolumeStatus), Brightness(backend::BrightnessStatus),
 Quran(Result<services::QuranSurah,String>), QuranList(Result<Vec<services::QuranSurahInfo>,String>),
 QuranAudio(Result<std::path::PathBuf,String>,u64),
}
#[derive(Clone,Copy)] struct Hit{r:D2D_RECT_F,action:i32,arg:i32}
struct State{
 hwnd:HWND,factory:ID2D1Factory,target:ID2D1DCRenderTarget,mem_dc:HDC,dib:HBITMAP,dib_w:i32,dib_h:i32,dib_bits:*mut u32,mask_buf:Vec<u32>,
 mon:RECT,scale:f32,draw_count:u32,t:f32,t_to:f32,t_vel:f32,cur_h:f32,h_vel:f32,cur_ew:f32,ew_vel:f32,nav_x:f32,nav_w:f32,nav_vel:f32,nav_wvel:f32,anim_last:Option<Instant>,inside:bool,pinned:bool,hidden:bool,hide_t:f32,hide_vel:f32,last_tray:Option<Instant>,taskbar_created:u32,
 data:AppData,sys:backend::AppState,page:usize,stab:usize,hits:Vec<Hit>,focus:i32,modal:i32,
 task_input:String,chat_input:String,search_input:String,modal_input:String,note_idx:usize,todo_filter:usize,
 caret:usize,anchor:usize,undo:Vec<(i32,i32,String,usize,usize)>,redo:Vec<(i32,i32,String,usize,usize)>,
 last_type:Option<Instant>,input_rects:Vec<(i32,D2D_RECT_F)>,input_scroll:(f32,f32),input_scroll_manual:bool,list_scroll:[i32;4],sel_drag:bool,
 last_click:Option<(Instant,f32,f32,i32)>,clip_hist:Vec<String>,dw:IDWriteFactory,
 media:backend::MediaSessionInfo,wifi:backend::WifiStatus,battery:backend::BatteryStatus,
 prayer:Option<[String;5]>,weather:Option<services::Weather>,lyrics:Vec<services::LyricLine>,lyrics_key:String,lyrics_synced:bool,lyrics_idx:usize,lyrics_scroll:f32,lyrics_scroll_vel:f32,media_at:Option<Instant>,lyrics_demo:bool,
 stats:Option<backend::SystemStats>,hist:Vec<(f32,f32)>,volume:Option<backend::VolumeStatus>,brightness:Option<backend::BrightnessStatus>,
 pomo_left:i32,pomo_running:bool,pomo_break:bool,pomo_sessions:i32,agent_typing:bool,agent_done:Option<Instant>,
 toast:String,toast_at:Option<Instant>,drag:Option<Hit>,tx:Sender<Msg>,rx:Receiver<Msg>,heavy_at:Option<Instant>,weather_asked:bool,weather_err:String,weather_try:Option<Instant>,standby:bool,wave_phase:f32,
quran:Option<services::QuranSurah>,quran_list:Vec<services::QuranSurahInfo>,quran_loading:bool,quran_err:String,quran_idx:usize,quran_playing:bool,quran_paused:bool,quran_picker:bool,picker_page:usize,quran_token:u64,quran_pos_ms:i64,quran_len_ms:i64,quran_demo:bool,quran_scroll:f32,quran_scroll_vel:f32,
 f11:IDWriteTextFormat,f11b:IDWriteTextFormat,f12:IDWriteTextFormat,f13:IDWriteTextFormat,f15:IDWriteTextFormat,f20:IDWriteTextFormat,f28:IDWriteTextFormat,
 f11c:IDWriteTextFormat,f12c:IDWriteTextFormat,f13c:IDWriteTextFormat,f10:IDWriteTextFormat,
 f15l:IDWriteTextFormat,f28l:IDWriteTextFormat,f10c:IDWriteTextFormat,f40l:IDWriteTextFormat,f11r:IDWriteTextFormat,f12w:IDWriteTextFormat,f11w:IDWriteTextFormat,f11cw:IDWriteTextFormat,far22:IDWriteTextFormat,f14cw:IDWriteTextFormat,far15:IDWriteTextFormat,f13w:IDWriteTextFormat,icon_cache:Vec<(String,ID2D1Bitmap)>,
}
impl State{
 fn accent(&self,a:f32)->D2D1_COLOR_F{let c=THEMES[(self.data.settings.theme.clamp(0,10)) as usize].1;color(c.0,c.1,c.2,a)}
 fn persona(&self)->&'static str{if self.data.settings.persona==1{"ALLFAA"}else{"Wanna"}}
 fn idle_focus(&self)->String{
  if let Ok(v)=std::env::var("NOMAD_IDLE_FOCUS"){if !v.is_empty(){return v}}
  let n=now();
  if self.agent_typing&&self.data.settings.agent_status_pill{return format!("{} mikir…",self.persona())}
  if self.agent_done.map(|t|t.elapsed().as_secs()<4).unwrap_or(false){return format!("{} selesai",self.persona())}
  if self.quran_playing||self.quran_paused{
   if let Some(q)=&self.quran{if let Some(ay)=q.ayat.get(self.quran_idx){
    let arab:String=ay.arab.chars().take(26).collect();
    return format!("{} {}:{} {}",q.nama_latin,q.nomor,ay.nomor,arab);}}}
  if self.media.is_active&&self.media.is_playing&&self.data.settings.lyrics{
   if let Some(line)=self.lyrics.get(self.lyrics_idx){if !line.text.is_empty(){
    return line.text.chars().take(42).collect();}}}
  if self.pomo_running{return format!("{} {:02}:{:02}",if self.pomo_break{"Rehat"}else{"Fokus"},self.pomo_left/60,self.pomo_left%60)}
  if let Some(times)=&self.prayer{let(i,mins)=prayer_next(times,&n);if mins<=60{return format!("{} {}",PRAYER_NAMES[i],times[i].replace(':', "."))}}
  if self.media.is_active&&self.media.is_playing{return String::new()}
  if self.battery.is_charging{return format!("Mengisi {}%",self.battery.percentage.unwrap_or(0))}
  if let Some(p)=self.battery.percentage{if p<=15{return format!("Baterai {}%",p)}}
  if self.wifi.available&&!self.wifi.connected{return "Wi-Fi off".into()}
  String::new()
 }
 fn media_pos(&self)->f64{
  // Interpolasi posisi antar probe SMTC biar baris lirik pindah tepat waktu.
  if self.media.is_playing{
   if let Some(t)=self.media_at{
    let p=self.media.position_sec+t.elapsed().as_secs_f64();
    return if self.media.duration_sec>0.0{p.min(self.media.duration_sec)}else{p};}}
  self.media.position_sec
 }
 fn lyrics_update(&mut self){
  if self.lyrics.is_empty(){self.lyrics_idx=0;return}
  let pos=self.media_pos()+0.15;
  let mut idx=0usize;
  for(i,l) in self.lyrics.iter().enumerate(){if l.at<=pos{idx=i;}else{break}}
  if idx!=self.lyrics_idx{self.lyrics_idx=idx;self.kick_anim();}
 }
 fn ear(&self)->f32{if self.data.settings.mode==2{lerp(EAR_IDLE,EAR_EXP,smooth(self.t))}else{0.0}}
 // Island persis Tauri 0.4.6 (nomad.css/app.js): padding konten/topbar 18,
 // idle padding 14 gap 12; mode lain tetap token lama 16/8.
 fn island(&self)->bool{self.data.settings.mode==2}
 fn pad(&self)->f32{if self.island(){18.0}else{PAD}}
 fn idle_pad(&self)->f32{if self.island(){14.0}else{PAD}}
 fn idle_gap(&self)->f32{if self.island(){12.0}else{GAP}}
 fn dims(&self)->(f32,f32,f32,f32){ // w,h,radius,y-offset — semua ikut spring t (overshoot halus)
  let s=&self.data.settings;let mode=s.mode.clamp(0,2);
  let focus=self.idle_focus();
  // Lebar idle = jumlah isi + gap, sama persis dengan draw_idle (sekuensial),
  // supaya wave tidak pernah numpuk/nempel jam.
  let clock_w=if s.time_format==3{62.0}else if s.time_format==2{58.0}else{40.0};
  let ip=self.idle_pad();let ig=self.idle_gap();
  let focus_w=if focus.is_empty(){0.0}else{(focus.chars().count() as f32*7.2).min(300.0)+ig};
  let wave_w=if (self.media.is_playing||self.quran_playing)&&self.data.settings.wave{WAVE_W+ig}else{0.0};
  // Standby: NOMAD + jam + glyph semua dihitung, lebar ikut isi (tidak numpuk).
  let idle_w=if self.standby{ip+clock_w+ig+18.0+ip}
   else{(ip+clock_w+ig+focus_w+wave_w+18.0+ip).clamp(116.0,460.0)};
  let body=lerp(idle_w,self.cur_ew,self.t);
  let w=body+2.0*self.ear();
  // Island idle Tauri: idleH 26 + idleExtraH 8 = 34; expanded +4 buat
  // topbar 10/6 + konten padding-top 4 persis Tauri tanpa clip bawah.
  let idle_h=if mode==2{34.0}else{36.0};
  let exp_h=self.cur_h+if mode==2{4.0}else{0.0};
  let h=lerp(idle_h,exp_h,self.t).max(30.0);
  // Radius Island Tauri: idle 999px (full pill = h/2), expanded
  // pill-radius+17 (default Tauri 15+17=32; slider Win32 default 26
  // dipetakan +6 supaya default persis 32 dan slider tetap bergerak).
  let r=match mode{2=>lerp(idle_h/2.0,(s.radius+6.0).clamp(20.0,46.0),smooth(self.t)),1=>lerp(18.0,s.radius.clamp(14.0,40.0),smooth(self.t)),_=>lerp(18.0,26.0,smooth(self.t))};
  let y=if mode==1{lerp(0.0,8.0,smooth(self.t))}else{0.0};
  // Hide ala Poni: pill menyusut jadi garis tipis 148x10 di tepi atas,
  // hover garis -> pill muncul lagi.
  let ht=smooth(self.hide_t.clamp(0.0,1.0));
  if ht>0.0{(lerp(w,148.0,ht),lerp(h,10.0,ht),lerp(r,5.0,ht),lerp(y,0.0,ht))}
  else{(w,h,r,y)}
 }
 fn ensure_dib(&mut self,w_px:i32,h_px:i32){
  if w_px<=self.dib_w&&h_px<=self.dib_h&&!self.dib.is_invalid(){return}
  unsafe{
   if !self.dib.is_invalid(){let _=SelectObject(self.mem_dc,GetStockObject(NULL_BRUSH));let _=DeleteObject(self.dib);}
   let bmi=BITMAPINFO{bmiHeader:BITMAPINFOHEADER{biSize:std::mem::size_of::<BITMAPINFOHEADER>() as u32,biWidth:w_px,biHeight:-h_px,biPlanes:1,biBitCount:32,biCompression:BI_RGB.0,..Default::default()},..Default::default()};
   let mut bits:*mut c_void=std::ptr::null_mut();
   self.dib=CreateDIBSection(self.mem_dc,&bmi,DIB_RGB_COLORS,&mut bits,None,0).expect("DIB");
   SelectObject(self.mem_dc,self.dib);self.dib_bits=bits as *mut u32;self.dib_w=w_px;self.dib_h=h_px;
  }
 }
 fn brush(&self,c:D2D1_COLOR_F)->ID2D1SolidColorBrush{unsafe{self.target.CreateSolidColorBrush(&c,None).expect("brush")}}
 fn ink(&self,a:f32)->ID2D1SolidColorBrush{self.brush(color(1.0,1.0,1.0,a))}
 fn dim(&self,a:f32)->ID2D1SolidColorBrush{self.brush(color(0.66,0.66,0.70,a))}
 fn faint(&self,a:f32)->ID2D1SolidColorBrush{self.brush(color(0.42,0.42,0.47,a))}
 fn cardb(&self,a:f32)->ID2D1SolidColorBrush{self.brush(color(1.0,1.0,1.0,0.055*a))}
 fn accb(&self,a:f32)->ID2D1SolidColorBrush{self.brush(self.accent(a))}
 fn shape(&self,w:f32,h:f32,r:f32)->ID2D1PathGeometry{
  let mode=self.data.settings.mode.clamp(0,2);let seg=36;let mut pts=Vec::with_capacity(120);
  let arc=|pts:&mut Vec<D2D_POINT_2F>,cx:f32,cy:f32,rr:f32,a0:f32,a1:f32|{for i in 1..=seg{let a=a0+(a1-a0)*(i as f32/seg as f32);pts.push(pt(cx+rr*a.cos(),cy+rr*a.sin()))}};
  use std::f32::consts::{FRAC_PI_2,PI};
  if mode==2{let e=self.ear();let bw=w-2.0*e;
   pts.push(pt(0.0,0.0));pts.push(pt(w,0.0));
   arc(&mut pts,w,e,e,-FRAC_PI_2,-PI); // kuping kanan cekung: pusat (w,e) persis ear-right.svg
   pts.push(pt(e+bw,h-r));arc(&mut pts,e+bw-r,h-r,r,0.0,FRAC_PI_2);
   pts.push(pt(e+r,h));arc(&mut pts,e+r,h-r,r,FRAC_PI_2,PI);
   pts.push(pt(e,e));arc(&mut pts,0.0,e,e,0.0,-FRAC_PI_2); // kuping kiri cekung: pusat (0,e) persis ear-left.svg
  }else if mode==1{
   pts.push(pt(r,0.0));pts.push(pt(w-r,0.0));arc(&mut pts,w-r,r,r,-FRAC_PI_2,0.0);
   pts.push(pt(w,h-r));arc(&mut pts,w-r,h-r,r,0.0,FRAC_PI_2);
   pts.push(pt(r,h));arc(&mut pts,r,h-r,r,FRAC_PI_2,PI);
   pts.push(pt(0.0,r));arc(&mut pts,r,r,r,PI,PI+FRAC_PI_2);
  }else{
   pts.push(pt(0.0,0.0));pts.push(pt(w,0.0));pts.push(pt(w,h-r));
   arc(&mut pts,w-r,h-r,r,0.0,FRAC_PI_2);pts.push(pt(r,h));arc(&mut pts,r,h-r,r,FRAC_PI_2,PI);pts.push(pt(0.0,0.0));
  }
  unsafe{let geo=self.factory.CreatePathGeometry().expect("geo");let sink=geo.Open().expect("sink");
   sink.BeginFigure(pts[0],D2D1_FIGURE_BEGIN_FILLED);sink.AddLines(&pts[1..]);
   sink.EndFigure(D2D1_FIGURE_END_CLOSED);sink.Close().expect("close");geo}
 }
 fn arc_geo(&self,cx:f32,cy:f32,r:f32,a0:f32,a1:f32)->ID2D1PathGeometry{
  let seg=28;let pts:Vec<_>=(0..=seg).map(|i|{let a=a0+(a1-a0)*(i as f32/seg as f32);pt(cx+r*a.cos(),cy+r*a.sin())}).collect();
  unsafe{let geo=self.factory.CreatePathGeometry().expect("arc");let sink=geo.Open().expect("sink");
   sink.BeginFigure(pts[0],D2D1_FIGURE_BEGIN_HOLLOW);sink.AddLines(&pts[1..]);
   sink.EndFigure(D2D1_FIGURE_END_OPEN);sink.Close().expect("close");geo}
 }
 fn text(&self,s:&str,fmt:&IDWriteTextFormat,r:D2D_RECT_F,b:&ID2D1SolidColorBrush){
  let wide:Vec<u16>=s.encode_utf16().collect();
  unsafe{self.target.DrawText(&wide,fmt,&r,b,D2D1_DRAW_TEXT_OPTIONS_CLIP,DWRITE_MEASURING_MODE_NATURAL);}
 }
 fn rr(&self,r:D2D_RECT_F,rad:f32,b:&ID2D1SolidColorBrush){unsafe{self.target.FillRoundedRectangle(&D2D1_ROUNDED_RECT{rect:r,radiusX:rad,radiusY:rad},b);}}
 fn line(&self,x0:f32,y0:f32,x1:f32,y1:f32,b:&ID2D1SolidColorBrush,w:f32){unsafe{let _=self.target.DrawLine(pt(x0,y0),pt(x1,y1),b,w,None);}}
 fn circle(&self,cx:f32,cy:f32,r:f32,b:&ID2D1SolidColorBrush){unsafe{self.target.FillEllipse(&D2D1_ELLIPSE{point:pt(cx,cy),radiusX:r,radiusY:r},b);}}
 fn hit(&mut self,r:D2D_RECT_F,action:i32,arg:i32){self.hits.push(Hit{r,action,arg});}
 fn text_w(&self,s:&str,fmt:&IDWriteTextFormat)->f32{
  // Lebar teks asli DirectWrite: grup ikon+label center optik, bukan tebakan.
  let wide:Vec<u16>=s.encode_utf16().collect();
  match unsafe{self.dw.CreateTextLayout(&wide,fmt,100000.0,100.0)}{
   Ok(layout)=>{let mut m=DWRITE_TEXT_METRICS::default();
    unsafe{let _=layout.GetMetrics(&mut m);} m.width}
   Err(_)=>s.chars().count() as f32*6.5}}
 fn btn(&mut self,r:D2D_RECT_F,label:&str,primary:bool,a:f32,action:i32,arg:i32){
  if primary{self.rr(r,9.0,&self.accb(a));}else{self.rr(r,9.0,&self.cardb(a));}
  let b=if primary{self.brush(color(0.03,0.03,0.04,a))}else{self.ink(a)};
  self.text(label,&self.f12c.clone(),r,&b);self.hit(r,action,arg);
 }
 fn icon(&mut self,name:&'static str,cx:f32,cy:f32,size:f32,b:&ID2D1SolidColorBrush){
  // FillOpacityMask diam di DC render target -> bitmap BGRA premultiplied ditint warna brush
  let c=unsafe{b.GetColor()};
  // Downscale mask 96 -> ~3x ukuran tampil dgn box-average: DrawBitmap
  // linear 8x mengalias (palang plus hilang), ini bikin ikon kecil utuh.
  let px=((size*3.0).round() as usize).clamp(24,icons::ICON_S);
  let key=format!("{name}:{px}:{:.2}:{:.2}:{:.2}:{:.2}",c.r,c.g,c.b,c.a);
  let bmp=if let Some((_,bmp))=self.icon_cache.iter().find(|(n,_)|*n==key){bmp.clone()}else{
   let Some(mask)=icons::icon_mask(name) else{return};
   let s96=icons::ICON_S;
   let mut bgra=Vec::with_capacity(px*px*4);
   for oy in 0..px{for ox in 0..px{
    let (x0,x1)=(ox*s96/px,((ox+1)*s96/px).max(ox*s96/px+1));
    let (y0,y1)=(oy*s96/px,((oy+1)*s96/px).max(oy*s96/px+1));
    let mut sum=0u32;let mut cnt=0u32;
    for yy in y0..y1{for xx in x0..x1{sum+=mask[yy*s96+xx] as u32;cnt+=1;}}
    let al=(sum as f32/cnt.max(1) as f32)/255.0*c.a;
    bgra.push((c.b*al*255.0) as u8);bgra.push((c.g*al*255.0) as u8);
    bgra.push((c.r*al*255.0) as u8);bgra.push((al*255.0) as u8);}}
   let props=D2D1_BITMAP_PROPERTIES{pixelFormat:D2D1_PIXEL_FORMAT{format:DXGI_FORMAT_B8G8R8A8_UNORM,alphaMode:D2D1_ALPHA_MODE_PREMULTIPLIED},dpiX:96.0,dpiY:96.0};
   let Ok(bmp)=(unsafe{self.target.CreateBitmap(D2D_SIZE_U{width:px as u32,height:px as u32},
    Some(bgra.as_ptr() as *const c_void),(px*4) as u32,&props)}) else{return};
   self.icon_cache.push((key,bmp.clone()));bmp};
  unsafe{let dst=rect(cx-size/2.0,cy-size/2.0,cx+size/2.0,cy+size/2.0);
   self.target.DrawBitmap(&bmp,Some(&dst),1.0,D2D1_BITMAP_INTERPOLATION_MODE_LINEAR,None);}
 }
 fn cat(&mut self,cx:f32,cy:f32,size:f32,a:f32){
  let ink=self.ink(a);self.icon("cat",cx,cy,size,&ink);
  let red=self.brush(color(1.0,0.23,0.19,a));self.icon("cat-pupils",cx,cy,size,&red);
 }
 fn btn_i(&mut self,r:D2D_RECT_F,icon:&'static str,label:&str,primary:bool,a:f32,action:i32,arg:i32){
  if primary{self.rr(r,9.0,&self.accb(a));}else{self.rr(r,9.0,&self.cardb(a));}
  let b=if primary{self.brush(color(0.03,0.03,0.04,a))}else{self.ink(a)};
  let tw=self.text_w(label,&self.f12.clone());let cx=(r.left+r.right)/2.0;let cy=(r.top+r.bottom)/2.0;
  let gw=tw+18.0;let gx0=cx-gw/2.0;
  if icon=="cat"{self.cat(gx0+7.0,cy,14.0,a);}else{self.icon(icon,gx0+7.0,cy,14.0,&b);}
  self.text(label,&self.f12.clone(),rect(gx0+18.0,r.top,r.right-2.0,r.bottom),&b);self.hit(r,action,arg);
 }
 fn card(&self,r:D2D_RECT_F,a:f32){
  if self.island(){self.rr(r,10.0,&self.brush(color(1.0,1.0,1.0,0.05*a)));
   unsafe{let _=self.target.DrawRoundedRectangle(&D2D1_ROUNDED_RECT{rect:r,radiusX:10.0,radiusY:10.0},&self.brush(color(1.0,1.0,1.0,0.09*a)),1.0,None);}}
  else{self.rr(r,14.0,&self.cardb(a));}}
 fn head(&self,x:f32,y:f32,label:&str,a:f32){self.text(label,&self.f10.clone(),rect(x,y,x+220.0,y+16.0),&self.faint(a));}
 // Header kartu persis Tauri .card-head: ikon 14 + gap 6 + label,
 // pusat ikon = pusat label (y+8), sama di semua halaman.
 fn head_i(&mut self,icon:&'static str,x:f32,y:f32,label:&str,a:f32){
  {let b=self.faint(a);self.icon(icon,x+7.0,y+8.0,14.0,&b);}
  self.text(label,&self.f10.clone(),rect(x+20.0,y,x+240.0,y+16.0),&self.faint(a));
 }
 fn slider(&self,r:D2D_RECT_F,frac:f32,a:f32){
  // Track + fill + thumb putih: slider harus kelihatan bisa digeser.
  let cy=(r.top+r.bottom)/2.0;
  self.rr(rect(r.left,cy-2.5,r.right,cy+2.5),2.5,&self.brush(color(1.0,1.0,1.0,0.16*a)));
  let w=(r.right-r.left)*frac.clamp(0.0,1.0);
  if w>2.0{self.rr(rect(r.left,cy-2.5,r.left+w,cy+2.5),2.5,&self.accb(a));}
  let tx=(r.left+w).clamp(r.left+7.0,r.right-7.0);
  self.circle(tx,cy,7.0,&self.ink(a));
  self.circle(tx,cy,3.0,&self.accb(a));
 }
 fn bar(&self,r:D2D_RECT_F,frac:f32,a:f32){self.bar_c(r,frac,self.accent(a),a);}
 fn bar_c(&self,r:D2D_RECT_F,frac:f32,c:D2D1_COLOR_F,a:f32){
  self.rr(r,(r.bottom-r.top)/2.0,&self.brush(color(1.0,1.0,1.0,0.10*a)));
  let w=(r.right-r.left)*frac.clamp(0.0,1.0);
  if w>3.0{self.rr(rect(r.left,r.top,r.left+w,r.bottom),(r.bottom-r.top)/2.0,&self.brush(c));}
 }
 fn toggle(&mut self,x:f32,y:f32,on:bool,a:f32,action:i32,arg:i32){
  let r=rect(x,y,x+38.0,y+22.0);
  self.rr(r,11.0,&if on{self.accb(a)}else{self.brush(color(1.0,1.0,1.0,0.14*a))});
  self.circle(if on{x+27.0}else{x+11.0},y+11.0,8.0,&self.ink(a));self.hit(r,action,arg);
 }
 fn glyph(&mut self,cx:f32,cy:f32,a:f32){
  // Glyph 18px persis proporsi Tauri (viewBox 24.5 -> 18): ring r7.9
  // stroke 1.15, arc maks 88% gap di bawah (tidak pernah full),
  // Wi-Fi 3 arc r2.5/4.55/6.6 stroke 0.95, dot r0.92, optik tengah.
  let pct=self.battery.percentage.unwrap_or(0) as f32/100.0;
  let col=if self.battery.percentage.map(|p|p<=10).unwrap_or(false)&&!self.battery.is_charging{color(1.0,0.18,0.18,a)}
   else if self.battery.percentage.map(|p|p<=20).unwrap_or(false){color(1.0,0.58,0.0,a)}else{color(0.576,1.0,0.576,a)};
  let a0=std::f32::consts::FRAC_PI_2+0.377; // 111.6 derajat, awal arc Tauri
  let span=std::f32::consts::TAU*0.88;
  let bg=self.arc_geo(cx,cy,7.9,a0,a0+span);
  unsafe{let _=self.target.DrawGeometry(&bg,&self.brush(color(0.15,0.15,0.17,a)),1.15,None);}
  if self.battery.has_battery&&pct>0.0{
   let fg=self.arc_geo(cx,cy,7.9,a0,a0+span*pct);
   unsafe{let _=self.target.DrawGeometry(&fg,&self.brush(col),1.15,None);}
  }
  let wy=cy+3.1;let wb=if self.wifi.connected{self.ink(a)}else{self.faint(a)};
  for r in [2.5f32,4.55,6.6]{let arc=self.arc_geo(cx,wy,r,-std::f32::consts::FRAC_PI_2-0.785,-std::f32::consts::FRAC_PI_2+0.785);
   unsafe{let _=self.target.DrawGeometry(&arc,&wb,0.95,None);}}
  self.circle(cx,wy,0.92,&wb);
  if !self.wifi.connected&&self.wifi.available{self.line(cx-4.5,cy-3.4,cx+4.5,cy+3.1,&self.brush(color(1.0,0.27,0.23,a)),0.95);}
  // Bolt di gap bawah ring saat ngecas ATAU colok AC (100% penuh flag
  // charging Windows mati, tapi bolt harus tetap kelihatan).
  if self.battery.is_charging||self.battery.ac_line{let b=self.brush(col);self.icon("lightning",cx,cy+6.6,8.5,&b);}
 }
 fn wave(&self,x:f32,cy:f32,a:f32){
  // Wave biru #45a3ff: 5 bar 2.5px gap 2px, tinggi maks 10, dot 3px.
  let blue=self.brush(color(0.271,0.639,1.0,a));
  for i in 0..5{let ph=self.wave_phase+i as f32*0.9;let h=if self.media.is_playing||self.quran_playing{3.0+7.0*(ph.sin()*0.5+0.5)}else{4.5};
   self.rr(rect(x+i as f32*4.5,cy-h/2.0,x+i as f32*4.5+2.5,cy+h/2.0),1.25,&blue);}
  self.circle(x+23.0,cy,1.5,&blue);
 }
 fn draw_idle(&mut self,w:f32,h:f32,a:f32){
  let ear=self.ear();let n=now();let ip=self.idle_pad();let ig=self.idle_gap();
  if self.standby{
   // Standby: idle hanya jam + glyph (tanpa tulisan NOMAD).
   let fmt=self.data.settings.time_format;
   let clock_w=if fmt==3{62.0}else if fmt==2{58.0}else{40.0};
   let x=ear+ip;
   self.text(&clock_str(&n,fmt),&self.f15l.clone(),rect(x,0.0,x+clock_w,h),&self.ink(a));
  }else{
   // Sekuensial: jam -> gap -> fokus -> gap -> wave -> gap -> glyph.
   let fmt=self.data.settings.time_format;
   let clock_w=if fmt==3{62.0}else if fmt==2{58.0}else{40.0};
   let mut x=ear+ip;
   self.text(&clock_str(&n,fmt),&self.f15l.clone(),rect(x,0.0,x+clock_w,h),&self.ink(a));
   x+=clock_w+ig;
   let focus=self.idle_focus();
   if !focus.is_empty(){
    let fw=(focus.chars().count() as f32*7.2).min(300.0);
    self.text(&focus,&self.f12.clone(),rect(x,0.0,x+fw,h),&self.dim(a));
    x+=fw+ig;
   }
   if (self.media.is_playing||self.quran_playing)&&self.data.settings.wave{self.wave(x,h/2.0,a);}
  }
  self.glyph(w-ear-ip-9.0,h/2.0,a);
 }
 fn draw_topbar(&mut self,w:f32,a:f32)->(f32,f32){
  // Island persis Tauri .top-bar: padding 10px 18px 6px, nav pill
  // bg white.05 border white.10 padding 2 gap 1, tombol h24 min-w24
  // ikon 13, aktif padding 0 9 ikon+label, gear 24x24 radius 999
  // ikon 13 (aktif bg ink, ikon hitam), glyph 18 rata kanan.
  // Mode lain: token lama persis (nav 7..37, ikon 14).
  let isl=self.island();let ear=self.ear();let pad=self.pad();
  let x0=ear+pad;let x1=w-ear-pad;let n=now();
  let days=["Sun","Mon","Tue","Wed","Thu","Fri","Sat"];
  let cy=if isl{24.0}else{22.0}; // pusat topbar: Island 10+14, lama 22
  self.text(&format!("{} \u{b7} {} {:02}",clock_str(&n,self.data.settings.time_format),days[(n.dow%7) as usize],n.d),
   &if isl{self.f11.clone()}else{self.f13.clone()},rect(x0,cy-14.0,x0+104.0,cy+14.0),&self.ink(a));
  let icons=["home","dashboard","todo","notes","shelf","islamic","book-open","health","system","agent"];
  let mods=self.data.settings.modules;
  let bw_of=|i:usize,page:usize|if isl{if page==i{35.0+PAGES[i].len() as f32*6.4}else{24.0}}
   else if page==i{38.0+PAGES[i].len() as f32*7.6}else{25.0};
  let gap=if isl{1.0}else{0.0};
  let mut nav_w=if isl{4.0}else{8.0};let mut first=true;
  for i in 0..10{if i>0&&!mods[i-1]{continue}if !first{nav_w+=gap}first=false;nav_w+=bw_of(i,self.page);}
  let nav_x0=w/2.0-nav_w/2.0;
  let nav_y0=if isl{10.0}else{7.0};let nav_h=if isl{28.0}else{30.0};
  if isl{self.rr(rect(nav_x0,nav_y0,nav_x0+nav_w,nav_y0+nav_h),14.0,&self.brush(color(1.0,1.0,1.0,0.05*a)));
   unsafe{let _=self.target.DrawRoundedRectangle(&D2D1_ROUNDED_RECT{rect:rect(nav_x0,nav_y0,nav_x0+nav_w,nav_y0+nav_h),radiusX:14.0,radiusY:14.0},&self.brush(color(1.0,1.0,1.0,0.10*a)),1.0,None);}}
  else{self.rr(rect(nav_x0,nav_y0,nav_x0+nav_w,nav_y0+nav_h),15.0,&self.cardb(a));}
  let inset=if isl{2.0}else{4.0};
  let mut ax=nav_x0+inset;first=true;
  for i in 0..10{if i>0&&!mods[i-1]{continue}if i==self.page{break}if !first{ax+=gap}first=false;ax+=bw_of(i,self.page);}
  let aw=bw_of(self.page,self.page);
  if self.page<10{
   if self.nav_x==0.0{self.nav_x=ax;self.nav_w=aw;}
   self.nav_target(ax,aw);
   let py=if isl{2.0}else{2.0};
   self.rr(rect(self.nav_x,nav_y0+py,self.nav_x+self.nav_w,nav_y0+nav_h-py),if isl{12.0}else{13.0},&self.ink(a));
  }
  let mut nx=nav_x0+inset;first=true;
  for i in 0..10{
   if i>0&&!mods[i-1]{continue}
   if !first{nx+=gap}first=false;
   let bw=bw_of(i,self.page);
   let active=i==self.page;
   let b=if active{self.brush(color(0.03,0.03,0.04,a))}else{self.dim(a)};
   if isl{
    if active{self.icon(icons[i],nx+15.5,cy,13.0,&b);
     self.text(PAGES[i],&self.f11.clone(),rect(nx+27.0,cy-12.0,nx+bw-4.0,cy+12.0),&b);}
    else{self.icon(icons[i],nx+bw/2.0,cy,13.0,&b);}
   }else{
    self.icon(icons[i],nx+12.5,cy,14.0,&b);
    if active{self.text(PAGES[i],&self.f12.clone(),rect(nx+24.0,cy-13.0,nx+bw-4.0,cy+13.0),&b);}
   }
   self.hit(rect(nx,nav_y0,nx+bw,nav_y0+nav_h),i as i32,0);nx+=bw;
  }
  // gear + glyph kanan rata pad; Island gap 5 (Tauri .top-right), lama 24
  let glyph_cx=x1-9.0;
  let gx=if isl{glyph_cx-9.0-5.0-12.0}else{glyph_cx-24.0};
  if self.page==10{
   if isl{self.circle(gx,cy,12.0,&self.ink(a));}
   else{self.circle(gx,cy,14.0,&self.cardb(a));}}
  {let b=if isl&&self.page==10{self.brush(color(0.03,0.03,0.04,a))}else{self.dim(a)};
   self.icon("gear",gx,cy,if isl{13.0}else{14.0},&b);}
  self.hit(rect(gx-15.0,nav_y0,gx+15.0,nav_y0+nav_h),10,0);
  // tombol hide ala Poni: mata dicoret, kiri gear, gap 8 dari gear
  let hx=gx-30.0;
  {let b=self.dim(a);self.icon("eye",hx,cy,if isl{13.0}else{14.0},&b);
   self.line(hx-6.0,cy+6.0,hx+6.0,cy-6.0,&b,1.4);}
  self.hit(rect(hx-13.0,nav_y0,hx+13.0,nav_y0+nav_h),320,0);
  self.glyph(glyph_cx,cy,a);
  (x0,x1)
 }
 fn nav_target(&mut self,ax:f32,aw:f32){
  // simpan target di velocity field terpisah lewat thread_local sederhana: pakai nav_vel sebagai koreksi langsung saat jauh
  // (spring sebenarnya jalan di anim_tick dengan target terakhir ini)
  unsafe{NAV_TX=ax;NAV_TW=aw;}
 }
 fn btn_mini(&mut self,r:D2D_RECT_F,icon:Option<&'static str>,label:&str,danger:bool,primary:bool,a:f32,action:i32,arg:i32){
  // Tombol mini toolbar ala Tauri .mini-btn: h24 radius7, ikon12+gap4+label11 rata tengah grup.
  if primary{self.rr(r,7.0,&self.accb(a));}
  else if danger{self.rr(r,7.0,&self.brush(color(1.0,0.35,0.35,0.10*a)));}
  else{self.rr(r,7.0,&self.brush(color(1.0,1.0,1.0,0.06*a)));}
  let b=if primary{self.brush(color(0.03,0.03,0.04,a))}
   else if danger{self.brush(color(1.0,0.45,0.45,a))}else{self.ink(a)};
  let tw=self.text_w(label,&self.f11b.clone());
  let gw=tw+if icon.is_some(){16.0}else{0.0};
  let cx=(r.left+r.right)/2.0;let cy=(r.top+r.bottom)/2.0;
  let mut tx=cx-gw/2.0;
  if let Some(ic)=icon{self.icon(ic,tx+6.0,cy,12.0,&b);tx+=16.0;}
  self.text(label,&self.f11b.clone(),rect(tx,r.top-1.0,r.right-2.0,r.bottom-1.0),&b);
  self.hit(r,action,arg);
 }
 fn input_box(&mut self,r:D2D_RECT_F,text:&str,placeholder:&str,focus_id:i32,a:f32){
  // Input ala Tauri .text-input/.note-textarea: bg gelap #0a0a0c, border line,
  // fokus border aksen. Caret + highlight seleksi + scroll ikut caret.
  if let Some(e)=self.input_rects.iter_mut().find(|(id,_)|*id==focus_id){e.1=r;}
  else{self.input_rects.push((focus_id,r));}
  let focused=self.focus==focus_id;
  self.rr(r,8.0,&self.brush(color(0.04,0.04,0.05,0.88*a)));
  unsafe{let _=self.target.DrawRoundedRectangle(&D2D1_ROUNDED_RECT{rect:r,radiusX:8.0,radiusY:8.0},
   &if focused{self.accb(a)}else{self.brush(color(1.0,1.0,1.0,0.09*a))},1.0,None);}
  let multi=focus_id==3;
  let inner=rect(r.left+10.0,r.top+if multi{8.0}else{0.0},r.right-8.0,r.bottom-if multi{6.0}else{0.0});
  let fmt=if multi{self.f12w.clone()}else{self.f12.clone()};
  if text.is_empty(){
   self.text(placeholder,&fmt,inner,&self.faint(a));
   if focused{let cy=(inner.top+inner.bottom)/2.0;
    let (y0,y1)=if multi{(inner.top,inner.top+15.0)}else{(cy-7.0,cy+7.0)};
    self.line(inner.left,y0,inner.left,y1,&self.ink(a),1.2);}
   self.hit(r,200,focus_id);return;
  }
  let wide:Vec<u16>=text.encode_utf16().collect();
  let max_w=if multi{inner.right-inner.left}else{100000.0};
  let max_h=if multi{100000.0}else{inner.bottom-inner.top};
  let Ok(layout)=(unsafe{self.dw.CreateTextLayout(&wide,&fmt,max_w,max_h)}) else{
   self.text(text,&fmt,inner,&self.ink(a));self.hit(r,200,focus_id);return};
  // caret/seleksi dalam byte teks asli; modal API key tampil bullet (• = 1 char)
  let masked=focus_id==6&&self.modal==1;
  let to_u16=|byte:usize|if masked{text[..byte.min(text.len())].chars().count() as u32}
   else{u16_len(text,byte)};
  let (mut sx,mut sy)=(0.0f32,0.0f32);
  if focused{
   let mut m=DWRITE_HIT_TEST_METRICS::default();
   let (mut cx,mut cy)=(0.0f32,0.0f32);
   unsafe{let _=layout.HitTestTextPosition(to_u16(self.caret.min(text.len())),false,&mut cx,&mut cy,&mut m);}
   if multi{
    sy=self.input_scroll.1;
    if !self.input_scroll_manual{
     if cy-sy<0.0{sy=cy;}
     if cy+m.height-sy>inner.bottom-inner.top{sy=cy+m.height-(inner.bottom-inner.top);}}
    let mut tm=DWRITE_TEXT_METRICS::default();unsafe{let _=layout.GetMetrics(&mut tm);}
    sy=sy.clamp(0.0,(tm.height-(inner.bottom-inner.top)).max(0.0));self.input_scroll=(0.0,sy);
   }else{
    sx=self.input_scroll.0;
    let vw=inner.right-inner.left;
    if cx-sx>vw-2.0{sx=cx-vw+2.0;}
    if cx-sx<0.0{sx=cx;}
    sx=sx.max(0.0);self.input_scroll=(sx,0.0);
   }
   unsafe{self.target.PushAxisAlignedClip(&inner,D2D1_ANTIALIAS_MODE_ALIASED);}
   // highlight seleksi di belakang teks
   let (s0,s1)=(self.anchor.min(self.caret),self.anchor.max(self.caret));
   if s1>s0{
    let mut buf=[DWRITE_HIT_TEST_METRICS::default();64];
    let mut count=0u32;
    let (p0,p1)=(to_u16(s0.min(text.len())),to_u16(s1.min(text.len())));
    unsafe{let _=layout.HitTestTextRange(p0,p1-p0,inner.left-sx,inner.top-sy,Some(&mut buf),&mut count);}
    for mm in buf.iter().take((count as usize).min(64)){
     self.rr(rect(mm.left,mm.top,mm.left+mm.width.max(2.0),mm.top+mm.height),2.0,
      &self.brush(self.accent(0.45*a)));}
   }
   unsafe{self.target.DrawTextLayout(pt(inner.left-sx,inner.top-sy),&layout,&self.ink(a),
    D2D1_DRAW_TEXT_OPTIONS_CLIP);}
   // caret
   self.line(inner.left+cx-sx,inner.top+cy-sy,inner.left+cx-sx,inner.top+cy+m.height-sy,&self.ink(a),1.2);
   unsafe{self.target.PopAxisAlignedClip();}
  }else{
   unsafe{self.target.PushAxisAlignedClip(&inner,D2D1_ANTIALIAS_MODE_ALIASED);
    self.target.DrawTextLayout(pt(inner.left,inner.top),&layout,&self.ink(a),D2D1_DRAW_TEXT_OPTIONS_CLIP);
    self.target.PopAxisAlignedClip();}
  }
  self.hit(r,200,focus_id);
 }
 fn page_home(&mut self,x0:f32,x1:f32,y:f32,h:f32,a:f32){
  let mid=x0+(x1-x0)*0.54;let n=now();
  // kiri musik
  self.card(rect(x0,y,mid-4.0,h-16.0),a);
  self.rr(rect(x0+14.0,y+14.0,x0+62.0,y+62.0),12.0,&self.brush(color(1.0,1.0,1.0,0.10*a)));
  {let b=self.accb(a);self.icon("music-notes",x0+38.0,y+38.0,26.0,&b);}
  if self.media.is_active&&!self.media.source_app.is_empty(){
   self.text(&self.media.source_app,&self.f10.clone(),rect(x0+70.0,y+12.0,mid-20.0,y+26.0),&self.faint(a));}
  let title=if self.media.is_active{self.media.title.clone()}else{"Tidak ada media aktif".into()};
  let artist=if self.media.is_active{self.media.artist.clone()}else{"Spotify / YouTube / browser".into()};
  self.text(&title,&self.f15l.clone(),rect(x0+70.0,y+24.0,mid-20.0,y+48.0),&self.ink(a));
  self.text(&artist,&self.f11.clone(),rect(x0+70.0,y+48.0,mid-20.0,y+66.0),&self.dim(a));
  if self.media.is_playing&&self.data.settings.wave{self.wave(mid-20.0-WAVE_W,y+24.0,a);}
  let mpos=self.media_pos();let frac=if self.media.duration_sec>0.0{(mpos/self.media.duration_sec) as f32}else{0.0};
  self.text(&fmt_dur(mpos),&self.f10.clone(),rect(x0+14.0,y+76.0,x0+48.0,y+92.0),&self.faint(a));
  self.bar(rect(x0+50.0,y+82.0,mid-66.0,y+86.0),frac,a);
  self.hit(rect(x0+50.0,y+74.0,mid-66.0,y+94.0),25,0);
  self.text(&format!("-{}",fmt_dur((self.media.duration_sec-mpos).max(0.0))),&self.f10.clone(),rect(mid-62.0,y+76.0,mid-20.0,y+92.0),&self.faint(a));
  let cy=h-52.0;let cx=(x0+mid-4.0)/2.0;
  self.btn(rect(cx-118.0,cy-15.0,cx-88.0,cy+15.0),"−",false,a,23,0);
  {let b=self.ink(a);self.icon("skip-back",cx-60.0,cy,20.0,&b);}self.hit(rect(cx-80.0,cy-16.0,cx-40.0,cy+16.0),20,0);
  self.circle(cx,cy,19.0,&self.ink(a));
  {let b=self.brush(color(0.03,0.03,0.04,a));self.icon(if self.media.is_playing{"play-pause"}else{"play"},cx,cy,18.0,&b);}
  self.hit(rect(cx-20.0,cy-20.0,cx+20.0,cy+20.0),21,0);
  {let b=self.ink(a);self.icon("skip-forward",cx+60.0,cy,20.0,&b);}self.hit(rect(cx+40.0,cy-16.0,cx+80.0,cy+16.0),22,0);
  self.btn(rect(cx+88.0,cy-15.0,cx+118.0,cy+15.0),"+",false,a,24,0);
  // kanan lirik / kalender
  let rx=mid+4.0;self.card(rect(rx,y,x1,h-16.0),a);
  if self.media.is_active&&self.data.settings.lyrics&&!self.lyrics.is_empty(){
   // Lirik kayak karaoke: baris aktif besar terang di tengah, sebelum/
   // sesudah redup, scroll spring ikut posisi lagu (SMTC semua platform).
   self.head_i("book-open",rx+14.0,y+12.0,
    if self.lyrics_synced{"LIRIK · SINKRON LRCLIB"}else{"LIRIK · LRCLIB"},a);
   let view=rect(rx+6.0,y+30.0,x1-6.0,h-24.0);
   let cy=(view.top+view.bottom)/2.0;let slot=34.0f32;
   unsafe{self.target.PushAxisAlignedClip(&view,D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);}
   let lo=(self.lyrics_idx as i32-3).max(0);
   let hi=(self.lyrics_idx as i32+3).min(self.lyrics.len() as i32-1);
   for i in lo..=hi{
    let line=&self.lyrics[i as usize];
    let top=cy+(i as f32-self.lyrics_scroll)*slot-slot/2.0;
    if top+slot<view.top||top>view.bottom{continue}
    let d=(i as f32-self.lyrics_scroll).abs();
    let fade=(1.0-d*0.42).clamp(0.18,1.0);
    if d<0.5{self.rr(rect(rx+10.0,top+1.0,x1-10.0,top+slot-1.0),10.0,
      &self.brush(color(0.27,0.64,1.0,0.12*a)));}
    let fmt=if d<0.5{self.f14cw.clone()}else{self.f11cw.clone()};
    let txt=if line.text.is_empty(){"♪"}else{&line.text};
    self.text(txt,&fmt,rect(rx+14.0,top,x1-14.0,top+slot),&self.ink(a*fade));
   }
   unsafe{self.target.PopAxisAlignedClip();}
  }else{
   let months=["JANUARI","FEBRUARI","MARET","APRIL","MEI","JUNI","JULI","AGUSTUS","SEPTEMBER","OKTOBER","NOVEMBER","DESEMBER"];
   self.head_i("calendar",rx+14.0,y+12.0,&format!("{} {}",months[((n.mo.max(1)-1)%12) as usize],n.y),a);
   let monday=(n.dow as i64+6)%7;let base=days_from_civil(n.y,n.mo,n.d)-monday;
   let labels=["Sen","Sel","Rab","Kam","Jum","Sab","Min"];let cw=(x1-rx-28.0)/7.0;
   for i in 0..7{let(_,_,dd)=civil_from_days(base+i);let cx2=rx+14.0+cw*i as f32+cw/2.0;
    self.text(labels[i as usize],&self.f10c.clone(),rect(cx2-cw/2.0,y+26.0,cx2+cw/2.0,y+40.0),&self.faint(a));
    if i as i64==monday{self.circle(cx2,y+54.0,13.0,&self.accb(a));}
    let b=if i as i64==monday{self.brush(color(1.0,1.0,1.0,a))}else{self.ink(a)};
    self.text(&dd.to_string(),&self.f12c.clone(),rect(cx2-cw/2.0,y+42.0,cx2+cw/2.0,y+66.0),&b);}
   self.head_i("clock",rx+14.0,y+72.0,"HARI INI",a);
   let mut ly=y+88.0;
   if let Some(times)=&self.prayer{let(i,mins)=prayer_next(times,&n);
    self.circle(rx+19.0,ly+8.0,3.5,&self.brush(color(0.35,0.9,0.45,a)));
    self.text(&format!("{} dalam {}",PRAYER_NAMES[i],if mins>=60{format!("{}j {} menit",mins/60,mins%60)}else{format!("{} menit",mins)}),
     &self.f12.clone(),rect(rx+28.0,ly,x1-14.0,ly+18.0),&self.brush(color(0.55,1.0,0.58,a)));ly+=20.0;}
   let tasks:Vec<String>=self.data.tasks.iter().filter(|t|!t.done).take(if self.prayer.is_some(){1}else{2}).map(|t|t.title.clone()).collect();
   if tasks.is_empty(){self.text("Tidak ada jadwal. Santai, Mr Wan.",&self.f12.clone(),rect(rx+14.0,ly,x1-14.0,ly+18.0),&self.dim(a));}
   for t in tasks{self.circle(rx+19.0,ly+8.0,3.0,&self.faint(a));
    self.text(&t,&self.f12.clone(),rect(rx+28.0,ly,x1-14.0,ly+18.0),&self.dim(a));ly+=20.0;}
   let day_frac=(n.h as f32*60.0+n.mi as f32)/1440.0;
   self.text(&format!("Hari berjalan {}%",(day_frac*100.0) as i32),&self.f10.clone(),rect(rx+14.0,h-50.0,x1-14.0,h-36.0),&self.faint(a));
   self.bar(rect(rx+14.0,h-32.0,x1-14.0,h-28.0),day_frac,a);
  }
 }
 fn poly(&self,pts:&[(f32,f32)],b:&ID2D1SolidColorBrush){
  if pts.len()<3{return}
  unsafe{let geo=self.factory.CreatePathGeometry().expect("poly");let sink=geo.Open().expect("sink");
   sink.BeginFigure(pt(pts[0].0,pts[0].1),D2D1_FIGURE_BEGIN_FILLED);
   let rest:Vec<_>=pts[1..].iter().map(|p|pt(p.0,p.1)).collect();sink.AddLines(&rest);
   sink.EndFigure(D2D1_FIGURE_END_CLOSED);sink.Close().expect("close");
   let _=self.target.FillGeometry(&geo,b,None);}
 }
 fn ell(&self,cx:f32,cy:f32,rx:f32,ry:f32,b:&ID2D1SolidColorBrush){
  unsafe{self.target.FillEllipse(&D2D1_ELLIPSE{point:pt(cx,cy),radiusX:rx,radiusY:ry},b);}
 }
 fn grad_rr(&self,r:D2D_RECT_F,rad:f32,stops:&[(f32,D2D1_COLOR_F)]){
  let gs:Vec<_>=stops.iter().map(|(p,c)|D2D1_GRADIENT_STOP{position:*p,color:*c}).collect();
  unsafe{
   if let Ok(coll)=self.target.CreateGradientStopCollection(&gs,D2D1_GAMMA_2_2,D2D1_EXTEND_MODE_CLAMP){
    let props=D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES{startPoint:pt(r.left,r.top),endPoint:pt(r.left,r.bottom)};
    if let Ok(br)=self.target.CreateLinearGradientBrush(&props,None,&coll){
     self.target.FillRoundedRectangle(&D2D1_ROUNDED_RECT{rect:r,radiusX:rad,radiusY:rad},&br);
    }
   }
  }
 }
 fn cloud(&self,cx:f32,cy:f32,s:f32,c:D2D1_COLOR_F){
  let b=self.brush(c);
  self.ell(cx-13.0*s,cy+2.0*s,13.0*s,8.0*s,&b);
  self.ell(cx,cy-4.0*s,16.0*s,11.0*s,&b);
  self.ell(cx+14.0*s,cy+2.0*s,12.0*s,7.5*s,&b);
  self.rr(rect(cx-24.0*s,cy,cx+24.0*s,cy+9.0*s),4.5*s,&b);
 }
 fn weather_icon(&mut self,cx:f32,cy:f32,code:i32,is_day:bool,a:f32){
  // Ikon strip per jam: mask asli ditint, hujan/petir/kabut ditambah tanda kecil.
  let sun=self.brush(color(0.98,0.72,0.10,a));
  let moon=self.brush(color(0.30,0.32,0.62,a));
  let cloud=self.brush(color(0.42,0.50,0.62,a));
  match code{
   0=>{if is_day{self.icon("sun",cx,cy,19.0,&sun);}else{self.icon("moon",cx,cy,17.0,&moon);}}
   1|2=>{if is_day{self.icon("sun",cx-5.0,cy-5.0,14.0,&sun);}else{self.icon("moon",cx-5.0,cy-5.0,13.0,&moon);}
         self.icon("weather",cx+4.0,cy+4.0,17.0,&cloud);}
   45|48=>{self.icon("weather",cx,cy-3.0,17.0,&cloud);
           let b=self.brush(color(0.55,0.62,0.72,a));
           self.line(cx-8.0,cy+7.0,cx+8.0,cy+7.0,&b,1.6);self.line(cx-6.0,cy+10.5,cx+6.0,cy+10.5,&b,1.6);}
   51..=67|80..=82=>{self.icon("weather",cx,cy-4.0,18.0,&cloud);
           let b=self.brush(color(0.20,0.55,0.95,a));
           for dx in [-7.0,0.0,7.0]{self.line(cx+dx,cy+5.0,cx+dx-2.0,cy+11.0,&b,1.7);}}
   71..=77|85|86=>{self.icon("weather",cx,cy-4.0,18.0,&cloud);
           let b=self.brush(color(0.45,0.70,0.95,a));
           for dx in [-7.0,0.0,7.0]{self.circle(cx+dx,cy+8.0,1.6,&b);}}
   95..=99=>{self.icon("weather",cx,cy-4.0,18.0,&cloud);
           let b=self.brush(color(0.98,0.72,0.10,a));self.icon("lightning",cx,cy+7.0,13.0,&b);}
   _=>{self.icon("weather",cx,cy,19.0,&cloud);}
  }
 }
 fn weather_card(&mut self,r:D2D_RECT_F,a:f32){
  // Redesign ala referensi Mr Wan: ilustrasi langit+ bukit gradasi
  // siang/malam ikut kondisi & jam, suhu besar, strip per jam di bawah.
  // Semua vektor Direct2D, tanpa bitmap -> RAM tetap ringan.
  let n=now();let hour=n.h as f32+n.mi as f32/60.0;
  let w=self.weather.as_ref().map(|w|(w.temp,w.humidity,w.code,w.wind,w.max,w.min,w.is_day,w.hourly.clone()));
  let (code,is_day)=match &w{Some(w)=>(w.2,w.6),None=>(2,(6.0..18.0).contains(&hour))};
  let dusk=is_day&&(hour<7.5||hour>16.8);
  let rainy=matches!(code,51..=67|80..=82|95..=99);
  let cloudy=matches!(code,3|45|48)||rainy;
  // Palet: (langit atas, tengah, horizon, bukit jauh, tengah, depan)
  let pal: [(f32,f32,f32);6]=if !is_day{
   [(0.10,0.14,0.42),(0.24,0.22,0.58),(0.45,0.34,0.66),(0.30,0.26,0.52),(0.20,0.20,0.44),(0.12,0.16,0.34)]
  }else if rainy{
   [(0.30,0.42,0.58),(0.48,0.58,0.70),(0.72,0.78,0.82),(0.42,0.52,0.58),(0.30,0.44,0.48),(0.20,0.34,0.36)]
  }else if cloudy{
   [(0.38,0.56,0.78),(0.58,0.72,0.88),(0.82,0.88,0.92),(0.52,0.64,0.68),(0.38,0.56,0.56),(0.26,0.44,0.42)]
  }else if dusk{
   [(0.30,0.38,0.72),(0.72,0.48,0.62),(0.98,0.72,0.50),(0.62,0.44,0.52),(0.44,0.34,0.48),(0.28,0.26,0.42)]
  }else{
   [(0.30,0.62,0.92),(0.55,0.80,0.96),(0.85,0.94,0.97),(0.62,0.78,0.72),(0.42,0.68,0.60),(0.28,0.56,0.48)]
  };
  let cc=|i:usize,al:f32|color(pal[i].0,pal[i].1,pal[i].2,al*a);
  let strip_h=68.0;let strip_top=r.bottom-strip_h;
  self.grad_rr(r,14.0,&[(0.0,cc(0,1.0)),(0.45,cc(1,1.0)),(0.72,cc(2,1.0)),(1.0,cc(2,1.0))]);
  // Bintang malam (posisi deterministik, tidak berkedip acak)
  if !is_day{let b=self.brush(color(1.0,1.0,1.0,0.75*a));
   for i in 0..26{let fx=((i*37)%97) as f32/97.0;let fy=((i*53)%61) as f32/61.0;
    self.circle(r.left+10.0+fx*(r.right-r.left-20.0),r.top+8.0+fy*62.0,if i%5==0{1.3}else{0.8},&b);}}
  // Matahari / bulan + glow
  if is_day{
   let prog=((hour-6.0)/12.0).clamp(0.06,0.94);
   let sx=r.left+34.0+prog*(r.right-r.left-68.0);
   let sy=strip_top-34.0-(prog*std::f32::consts::PI).sin()*44.0;
   if !cloudy{self.circle(sx,sy,25.0,&self.brush(color(1.0,0.85,0.55,0.20*a)));
    self.circle(sx,sy,17.0,&self.brush(color(1.0,0.80,0.45,0.35*a)));
    self.circle(sx,sy,12.0,&self.brush(color(1.0,0.76,0.38,a)));}
  }else{
   let mx=r.right-40.0;let my=r.top+40.0;
   self.circle(mx,my,21.0,&self.brush(color(0.85,0.88,1.0,0.16*a)));
   self.circle(mx,my,13.0,&self.brush(color(0.94,0.95,1.0,a)));
   self.circle(mx-5.0,my-3.0,2.6,&self.brush(color(0.80,0.82,0.92,a)));
   self.circle(mx+4.0,my+5.0,1.8,&self.brush(color(0.80,0.82,0.92,a)));
  }
  // Awan ikut kondisi
  let cloud_c=if rainy{color(0.34,0.40,0.50,0.92*a)}
   else if !is_day{color(0.36,0.34,0.60,0.55*a)}
   else{color(1.0,1.0,1.0,0.82*a)};
  match code{
   0=>{}
   1|2=>{if is_day{self.cloud(r.right-52.0,r.top+34.0,0.72,cloud_c);}else{self.cloud(r.left+118.0,r.top+30.0,0.55,cloud_c);}self.cloud(r.left+52.0,r.top+62.0,0.45,cloud_c);}
   _=>{self.cloud(r.left+48.0,r.top+30.0,0.9,cloud_c);self.cloud(r.right-46.0,r.top+26.0,1.0,cloud_c);
       self.cloud((r.left+r.right)/2.0,r.top+52.0,0.66,cloud_c);}
  }
  // Bukit berlapis ala referensi
  for (layer,base,amp,phase) in [(3usize,strip_top-40.0,9.0,0.4f32),(4,strip_top-26.0,10.0,2.2),(5,strip_top-12.0,7.0,4.1)]{
   let mut pts=Vec::new();
   for i in 0..=20{let fx=i as f32/20.0;
    pts.push((r.left+fx*(r.right-r.left),base+(fx*5.2+phase).sin()*amp+(fx*11.0+phase*2.0).sin()*amp*0.35));}
   pts.push((r.right,strip_top+18.0));pts.push((r.left,strip_top+18.0));
   self.poly(&pts,&self.brush(cc(layer,1.0)));
  }
  // Sungai berkelok + pohon kecil di bukit depan
  {let b=self.brush(color(0.92,0.96,1.0,0.38*a));let cx=(r.left+r.right)/2.0;
   // Sungai melengkung halus (bukan zigzag petir)
   let mut prev=(cx+20.0,strip_top-26.0);
   for i in 1..=12{let t=i as f32/12.0;
    let cur=(cx+20.0-26.0*t+(t*6.28).sin()*7.0,strip_top-26.0+24.0*t);
    self.line(prev.0,prev.1,cur.0,cur.1,&b,2.2);prev=cur;}}
  {let b=self.brush(cc(5,1.0));
   for i in 0..7{let fx=0.08+i as f32*0.14;let tx=r.left+fx*(r.right-r.left);
    let ty=strip_top-12.0+(fx*5.2+4.1).sin()*6.0;
    self.poly(&[(tx-3.0,ty),(tx+3.0,ty),(tx,ty-9.0)],&b);}}
  // Hujan / salju / kabut / petir di scene
  if rainy{let b=self.brush(color(0.85,0.92,1.0,0.65*a));
   for i in 0..22{let fx=((i*41)%89) as f32/89.0;let fy=((i*29)%53) as f32/53.0;
    let x=r.left+12.0+fx*(r.right-r.left-24.0);let y=r.top+44.0+fy*58.0;
    self.line(x,y,x-3.0,y+9.0,&b,1.4);}}
  if matches!(code,71..=77|85|86){let b=self.brush(color(1.0,1.0,1.0,0.85*a));
   for i in 0..20{let fx=((i*43)%89) as f32/89.0;let fy=((i*31)%53) as f32/53.0;
    self.circle(r.left+12.0+fx*(r.right-r.left-24.0),r.top+42.0+fy*60.0,1.7,&b);}}
  if matches!(code,45|48){for i in 0..3{
   self.rr(rect(r.left+16.0,strip_top-34.0+i as f32*11.0,r.right-16.0,strip_top-28.0+i as f32*11.0),3.0,
    &self.brush(color(1.0,1.0,1.0,0.28*a)));}}
  if code>=95{let b=self.brush(color(1.0,0.78,0.20,a));
   self.icon("lightning",(r.left+r.right)/2.0,r.top+66.0,22.0,&b);}
  if is_day&&code<=2{let b=self.brush(color(0.16,0.22,0.34,0.65*a));
   for (bx,by) in [(r.right-66.0,r.top+52.0),(r.right-50.0,r.top+60.0)]{
    self.line(bx-5.0,by,bx,by-3.0,&b,1.3);self.line(bx,by-3.0,bx+5.0,by,&b,1.3);}}
  // Lokasi + suhu besar + kondisi
  let white=self.brush(color(1.0,1.0,1.0,a));
  let white_dim=self.brush(color(1.0,1.0,1.0,0.82*a));
  {let b=self.brush(color(1.0,1.0,1.0,a));self.icon("map-pin",r.left+19.0,r.top+17.0,13.0,&b);}
  let city=self.data.settings.prayer_city.clone();
  self.text(&city,&self.f13.clone(),rect(r.left+29.0,r.top+8.0,r.right-12.0,r.top+27.0),&white);
  match &w{
   Some(w)=>{
    self.text(&format!("{:.0}°",w.0),&self.f40l.clone(),rect(r.left+13.0,r.top+24.0,r.left+108.0,r.top+72.0),&white);
    self.text(services::weather_label(w.2),&self.f12.clone(),rect(r.left+15.0,r.top+68.0,r.right-12.0,r.top+86.0),&white);
    self.text(&format!("{:.0}° / {:.0}° · Lembap {:.0}% · {:.0} km/j",w.5,w.4,w.1,w.3),
     &self.f10.clone(),rect(r.left+15.0,r.top+84.0,r.right-10.0,r.top+100.0),&white_dim);
   }
   None=>{
    self.text("--°",&self.f40l.clone(),rect(r.left+13.0,r.top+24.0,r.left+108.0,r.top+72.0),&white);
    let msg=if self.weather_err.is_empty(){"Cuaca dimuat…"}else{"Cuaca belum konek"};
    self.text(msg,&self.f12.clone(),rect(r.left+15.0,r.top+68.0,r.right-12.0,r.top+86.0),&white);
    if !self.weather_err.is_empty(){
     self.text("Klik kartu buat coba lagi",&self.f10.clone(),rect(r.left+15.0,r.top+84.0,r.right-10.0,r.top+100.0),&white_dim);
     self.hit(r,35,0);}
   }
  }
  // Panel bawah terang: strip per jam ikon + jam + suhu
  self.rr(rect(r.left,strip_top,r.right,r.bottom),14.0,&self.brush(color(0.97,0.98,1.0,0.97*a)));
  let dark=self.brush(color(0.10,0.12,0.18,a));
  let dark_dim=self.brush(color(0.42,0.46,0.54,a));
  self.text("Cuaca hari ini",&self.f11c.clone(),rect(r.left,strip_top+3.0,r.right,strip_top+19.0),&dark);
  match &w{
   Some(w) if w.7.len()>=2=>{
    let take=w.7.len().min(5);let cw=(r.right-r.left-16.0)/take as f32;
    for i in 0..take{let (hh,temp,code,day)=w.7[i];let cx=r.left+8.0+cw*i as f32+cw/2.0;
     self.weather_icon(cx,strip_top+30.0,code,day,a);
     self.text(&format!("{:02}.00",hh),&self.f10c.clone(),rect(cx-cw/2.0,strip_top+39.0,cx+cw/2.0,strip_top+52.0),&dark_dim);
     self.text(&format!("{:.0}°",temp),&self.f12c.clone(),rect(cx-cw/2.0,strip_top+50.0,cx+cw/2.0,strip_top+66.0),&dark);}
   }
   _=>{self.text(if self.weather_err.is_empty(){"Memuat data Open-Meteo…"}else{"Data asli Open-Meteo, nggak dikarang"},
     &self.f11c.clone(),rect(r.left+8.0,strip_top+28.0,r.right-8.0,strip_top+50.0),&dark_dim);}
  }
 }
 fn page_dash(&mut self,x0:f32,x1:f32,y:f32,h:f32,a:f32){
  // Weather card lebih lebar ala referensi, dua kartu lain berbagi sisa.
  let ww=198.0;let w2=(x1-x0-ww-16.0)/2.0;
  self.weather_card(rect(x0,y,x0+ww,h-16.0),a);
  let x2=x0+ww+8.0;self.card(rect(x2,y,x2+w2,h-16.0),a);
  let n=now();let day_frac=(n.h as f32*60.0+n.mi as f32)/1440.0;
  self.head_i("calendar",x2+14.0,y+12.0,"HARI INI",a);
  self.text(&format!("{}%",(day_frac*100.0) as i32),&self.f20.clone(),rect(x2+14.0,y+34.0,x2+w2-14.0,y+64.0),&self.ink(a));
  self.bar(rect(x2+14.0,y+68.0,x2+w2-14.0,y+72.0),day_frac,a);
  let vol=self.volume.as_ref().map(|v|v.percent).unwrap_or(0);
  self.text(&format!("Volume {}%",vol),&self.f11.clone(),rect(x2+14.0,y+88.0,x2+w2-14.0,y+106.0),&self.dim(a));
  self.slider(rect(x2+14.0,y+106.0,x2+w2-14.0,y+120.0),vol as f32/100.0,a);self.hit(rect(x2+14.0,y+104.0,x2+w2-14.0,y+122.0),120,0);
  let br=self.brightness.as_ref().and_then(|b|b.percent);
  self.text(&match br{Some(v)=>format!("Kecerahan {}%",v),None=>"Kecerahan —".into()},&self.f11.clone(),rect(x2+14.0,y+130.0,x2+w2-14.0,y+148.0),&self.dim(a));
  self.slider(rect(x2+14.0,y+148.0,x2+w2-14.0,y+162.0),br.unwrap_or(0) as f32/100.0,a);self.hit(rect(x2+14.0,y+146.0,x2+w2-14.0,y+164.0),121,0);
  let x3=x2+w2+8.0;self.card(rect(x3,y,x1,h-16.0),a);
  self.head_i("faders",x3+14.0,y+12.0,"QUICK TOGGLES",a);
  // Quick toggles: katalog 12, yang tampil dipilih di Settings > Modul.
  let shown:Vec<usize>=(0..12).filter(|i|self.data.settings.quick_toggles[*i]).collect();
  if shown.is_empty(){
   self.text("Belum ada toggle.\nPilih di Settings > Modul.",&self.f11w.clone(),
    rect(x3+14.0,y+52.0,x1-14.0,y+96.0),&self.dim(a));
  }else{
   let cols=if shown.len()<=4{2}else if shown.len()<=9{3}else{4};
   let rows=(shown.len()+cols-1)/cols;
   let gw=x1-x3-28.0;let gh=(h-44.0)-(y+36.0);
   let cw=gw/cols as f32;let ch=gh/rows as f32;
   let rad=(cw.min(ch)*0.34).clamp(13.0,21.0);
   for(pos,idx) in shown.iter().enumerate(){
    let cx=x3+14.0+cw*(pos%cols) as f32+cw/2.0;
    let cy=y+36.0+ch*(pos/cols) as f32+ch/2.0-7.0;
    let on=match idx{0=>self.data.settings.keep_awake,
     4=>self.volume.as_ref().map(|v|v.muted).unwrap_or(false),
     8=>self.pomo_running,10=>self.quran_playing&&!self.quran_paused,_=>false};
    self.circle(cx,cy,rad,&if on{self.accb(a)}else{self.cardb(a)});
    {let b=self.ink(a);self.icon(QUICK[*idx].0,cx,cy,rad*0.95,&b);}
    self.text(QUICK[*idx].1,&self.f10c.clone(),
     rect(cx-cw/2.0,cy+rad+1.0,cx+cw/2.0,cy+rad+15.0),&self.dim(a));
    self.hit(rect(cx-cw/2.0,cy-rad-2.0,cx+cw/2.0,cy+rad+16.0),319,*idx as i32);}
  }
  let wifi=if self.wifi.connected{format!("Wi-Fi {} · {}%",self.wifi.ssid.chars().take(11).collect::<String>(),self.wifi.signal.unwrap_or(0))}else if self.wifi.available{"Wi-Fi terputus".into()}else{"Wi-Fi —".into()};
  self.text(&wifi,&self.f11.clone(),rect(x3+14.0,h-38.0,x1-14.0,h-20.0),&self.faint(a));
 }
 fn page_todo(&mut self,x0:f32,x1:f32,y:f32,h:f32,a:f32){
  let rx=x1-150.0;self.card(rect(x0,y,rx-8.0,h-16.0),a);
  self.head_i("todo",x0+14.0,y+12.0,"TODAY TASKS",a);
  for(i,f) in ["Semua","Pending","Done"].iter().enumerate(){
   let r=rect(x0+150.0+i as f32*62.0,y+8.0,x0+208.0+i as f32*62.0,y+30.0);
   if self.todo_filter==i{self.rr(r,8.0,&self.cardb(a));}
   self.text(f,&self.f11c.clone(),r,&if self.todo_filter==i{self.ink(a)}else{self.faint(a)});self.hit(r,40,i as i32);}
  let ti=self.task_input.clone();
  self.input_box(rect(x0+14.0,y+38.0,rx-104.0,y+70.0),&ti,"Tulis task baru, Enter buat simpan…",1,a);
  self.btn(rect(rx-96.0,y+38.0,rx-22.0,y+70.0),"+ Tambah",true,a,41,0);
  let mut ly=y+78.0;let mut shown=0;
  let tasks:Vec<(usize,Task)>=self.data.tasks.iter().cloned().enumerate()
   .filter(|(_,t)|self.todo_filter==0||(self.todo_filter==1&&!t.done)||(self.todo_filter==2&&t.done)).collect();
  if tasks.is_empty(){self.text("Semua to-do selesai! Mantap cuy.",&self.f12.clone(),rect(x0+14.0,ly+20.0,rx-22.0,ly+44.0),&self.faint(a));}
  let off=(self.list_scroll[0].max(0) as usize).min(tasks.len().saturating_sub(4));
  for(idx,t) in tasks.into_iter().skip(off).take(4){
   self.rr(rect(x0+14.0,ly,rx-22.0,ly+28.0),8.0,&self.cardb(a));
   self.rr(rect(x0+22.0,ly+6.0,x0+38.0,ly+22.0),4.0,&if t.done{self.accb(a)}else{self.brush(color(1.0,1.0,1.0,0.14*a))});
   if t.done{let b=self.brush(color(0.03,0.03,0.04,a));self.icon("check",x0+30.0,ly+14.0,13.0,&b);}
   self.hit(rect(x0+14.0,ly,x0+48.0,ly+28.0),42,idx as i32);
   self.text(&t.title,&self.f12.clone(),rect(x0+48.0,ly,rx-90.0,ly+28.0),&if t.done{self.faint(a)}else{self.ink(a)});
   if !t.deadline.is_empty(){self.text(&t.deadline,&self.f10.clone(),rect(rx-88.0,ly,rx-52.0,ly+28.0),&self.faint(a));}
   {let b=self.brush(color(1.0,0.35,0.35,a));self.icon("trash",rx-37.0,ly+14.0,14.0,&b);}
   self.hit(rect(rx-52.0,ly,rx-22.0,ly+28.0),43,idx as i32);
   ly+=34.0;shown+=1;}
  let _=shown;
  self.card(rect(rx,y,x1,h-16.0),a);
  self.head_i("target",rx+14.0,y+12.0,"TARGET SELESAI",a);
  let done=self.data.tasks.iter().filter(|t|t.done).count();let total=self.data.tasks.len();
  let pct=if total>0{done*100/total}else{0};
  self.text(&format!("{}%",pct),&self.f28l.clone(),rect(rx+14.0,y+34.0,x1-14.0,y+74.0),&self.ink(a));
  self.bar(rect(rx+14.0,y+76.0,x1-14.0,y+82.0),pct as f32/100.0,a);
  self.text(&format!("{}/{} selesai hari ini",done,total),&self.f11.clone(),rect(rx+14.0,y+86.0,x1-14.0,y+102.0),&self.dim(a));
  self.btn_i(rect(rx+14.0,y+106.0,x1-14.0,y+134.0),"cat","Wanna",false,a,8,0);
  self.btn_i(rect(rx+14.0,y+142.0,x1-14.0,y+170.0),"note-pencil","Note",false,a,3,0);
  self.btn(rect(rx+14.0,y+178.0,x1-14.0,y+206.0),"Bersihkan Done",false,a,44,0);
 }
 fn page_note(&mut self,x0:f32,x1:f32,y:f32,h:f32,a:f32){
  // Ala Tauri notes-layout: index 166 + gap8 + editor; card pad12.
  let lx=x0+166.0;let bottom=h-16.0;
  self.card(rect(x0,y,lx,bottom),a);
  self.head_i("note-pencil",x0+12.0,y+12.0,"CATATAN",a);
  self.btn_mini(rect(lx-68.0,y+9.0,lx-12.0,y+31.0),Some("plus"),"Baru",false,true,a,50,0);
  let si=self.search_input.clone();
  self.input_box(rect(x0+12.0,y+36.0,lx-12.0,y+62.0),&si,"Cari catatan…",5,a);
  // clipboard strip bawah: maks 2 tampil, sisa ruang buat list
  let clip_n=self.clip_hist.len().min(2);
  let clip_head=bottom-12.0-(20.0+if clip_n==0{18.0}else{clip_n as f32*24.0-3.0});
  let q=self.search_input.to_lowercase();
  let notes:Vec<(usize,Note)>=self.data.notes.iter().cloned().enumerate()
   .filter(|(_,n)|q.is_empty()||n.title.to_lowercase().contains(&q)||n.body.to_lowercase().contains(&q)).collect();
  let list_top=y+68.0;let list_bot=clip_head-8.0;
  let max_items=(((list_bot-list_top)+3.0)/33.0).floor().max(0.0) as usize;
  if notes.is_empty(){
   let msg=if self.data.notes.is_empty(){"Belum ada catatan.\nKlik Baru buat mulai."}
    else{"Tidak ada yang cocok."};
   let cy=(list_top+list_bot)/2.0;
   self.text(msg,&self.f11cw.clone(),rect(x0+12.0,cy-16.0,lx-12.0,cy+16.0),&self.faint(a));
  }
  let mut ly=list_top;
  let off=(self.list_scroll[1].max(0) as usize).min(notes.len().saturating_sub(max_items));
  for(idx,n) in notes.into_iter().skip(off).take(max_items){
   let r=rect(x0+12.0,ly,lx-12.0,ly+30.0);
   if idx==self.note_idx{
    self.rr(r,8.0,&self.brush(color(1.0,1.0,1.0,0.06*a)));
    unsafe{let _=self.target.DrawRoundedRectangle(&D2D1_ROUNDED_RECT{rect:r,radiusX:8.0,radiusY:8.0},
     &self.brush(color(0.23,0.23,0.25,a)),1.0,None);}
   }else{self.rr(r,8.0,&self.brush(color(1.0,1.0,1.0,0.03*a)));}
   let title=if n.title.is_empty(){"Tanpa judul"}else{&n.title};
   self.text(title,&self.f11b.clone(),rect(r.left+8.0,ly,r.right-24.0,ly+30.0),&self.ink(a));
   {let b=self.faint(a);self.icon("x",r.right-11.0,ly+15.0,11.0,&b);}
   self.hit(rect(r.right-22.0,ly,r.right,ly+30.0),57,idx as i32);
   self.hit(rect(r.left,ly,r.right-22.0,ly+30.0),51,idx as i32);
   ly+=33.0;}
  self.head_i("clipboard",x0+12.0,clip_head,"CLIPBOARD",a);
  if clip_n==0{
   self.text("Belum ada salinan.",&self.f11.clone(),
    rect(x0+12.0,clip_head+20.0,lx-12.0,clip_head+38.0),&self.faint(a));
  }else{
   let clips=self.clip_hist.clone();
   for(i,t) in clips.iter().take(2).enumerate(){
    let r=rect(x0+12.0,clip_head+20.0+i as f32*24.0,lx-12.0,clip_head+41.0+i as f32*24.0);
    self.rr(r,7.0,&self.brush(color(1.0,1.0,1.0,0.03*a)));
    unsafe{let _=self.target.DrawRoundedRectangle(&D2D1_ROUNDED_RECT{rect:r,radiusX:7.0,radiusY:7.0},
     &self.brush(color(1.0,1.0,1.0,0.07*a)),1.0,None);}
    let one:String=t.split_whitespace().collect::<Vec<_>>().join(" ");
    self.text(&one,&self.f11.clone(),rect(r.left+7.0,r.top,r.right-6.0,r.bottom),&self.dim(a));
    self.hit(r,56,i as i32);}
  }
  // editor
  let ex=lx+8.0;self.card(rect(ex,y,x1,bottom),a);
  if self.note_idx>=self.data.notes.len(){self.note_idx=0;}
  let note=self.data.notes.get(self.note_idx).cloned()
   .unwrap_or(Note{title:String::new(),body:String::new()});
  let has=!self.data.notes.is_empty();
  // toolbar 2 baris ala flex-wrap Tauri, semua h24 gap4 rata kiri, Hapus rata kanan
  let ty=y+10.0;let mut tx=ex+12.0;
  self.btn_mini(rect(tx,ty,tx+24.0,ty+24.0),None,"B",false,false,a,53,0);tx+=28.0;
  self.btn_mini(rect(tx,ty,tx+50.0,ty+24.0),Some("list-bullets"),"List",false,false,a,53,1);tx+=54.0;
  self.btn_mini(rect(tx,ty,tx+78.0,ty+24.0),Some("check-square"),"Checklist",false,false,a,53,2);tx+=82.0;
  self.btn_mini(rect(tx,ty,tx+58.0,ty+24.0),Some("clock"),"Waktu",false,false,a,53,3);
  self.btn_mini(rect(x1-72.0,ty,x1-12.0,ty+24.0),Some("trash"),"Hapus",true,false,a,52,0);
  let ty2=ty+28.0;let mut tx2=ex+12.0;
  self.btn_mini(rect(tx2,ty2,tx2+104.0,ty2+24.0),Some("arrow-square-out"),"Jadikan Task",false,false,a,54,0);tx2+=108.0;
  self.btn_mini(rect(tx2,ty2,tx2+58.0,ty2+24.0),Some("copy"),"Salin",false,false,a,55,0);
  let _=has;
  self.input_box(rect(ex+12.0,y+70.0,x1-12.0,bottom-30.0),&note.body,
   "Tulis ide cepat, catatan, link…",3,a);
  let words=note.body.split_whitespace().count();
  let chars=note.body.chars().count();
  self.text(&format!("{words} kata · {chars} karakter"),&self.f10.clone(),
   rect(ex+12.0,bottom-24.0,ex+180.0,bottom-10.0),&self.faint(a));
  self.text("Tersimpan otomatis ●",&self.f11r.clone(),
   rect(x1-180.0,bottom-24.0,x1-12.0,bottom-10.0),&self.faint(a));
 }
 fn page_shelf(&mut self,x0:f32,x1:f32,y:f32,h:f32,a:f32){
  let lx=x0+190.0;self.card(rect(x0,y,lx,h-16.0),a);
  unsafe{let _=self.target.DrawRoundedRectangle(&D2D1_ROUNDED_RECT{rect:rect(x0+14.0,y+14.0,lx-14.0,h-30.0),radiusX:12.0,radiusY:12.0},&self.faint(a),1.4,None);}
  {let b=self.dim(a);self.icon("tray-arrow-down",(x0+lx)/2.0,y+55.0,34.0,&b);}
  self.text("Tarik file ke sini",&self.f13c.clone(),rect(x0+14.0,y+80.0,lx-14.0,y+102.0),&self.ink(a));
  self.text("atau klik untuk pilih file",&self.f11cw.clone(),rect(x0+14.0,y+104.0,lx-14.0,y+124.0),&self.faint(a));
  self.hit(rect(x0+14.0,y+14.0,lx-14.0,h-30.0),60,0);
  let rx=lx+8.0;self.card(rect(rx,y,x1,h-16.0),a);
  self.head_i("folder-open",rx+14.0,y+12.0,"SHELF",a);
  let total:u64=self.data.shelf.iter().map(|f|f.size).sum();
  self.text(&format!("{} file · {:.1} MB",self.data.shelf.len(),total as f64/1e6),&self.f11.clone(),rect(rx+86.0,y+12.0,x1-42.0,y+28.0),&self.dim(a));
  {let b=self.brush(color(1.0,0.35,0.35,a));self.icon("trash",x1-21.0,y+20.0,14.0,&b);}
  self.hit(rect(x1-42.0,y+6.0,x1-8.0,y+34.0),63,0);
  if self.data.shelf.is_empty(){
   self.text("Shelf masih kosong",&self.f13.clone(),rect(rx+14.0,y+58.0,x1-14.0,y+82.0),&self.ink(a));
   self.text("Drop file dari Explorer, nanti nongkrong di sini biar gampang diambil lagi.",&self.f11w.clone(),rect(rx+14.0,y+84.0,x1-14.0,y+116.0),&self.faint(a));
  }
  let items=self.data.shelf.clone();let mut ly=y+38.0;
  let off=(self.list_scroll[2].max(0) as usize).min(items.len().saturating_sub(4));
  for(i,f) in items.iter().enumerate().skip(off).take(4){
   self.rr(rect(rx+14.0,ly,x1-14.0,ly+30.0),8.0,&self.cardb(a));
   self.text(&f.name,&self.f12.clone(),rect(rx+24.0,ly+2.0,x1-120.0,ly+18.0),&self.ink(a));
   self.text(&format!("{:.1} MB · {}",f.size as f64/1e6,f.path),&self.f10.clone(),rect(rx+24.0,ly+16.0,x1-120.0,ly+30.0),&self.faint(a));
   self.btn(rect(x1-110.0,ly+4.0,x1-60.0,ly+26.0),"Buka",false,a,61,i as i32);
   {let b=self.brush(color(1.0,0.35,0.35,a));self.icon("trash",x1-37.0,ly+15.0,14.0,&b);}
   self.hit(rect(x1-52.0,ly,x1-20.0,ly+30.0),62,i as i32);ly+=36.0;}
 }
 fn page_islamic(&mut self,x0:f32,x1:f32,y:f32,h:f32,a:f32){self.page_shalat(x0,x1,y,h,a);}
 fn page_quran(&mut self,x0:f32,x1:f32,y:f32,h:f32,a:f32){
  let c=y;self.card(rect(x0,c,x1,h-16.0),a);
  self.head_i("book-open",x0+14.0,c+12.0,"AL-QUR'AN · MUROTTAL · equran.id",a);
  let qari=services::QARI_NAMES[self.data.settings.quran_qari.clamp(0,5) as usize];
  self.btn(rect(x1-238.0,c+6.0,x1-14.0,c+34.0),&format!("Qari: {} ›",qari),false,a,308,0);
  // pemilih surah: prev / nama (klik = daftar 114) / next
  self.btn(rect(x0+14.0,c+40.0,x0+50.0,c+70.0),"‹",false,a,306,0);
  let surah_label=if let Some(q)=&self.quran{format!("{}. {} · {} ayat · {}  ▾",q.nomor,q.nama_latin,q.jumlah_ayat,q.arti)}
   else if self.quran_loading{"Memuat surah…".into()}
   else{format!("Surah {}  ▾",self.data.settings.quran_surah)};
  self.btn(rect(x0+56.0,c+40.0,x1-56.0,c+70.0),&surah_label,false,a,309,0);
  self.btn(rect(x1-50.0,c+40.0,x1-14.0,c+70.0),"›",false,a,307,0);
  if self.quran_picker{
   if self.quran_list.is_empty(){
    let qmsg=if self.quran_err.is_empty(){"Memuat daftar 114 surah…".to_string()}else{self.quran_err.clone()};
    self.text(&qmsg,
     &self.f12w.clone(),rect(x0+14.0,c+84.0,x1-14.0,c+120.0),&self.dim(a));
    self.btn(rect(x0+14.0,c+124.0,x0+150.0,c+154.0),"Coba lagi",true,a,316,0);
   }else{
    let per=18;let pages=(self.quran_list.len()+per-1)/per;
    self.picker_page=self.picker_page.min(pages-1);
    let cw=(x1-x0-44.0)/3.0;
    for i in 0..per{
     let idx=self.picker_page*per+i;if idx>=self.quran_list.len(){break}
     let info=self.quran_list[idx].clone();
     let cx=x0+14.0+(i%3) as f32*(cw+8.0);let cy=c+84.0+(i/3) as f32*27.0;
     let active=info.nomor==self.data.settings.quran_surah;
     self.btn(rect(cx,cy,cx+cw,cy+24.0),&format!("{}. {}",info.nomor,info.nama_latin),active,a,310,info.nomor);}
    self.btn(rect(x0+14.0,h-58.0,x0+110.0,h-28.0),"‹ Sebelumnya",false,a,311,0);
    self.text(&format!("Halaman {} dari {}",self.picker_page+1,pages),&self.f11c.clone(),
     rect(x0+118.0,h-58.0,x1-118.0,h-28.0),&self.dim(a));
    self.btn(rect(x1-110.0,h-58.0,x1-14.0,h-28.0),"Berikutnya ›",false,a,312,0);
   }
   return;
  }
  // chip surah favorit
  let fav=[(1,"Al-Fatihah"),(18,"Al-Kahf"),(36,"Yasin"),(55,"Ar-Rahman"),(56,"Al-Waqi'ah"),(67,"Al-Mulk")];
  let cw=(x1-x0-68.0)/6.0;
  for(i,(num,name)) in fav.iter().enumerate(){
   let cx=x0+14.0+i as f32*(cw+8.0);
   self.btn(rect(cx,c+82.0,cx+cw,c+106.0),name,self.data.settings.quran_surah==*num,a,313,*num);}
  // Ayat kayak lirik: aktif besar terang di tengah, sebelum/sesudah
  // redup lebih kecil, scroll halus (spring quran_scroll) ikut murottal.
  if let Some(q)=self.quran.clone(){
   let row_h=|ay:&services::QuranAyah|{
    let al=((ay.arab.chars().count() as f32/46.0).ceil()).clamp(1.0,3.0);
    let il=((ay.indo.chars().count() as f32/76.0).ceil()).clamp(1.0,2.0);
    (al*26.0+il*15.0+10.0).clamp(52.0,124.0)};
   let view=rect(x0+6.0,c+112.0,x1-6.0,h-72.0);
   let cy=(view.top+view.bottom)/2.0;
   // pusat tiap baris relatif ke pusat ayat aktif (tinggi variabel)
   let qidx=self.quran_idx as i32;
   let center_of=|i:i32|{
    let idx=qidx;let mut off=0.0f32;
    if i>idx{for j in idx..i{off+=(row_h(&q.ayat[j as usize])+row_h(&q.ayat[(j+1) as usize]))/2.0;}}
    else if i<idx{for j in i..idx{off-=(row_h(&q.ayat[j as usize])+row_h(&q.ayat[(j+1) as usize]))/2.0;}}
    off};
   let frac_scroll=self.quran_scroll-self.quran_idx as f32;
   let shift=if frac_scroll>0.0&&self.quran_idx+1<q.ayat.len(){
     frac_scroll*(center_of(self.quran_idx as i32+1))}
    else if frac_scroll<0.0&&self.quran_idx>0{
     frac_scroll*(-center_of(self.quran_idx as i32-1))}
    else{0.0};
   unsafe{self.target.PushAxisAlignedClip(&view,D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);}
   let lo=(self.quran_idx as i32-2).max(0);let hi=(self.quran_idx as i32+2).min(q.ayat.len() as i32-1);
   for i in lo..=hi{
    let ay=&q.ayat[i as usize];let rh=row_h(ay);
    let top=cy+center_of(i)-shift-rh/2.0;
    if top+rh<view.top||top>view.bottom{continue}
    let d=(i as f32-self.quran_scroll).abs();
    let fade=(1.0-d*0.58).clamp(0.16,1.0);
    let active=d<0.5;
    if active{self.rr(rect(x0+10.0,top+2.0,x1-10.0,top+rh-2.0),14.0,
      &self.brush(color(0.35,0.85,0.45,0.10*a*fade)));}
    let badge=format!("{}:{}",q.nomor,ay.nomor);
    let bb=if active{self.brush(color(0.55,1.0,0.58,a))}else{self.faint(a*fade)};
    self.text(&badge,&self.f10.clone(),rect(x0+18.0,top+8.0,x0+58.0,top+24.0),&bb);
    let arab_fmt=if active&&ay.arab.chars().count()<=110{self.far22.clone()}else{self.far15.clone()};
    let arab_h=((ay.arab.chars().count() as f32/46.0).ceil()).clamp(1.0,3.0)*26.0;
    self.text(&ay.arab,&arab_fmt,rect(x0+58.0,top+4.0,x1-18.0,top+4.0+arab_h),
      &self.ink(a*fade));
    let indo_fmt=if active{self.f12w.clone()}else{self.f11w.clone()};
    self.text(&ay.indo,&indo_fmt,rect(x0+58.0,top+6.0+arab_h,x1-18.0,top+rh-2.0),
      &self.dim(a*fade));
    if !active{self.hit(rect(x0+10.0,top,x1-10.0,top+rh),317,i);}
   }
   unsafe{self.target.PopAxisAlignedClip();}
   if let Some(ay)=q.ayat.get(self.quran_idx){
    let _=ay;
    let frac=if self.quran_len_ms>0{self.quran_pos_ms as f32/self.quran_len_ms as f32}
     else{(self.quran_idx+1) as f32/q.ayat.len().max(1) as f32};
    self.bar_c(rect(x0+14.0,h-66.0,x1-14.0,h-61.0),frac,color(0.55,1.0,0.58,a),a);
   }
  }else{
   let msg=if self.quran_loading{"Memuat ayat dari equran.id…".to_string()}
    else if !self.quran_err.is_empty(){self.quran_err.clone()}
    else{"Klik play, murottal jalan dan ayatnya tampil di pill.".into()};
   self.text(&msg,&self.f12w.clone(),rect(x0+14.0,c+110.0,x1-14.0,c+150.0),&self.dim(a));
   if !self.quran_loading&&!self.quran_err.is_empty(){
    self.btn(rect(x0+14.0,c+154.0,x0+150.0,c+184.0),"Coba lagi",true,a,316,0);}
  }
  // kontrol: ayat sebelum / play-pause / ayat berikut / stop
  let total=self.quran.as_ref().map(|q|q.ayat.len()).unwrap_or(0);
  self.text(&format!("Ayat {} dari {}",if total>0{self.quran_idx+1}else{0},total),
   &self.f11.clone(),rect(x0+14.0,h-58.0,x0+130.0,h-28.0),&self.dim(a));
  self.btn_i(rect(x0+132.0,h-58.0,x0+222.0,h-28.0),"skip-back","Ayat",false,a,303,0);
  let play_label=if self.quran_playing&&!self.quran_paused{"Jeda"}else if self.quran_paused{"Lanjut"}else{"Play murottal"};
  self.btn_i(rect(x0+228.0,h-58.0,x0+368.0,h-28.0),if self.quran_playing&&!self.quran_paused{"play-pause"}else{"play"},play_label,true,a,302,0);
  self.btn_i(rect(x0+374.0,h-58.0,x0+464.0,h-28.0),"skip-forward","Ayat",false,a,304,0);
  {let b=self.brush(color(1.0,0.35,0.35,a));self.icon("x",x1-29.0,h-43.0,14.0,&b);}
  self.hit(rect(x1-44.0,h-58.0,x1-14.0,h-28.0),305,0);
 }
 fn quran_mini(&mut self,x0:f32,x1:f32,h:f32,a:f32){
  // Strip ayat di halaman lain saat murottal jalan: ayat tetap kelihatan.
  if !(self.quran_playing||self.quran_paused)||self.page==6{return}
  let Some(q)=self.quran.clone() else{return};
  let Some(ay)=q.ayat.get(self.quran_idx).cloned() else{return};
  let r=rect(x0+70.0,h-40.0,x1-70.0,h-8.0);
  self.rr(r,16.0,&self.brush(color(0.05,0.10,0.06,0.92*a)));
  {let b=self.brush(color(0.55,1.0,0.58,a));self.icon("book-open",r.left+20.0,(r.top+r.bottom)/2.0,14.0,&b);}
  let arab:String=ay.arab.chars().take(30).collect();
  self.text(&format!("{} {}:{}  {}",q.nama_latin,q.nomor,ay.nomor,arab),
   &self.f12.clone(),rect(r.left+34.0,r.top,r.right-44.0,r.bottom),&self.ink(a));
  {let b=self.ink(a);self.icon(if self.quran_playing&&!self.quran_paused{"play-pause"}else{"play"},r.right-22.0,(r.top+r.bottom)/2.0,14.0,&b);}
  self.hit(rect(r.right-40.0,r.top,r.right,r.bottom),302,0);
  self.hit(rect(r.left,r.top,r.right-40.0,r.bottom),315,0);
 }
 fn page_shalat(&mut self,x0:f32,x1:f32,y:f32,h:f32,a:f32){
  let lx=x0+(x1-x0)*0.52;let n=now();self.card(rect(x0,y,lx-4.0,h-16.0),a);
  self.head_i("mosque",x0+14.0,y+12.0,&format!("JADWAL SHALAT · {} · Kemenag",self.data.settings.prayer_city),a);
  let countdown=if let Some(times)=&self.prayer{let(i,mins)=prayer_next(times,&n);
   format!("{} dalam {}",PRAYER_NAMES[i],if mins>=60{format!("{}j {} menit",mins/60,mins%60)}else{format!("{} menit",mins)})}
   else{"Jadwal shalat dimuat…".into()};
  self.text(&countdown,&self.f15l.clone(),rect(x0+14.0,y+34.0,lx-20.0,y+66.0),&self.brush(color(0.55,1.0,0.58,a)));
  if self.data.settings.hijri{
   self.text(&format!("{} · {:02}/{:02}/{}",hijri(&n),n.d,n.mo,n.y),&self.f11.clone(),rect(x0+14.0,y+68.0,lx-20.0,y+86.0),&self.dim(a));}
  if self.data.settings.verse{
   let v=VERSES[(days_from_civil(n.y,n.mo,n.d).rem_euclid(7)) as usize];
   self.text(v,&self.f11w.clone(),rect(x0+14.0,y+92.0,lx-20.0,y+134.0),&self.dim(a));}
  if self.data.settings.qibla{
   let(lat,lon)=services::city_coords(&self.data.settings.prayer_city);
   let deg=services::qibla_bearing(lat,lon);let cx=x0+42.0;let cy=h-52.0;
   unsafe{let _=self.target.DrawEllipse(&D2D1_ELLIPSE{point:pt(cx,cy),radiusX:26.0,radiusY:26.0},&self.faint(a),1.6,None);}
   self.text("U",&self.f10.clone(),rect(cx-8.0,cy-26.0,cx+8.0,cy-12.0),&self.faint(a));
   let ang=(deg as f32-90.0)*std::f32::consts::PI/180.0;
   self.line(cx,cy,cx+20.0*ang.cos(),cy+20.0*ang.sin(),&self.accb(a),2.6);
   self.circle(cx,cy,3.0,&self.ink(a));
   self.text(&format!("Kiblat {}°",deg),&self.f13.clone(),rect(x0+80.0,cy-18.0,lx-20.0,cy+2.0),&self.ink(a));
   self.text(&format!("Barat Laut dari {}",self.data.settings.prayer_city),&self.f11.clone(),rect(x0+80.0,cy+2.0,lx-20.0,cy+20.0),&self.faint(a));}
  let rx=lx+4.0;self.card(rect(rx,y,x1,h-16.0),a);
  self.head_i("clock",rx+14.0,y+12.0,"WAKTU HARI INI",a);
  let next=self.prayer.as_ref().map(|t|prayer_next(t,&n).0);
  let cw=(x1-rx-36.0)/3.0;
  for i in 0..6{
   let cx=rx+14.0+(i%3) as f32*(cw+4.0);let cy=y+38.0+(i/3) as f32*76.0;
   let active=next==Some(i);
   self.rr(rect(cx,cy,cx+cw,cy+66.0),12.0,&if active{self.brush(color(0.35,0.9,0.45,0.18*a))}else{self.cardb(a)});
   let name=if i<5{PRAYER_NAMES[i]}else{"Hijriah"};
   self.text(name,&self.f11.clone(),rect(cx+10.0,cy+8.0,cx+cw-8.0,cy+26.0),&self.faint(a));
   if i<5{let time=self.prayer.as_ref().map(|t|t[i].replace(':', ".")).unwrap_or("--.--".into());
    self.text(&time,&self.f15l.clone(),rect(cx+10.0,cy+28.0,cx+cw-8.0,cy+58.0),&if active{self.brush(color(0.55,1.0,0.58,a))}else{self.ink(a)});}
   else{let hj=hijri(&n);let mut parts=hj.split_whitespace();
    let day=parts.next().unwrap_or("");let mon=parts.next().unwrap_or("");
    self.text(day,&self.f15l.clone(),rect(cx+10.0,cy+26.0,cx+cw-8.0,cy+48.0),&self.ink(a));
    let mon_s=if self.text_w(mon,&self.f10.clone())>cw-18.0{
     format!("{}…",mon.chars().take(7).collect::<String>())}else{mon.to_string()};
    self.text(&mon_s,&self.f10.clone(),rect(cx+10.0,cy+48.0,cx+cw-8.0,cy+62.0),&self.dim(a));}}
 }
 fn page_health(&mut self,x0:f32,x1:f32,y:f32,h:f32,a:f32){
  let mid=(x0+x1)/2.0;self.card(rect(x0,y,mid-4.0,h-16.0),a);
  let target=self.data.settings.water_target_ml.max(1);
  self.head_i("drop",x0+14.0,y+12.0,"AIR MINUM",a);
  self.text(&format!("{}%",self.data.water_ml*100/target),&self.f11r.clone(),rect(mid-70.0,y+12.0,mid-14.0,y+28.0),&self.dim(a));
  self.text(&self.data.water_ml.to_string(),&self.f28l.clone(),rect(x0+14.0,y+34.0,x0+110.0,y+76.0),&self.ink(a));
  self.text(&format!("/ {} mL",target),&self.f12.clone(),rect(x0+104.0,y+52.0,mid-20.0,y+74.0),&self.dim(a));
  self.bar_c(rect(x0+14.0,y+82.0,mid-18.0,y+90.0),self.data.water_ml as f32/target as f32,color(0.271,0.639,1.0,a),a);
  let bw=(mid-x0-48.0)/3.0;
  self.btn(rect(x0+14.0,y+98.0,x0+14.0+bw,y+130.0),"+250 mL",true,a,70,250);
  self.btn(rect(x0+22.0+bw,y+98.0,x0+22.0+2.0*bw,y+130.0),"Isi 500",false,a,70,500);
  self.btn(rect(x0+30.0+2.0*bw,y+98.0,mid-18.0,y+130.0),"Urungkan",false,a,70,-250);
  self.text(&format!("Kurang {} mL lagi, Mr Wan.",(target-self.data.water_ml).max(0)),&self.f11.clone(),rect(x0+14.0,h-38.0,mid-18.0,h-20.0),&self.faint(a));
  let rx=mid+4.0;self.card(rect(rx,y,x1,h-16.0),a);
  self.head_i("focus",rx+14.0,y+12.0,"POMODORO",a);
  self.text(&format!("({} dari 4)",(self.data.pomodoro_done_today+1).min(4)),&self.f11r.clone(),rect(x1-80.0,y+12.0,x1-14.0,y+28.0),&self.dim(a));
  let cx=rx+52.0;let cy=y+78.0;
  let total=if self.pomo_break{self.data.settings.break_min*60}else{self.data.settings.focus_min*60}.max(1);
  let frac=1.0-self.pomo_left as f32/total as f32;
  let bg=self.arc_geo(cx,cy,34.0,-std::f32::consts::FRAC_PI_2,std::f32::consts::PI*1.5);
  unsafe{let _=self.target.DrawGeometry(&bg,&self.brush(color(1.0,1.0,1.0,0.12*a)),5.0,None);}
  let fg=self.arc_geo(cx,cy,34.0,-std::f32::consts::FRAC_PI_2,-std::f32::consts::FRAC_PI_2+frac*std::f32::consts::PI*2.0);
  unsafe{let _=self.target.DrawGeometry(&fg,&self.accb(a),5.0,None);}
  self.text(&format!("{:02}:{:02}",self.pomo_left/60,self.pomo_left%60),&self.f15.clone(),rect(cx-34.0,cy-14.0,cx+34.0,cy+14.0),&self.ink(a));
  self.text(if self.pomo_break{"Rehat"}else{"Fokus"},&self.f13.clone(),rect(rx+100.0,y+44.0,x1-20.0,y+66.0),&self.ink(a));
  self.text(if self.pomo_running{"Sedang jalan…"}else{"Siap fokus"},&self.f11.clone(),rect(rx+100.0,y+68.0,x1-20.0,y+88.0),&self.dim(a));
  for i in 0..4{self.circle(rx+104.0+i as f32*16.0,y+100.0,5.0,&if i<self.data.pomodoro_done_today{self.accb(a)}else{self.faint(a)});}
  self.btn_i(rect(rx+14.0,h-58.0,x1-92.0,h-26.0),if self.pomo_running{"play-pause"}else{"play"},if self.pomo_running{"Jeda"}else{"Mulai fokus"},true,a,71,0);
  self.btn(rect(x1-84.0,h-58.0,x1-14.0,h-26.0),"Ulang",false,a,72,0);
 }
 fn spark(&self,r:D2D_RECT_F,idx:usize,c:(f32,f32,f32),a:f32){
  self.card(r,a);
  let (ix0,iy0,ix1,iy1)=(r.left+38.0,r.top+22.0,r.right-12.0,r.bottom-18.0);
  // grid 0/50/100 + label persen kecil
  for (frac,lab) in [(0.0,"0"),(0.5,"50"),(1.0,"100")]{
   let gy=iy1-(iy1-iy0)*frac;
   self.line(r.left+12.0,gy,ix1,gy,&self.brush(color(1.0,1.0,1.0,0.07*a)),1.0);
   self.text(lab,&self.f10.clone(),rect(r.left+12.0,gy-14.0,r.left+36.0,gy),&self.faint(a));}
  if self.hist.len()<2{self.text("Sampel jalan\u{2026}",&self.f11.clone(),rect(ix0,r.top+8.0,r.right-12.0,r.top+26.0),&self.faint(a));return}
  let vals:Vec<f32>=self.hist.iter().map(|v|if idx==0{v.0}else{v.1}).collect();
  let cur=*vals.last().unwrap_or(&0.0);
  self.text(&format!("{:.0}%",cur),&self.f13.clone(),rect(r.right-64.0,r.top+4.0,r.right-12.0,r.top+24.0),&self.ink(a));
  let pts:Vec<D2D_POINT_2F>=vals.iter().enumerate().map(|(i,v)|
   pt(ix0+(ix1-ix0)*i as f32/(vals.len()-1).max(1) as f32,
      iy1-(iy1-iy0)*(v/100.0).clamp(0.0,1.0))).collect();
  unsafe{
   // area di bawah garis (aksen transparan)
   let geo=self.factory.CreatePathGeometry().expect("spark-area");let sink=geo.Open().expect("sink");
   sink.BeginFigure(pt(pts[0].x,iy1),D2D1_FIGURE_BEGIN_FILLED);sink.AddLines(&pts);
   sink.AddLine(pt(pts[pts.len()-1].x,iy1));
   sink.EndFigure(D2D1_FIGURE_END_CLOSED);sink.Close().expect("close");
   let _=self.target.FillGeometry(&geo,&self.brush(color(c.0,c.1,c.2,0.16*a)),None);
   let geo2=self.factory.CreatePathGeometry().expect("spark");let sink2=geo2.Open().expect("sink");
   sink2.BeginFigure(pts[0],D2D1_FIGURE_BEGIN_HOLLOW);sink2.AddLines(&pts[1..]);
   sink2.EndFigure(D2D1_FIGURE_END_OPEN);sink2.Close().expect("close");
   let _=self.target.DrawGeometry(&geo2,&self.brush(color(c.0,c.1,c.2,a)),2.2,None);}
  let last=pts[pts.len()-1];self.circle(last.x,last.y,3.2,&self.brush(color(c.0,c.1,c.2,a)));
 }
 fn page_system(&mut self,x0:f32,x1:f32,y:f32,h:f32,a:f32){
  let cw=(x1-x0-24.0)/4.0;
  let (cpu,ram,disk,bat)=if let Some(s)=&self.stats{
   (format!("{:.0}%",s.cpu_usage),format!("{:.1}/{:.1} GB",s.used_memory as f64/1e9,s.total_memory as f64/1e9),
    gb(s.disk_free),s.battery.percentage.map(|p|format!("{}%",p)).unwrap_or("—".into()))}
   else{("…".into(),"…".into(),"…".into(),"…".into())};
  let ram_frac=self.stats.as_ref().map(|s|if s.total_memory>0{s.used_memory as f32/s.total_memory as f32}else{0.0}).unwrap_or(0.0);
  let disk_frac=self.stats.as_ref().map(|s|if s.disk_total>0{1.0-s.disk_free as f32/s.disk_total as f32}else{0.0}).unwrap_or(0.0);
  let cards=[("system","CPU",cpu,"Beban prosesor",self.stats.as_ref().map(|s|s.cpu_usage/100.0).unwrap_or(0.0)),
   ("memory","RAM",ram,"Memori terpakai",ram_frac),("hard-drives","DISK",disk,"Bebas di C:",disk_frac),
   ("battery-full","BATERAI",bat,if self.battery.is_charging{"Mengisi daya"}else{"Baterai"},self.battery.percentage.unwrap_or(0) as f32/100.0)];
  // Warna status, bukan aksen tema: CPU hijau->oranye->merah ikut beban,
  // RAM biru wave, Disk biru-abu (merah kalau hampir penuh),
  // Baterai hijau (100% hijau), oranye <=20, merah <=10.
  let cpu_frac=self.stats.as_ref().map(|s|s.cpu_usage/100.0).unwrap_or(0.0);
  let bat_pct=self.battery.percentage.unwrap_or(0);
  let cols=[if cpu_frac>=0.9{(1.0,0.27,0.23)}else if cpu_frac>=0.7{(1.0,0.58,0.0)}else{(0.576,1.0,0.576)},
   (0.271,0.639,1.0),
   if disk_frac>=0.9{(1.0,0.27,0.23)}else if disk_frac>=0.75{(1.0,0.58,0.0)}else{(0.53,0.75,0.82)},
   if bat_pct<=10{(1.0,0.18,0.18)}else if bat_pct<=20{(1.0,0.58,0.0)}else{(0.576,1.0,0.576)}];
  for(i,(icon,label,val,sub,frac)) in cards.iter().enumerate(){
   let cx=x0+i as f32*(cw+8.0);self.card(rect(cx,y,cx+cw,y+82.0),a);
   self.head_i(icon,cx+14.0,y+12.0,label,a);
   self.text(val,&self.f15l.clone(),rect(cx+14.0,y+30.0,cx+cw-12.0,y+54.0),&self.ink(a));
   self.text(sub,&self.f10.clone(),rect(cx+14.0,y+54.0,cx+cw-12.0,y+68.0),&self.faint(a));
   let c=cols[i];self.bar_c(rect(cx+14.0,y+70.0,cx+cw-14.0,y+75.0),*frac,color(c.0,c.1,c.2,a),a);}
  self.head_i("system",x0+2.0,y+94.0,"RIWAYAT CPU",a);self.head_i("memory",(x0+x1)/2.0+6.0,y+94.0,"RIWAYAT RAM",a);
  self.spark(rect(x0,y+112.0,(x0+x1)/2.0-4.0,h-44.0),0,(0.576,1.0,0.576),a);
  self.spark(rect((x0+x1)/2.0+4.0,y+112.0,x1,h-44.0),1,(0.271,0.639,1.0),a);
  let meta=self.stats.as_ref().map(|s|format!("{} · {} · uptime {}j {}m · {} core",s.os_name,s.hostname,s.uptime/3600,(s.uptime%3600)/60,s.cpu_count)).unwrap_or_default();
  self.text(&meta,&self.f10.clone(),rect(x0,h-36.0,x1,h-20.0),&self.faint(a));
 }
 fn page_agent(&mut self,x0:f32,x1:f32,y:f32,h:f32,a:f32){
  let lx=x0+150.0;self.card(rect(x0,y,lx,h-16.0),a);
  self.cat((x0+lx)/2.0,y+38.0,44.0,a);
  self.text(self.persona(),&self.f13.clone(),rect(x0+14.0,y+64.0,lx-14.0,y+86.0),&self.ink(a));
  self.text(if self.agent_typing{"> typing..."}else{"Siap bantu, Mr Wan"},&self.f11.clone(),rect(x0+14.0,y+88.0,lx-14.0,y+108.0),
   &if self.agent_typing{self.brush(color(0.27,0.64,1.0,a))}else{self.dim(a)});
  let has_key=!self.data.settings.gemini_key.trim().is_empty();
  self.btn_i(rect(x0+14.0,y+118.0,lx-14.0,y+148.0),"key",if has_key{"Gemini Key"}else{"Gemini API Key"},false,a,83,0);
  self.btn_i(rect(x0+14.0,y+154.0,lx-14.0,y+184.0),"trash","Hapus ingatan",false,a,82,0);
  let rx=lx+8.0;self.card(rect(rx,y,x1,h-16.0),a);
  let chips=["Pecah task","To-do hari ini","Checklist meeting"];
  let cw=(x1-rx-44.0)/3.0;
  for(i,c) in chips.iter().enumerate(){
   self.btn(rect(rx+14.0+i as f32*(cw+8.0),y+12.0,rx+14.0+cw+i as f32*(cw+8.0),y+40.0),c,false,a,80,i as i32);}
  let mut ly=y+50.0;
  if self.data.chats.is_empty(){
   self.rr(rect(rx+14.0,ly,rx+330.0,ly+42.0),12.0,&self.cardb(a));
   self.text(&format!("Halo Mr Wan, gw {}. Tumpahin aja tugasnya, langsung gw catat ke to-do.",self.persona()),
    &self.f12w.clone(),rect(rx+24.0,ly+6.0,rx+320.0,ly+40.0),&self.ink(a));ly+=50.0;}
  let back=(self.list_scroll[3].max(0) as usize).min(self.data.chats.len().saturating_sub(4));
  for c in self.data.chats.iter().rev().skip(back).take(4).collect::<Vec<_>>().into_iter().rev(){
   let bw=(x1-rx-28.0).min(320.0);let bx=if c.from_user{x1-14.0-bw}else{rx+14.0};
   self.rr(rect(bx,ly,bx+bw,ly+36.0),12.0,&if c.from_user{self.accb(a)}else{self.cardb(a)});
   let b=if c.from_user{self.brush(color(0.03,0.03,0.04,a))}else{self.ink(a)};
   self.text(&c.text,&self.f12w.clone(),rect(bx+12.0,ly+5.0,bx+bw-12.0,ly+34.0),&b);ly+=42.0;}
  let ci=self.chat_input.clone();
  self.input_box(rect(rx+14.0,h-58.0,x1-96.0,h-26.0),&ci,"Ketik perintah atau tugas santai…",4,a);
  self.btn_i(rect(x1-88.0,h-58.0,x1-14.0,h-26.0),"paper-plane-right","Kirim",true,a,81,0);
 }
 fn setting_rows(&self)->Vec<(i32,String,String,i32,bool,f32)>{
  let s=&self.data.settings;
  let tog=|id:i32,l:&str,on:bool|(id,l.to_string(),String::new(),0,on,0.0);
  let cyc=|id:i32,l:&str,v:String|(id,l.to_string(),v,2,false,0.0);
  let btn=|id:i32,l:&str,v:&str|(id,l.to_string(),v.to_string(),3,false,0.0);
  let sld=|id:i32,l:&str,v:String,f:f32|(id,l.to_string(),v,1,false,f);
  let blocks=["Kosong","Jam","Tanggal","Shalat","Pomodoro","Musik","Agent","Glyph"];
  match self.stab{
   0=>vec![sld(0,"Transparansi kaca",format!("{:.0}%",s.transparency),s.transparency/30.0),
    sld(1,"Radius pill",format!("{:.0} px",s.radius),(s.radius-12.0)/28.0),
    cyc(2,"Tema",THEMES[s.theme.clamp(0,10) as usize].0.into()),
    cyc(3,"Aksen",["Merah Nomad","Biru","Hijau","Kuning","Pink"][s.accent.clamp(0,4) as usize].into())],
   1=>vec![cyc(20,"Tampilan jam idle",["19.59","19:59","7:59 PM","19.59.05"][s.time_format.clamp(0,3) as usize].into()),
    cyc(21,"Blok kiri",blocks[s.idle_left.clamp(0,7) as usize].into()),
    cyc(22,"Blok tengah",blocks[s.idle_center.clamp(0,7) as usize].into()),
    cyc(23,"Blok kanan",blocks[s.idle_right.clamp(0,7) as usize].into()),
    sld(24,"Hover delay buka",format!("{} ms",s.hover_delay_ms),s.hover_delay_ms as f32/1000.0),
    tog(25,"Garis away saat pergi",s.away_line),tog(26,"Standby malam",s.standby)],
   2=>["Home","Dashboard","ToDo","Note","Shelf","Islamic","Qur'an","Health","System","Agent"].iter().enumerate()
    .map(|(i,l)|tog(40+i as i32,l,if i==0{true}else{s.modules[i-1]})).collect(),
   3=>vec![tog(60,"Wave biru saat main",s.wave),tog(61,"Lirik tersinkron (LRCLIB)",s.lyrics),
    tog(62,"HUD volume",s.hud_volume),tog(63,"Kontrol media",s.media_controls)],
   4=>vec![cyc(80,"Kota",s.prayer_city.clone()),
    cyc(81,"Metode hitung",if s.prayer_method=="Kemenag"{"Kemenag RI (MyQuran)".into()}else{s.prayer_method.clone()}),
    tog(82,"Suara pengingat adzan",s.adhan),cyc(83,"Ingatkan sebelum adzan",format!("{} menit",s.remind_before_min)),
    tog(84,"Ayat harian",s.verse),tog(85,"Kompas kiblat",s.qibla),tog(86,"Tanggal Hijriah",s.hijri),
    cyc(87,"Surah murottal",format!("Surah {}",s.quran_surah)),cyc(88,"Qari murottal",services::QARI_NAMES[s.quran_qari.clamp(0,5) as usize].into())],
   5=>vec![cyc(1000,"Target harian",format!("{} mL",s.water_target_ml)),
    cyc(1001,"Interval pengingat",format!("{} menit",s.water_interval_min)),
    cyc(1002,"Ukuran botol",format!("{} mL",s.bottle_ml)),
    cyc(1003,"Fokus",format!("{} menit",s.focus_min)),cyc(1004,"Istirahat",format!("{} menit",s.break_min)),
    tog(1005,"Suara selesai pomodoro",s.health_sound)],
   6=>vec![cyc(120,"Persona",if s.persona==1{"ALLFAA (konten)".into()}else{"Wanna (desain)".into()}),
    tog(121,"Status agent di pill ciut",s.agent_status_pill),
    btn(122,"Gemini API Key",if s.gemini_key.trim().is_empty(){"Atur key"}else{"Ganti key"}),
    btn(123,"Ingatan chat lokal","Hapus ingatan")],
   7=>vec![tog(140,"Autostart Windows",s.autostart),tog(141,"Selalu di atas",s.always_on_top),
    tog(142,"Click-through saat ciut",s.click_through_idle),tog(143,"Trim memory saat ciut",s.trim_memory),
    btn(146,"Bersihkan memory sekarang","Trim")],
   _=>vec![cyc(160,"Panggilan",s.address.clone()),
    cyc(161,"Bahasa sapaan agent",["Indonesia","English"][s.greeting_lang.clamp(0,1) as usize].into()),
    tog(162,"Day progress",s.day_progress),tog(163,"Clipboard klik-salin",s.clipboard_copy),
    tog(164,"Quota rings",s.quota_rings),btn(166,"Keluar dari Nomad","Keluar")],
  }
 }
 fn page_settings(&mut self,x0:f32,x1:f32,y:f32,h:f32,a:f32){
  let lx=x0+150.0;self.card(rect(x0,y,lx,h-16.0),a);
  self.head(x0+14.0,y+12.0,"NOMAD",a);
  let tabs=[("palette","Tampilan"),("moon-stars","Idle"),("squares-four","Modul"),("music-notes","Musik"),("mosque","Shalat"),("heartbeat","Kesehatan"),("robot","Agent"),("system","Sistem"),("globe","Umum")];
  let mut ty=y+32.0;
  for(i,t) in tabs.iter().enumerate(){
   let r=rect(x0+10.0,ty,lx-10.0,ty+26.0);
   if self.stab==i{self.rr(r,9.0,&self.cardb(a));}
   {let b=if self.stab==i{self.ink(a)}else{self.dim(a)};self.icon(t.0,r.left+17.0,ty+13.0,14.0,&b);}
   self.text(t.1,&self.f12.clone(),rect(r.left+30.0,ty,r.right-6.0,ty+26.0),&if self.stab==i{self.ink(a)}else{self.dim(a)});
   self.hit(r,90,i as i32);ty+=29.0;}
  self.text(concat!("v",env!("CARGO_PKG_VERSION")),&self.f11.clone(),rect(x0+14.0,h-42.0,x0+80.0,h-24.0),&self.dim(a));
  self.btn(rect(lx-76.0,h-44.0,lx-12.0,h-18.0),"Update",false,a,145,0);
  let rx=lx+8.0;self.card(rect(rx,y,x1,h-16.0),a);
  let heads=["GAYA PILL","FORMAT JAM","HALAMAN DI NAV","MUSIK","SHALAT","AIR MINUM","AGENT DI PILL","SISTEM","UMUM"];
  self.head(rx+14.0,y+12.0,heads[self.stab],a);
  let mut ry=y+34.0;
  if self.stab==0{
   let modes=["Notch","Capsule","Island"];let mw=(x1-rx-44.0)/3.0;
   for(i,m) in modes.iter().enumerate(){
    let r=rect(rx+14.0+i as f32*(mw+8.0),ry,rx+14.0+mw+i as f32*(mw+8.0),ry+32.0);
    self.rr(r,9.0,&if self.data.settings.mode==i as i32{self.ink(a)}else{self.cardb(a)});
    self.text(m,&self.f12c.clone(),r,&if self.data.settings.mode==i as i32{self.brush(color(0.03,0.03,0.04,a))}else{self.dim(a)});
    self.hit(r,100,100+i as i32);}
   ry+=42.0;
   self.text("Posisi pill",&self.f12.clone(),rect(rx+14.0,ry,rx+110.0,ry+30.0),&self.ink(a));
   let pos=[("align-left","Kiri"),("align-center","Tengah"),("align-right","Kanan")];let pw=(x1-rx-150.0)/3.0;
   for(i,p) in pos.iter().enumerate(){
    let r=rect(rx+118.0+i as f32*(pw+6.0),ry,rx+118.0+pw+i as f32*(pw+6.0),ry+30.0);
    self.rr(r,9.0,&if self.data.settings.position==i as i32{self.ink(a)}else{self.cardb(a)});
    {let b=if self.data.settings.position==i as i32{self.brush(color(0.03,0.03,0.04,a))}else{self.dim(a)};
     self.icon(p.0,(r.left+r.right)/2.0-24.0,(r.top+r.bottom)/2.0,14.0,&b);
     self.text(p.1,&self.f11c.clone(),rect(r.left+22.0,r.top,r.right,r.bottom),&b);}
    self.hit(r,100,110+i as i32);}
   ry+=40.0;
   self.head(rx+14.0,ry,"TEMA",a);ry+=18.0;
   let tw=(x1-rx-28.0)/4.0;
   for i in 0..11{
    let cx=rx+14.0+(i%4) as f32*tw;let cy2=ry+(i/4) as f32*30.0;
    let c=THEMES[i].1;self.circle(cx+10.0,cy2+10.0,8.0,&self.brush(color(c.0,c.1,c.2,a)));
    if self.data.settings.theme==i as i32{unsafe{let _=self.target.DrawEllipse(&D2D1_ELLIPSE{point:pt(cx+10.0,cy2+10.0),radiusX:11.0,radiusY:11.0},&self.ink(a),1.6,None);}}
    self.text(THEMES[i].0,&self.f10.clone(),rect(cx+22.0,cy2,cx+tw-2.0,cy2+20.0),&self.dim(a));
    self.hit(rect(cx,cy2,cx+tw,cy2+24.0),100,200+i as i32);}
   ry+=96.0;
  }
  if self.stab==1{
   self.rr(rect(rx+14.0,ry,x1-14.0,ry+40.0),20.0,&self.brush(color(0.02,0.02,0.03,a)));
   let n=now();self.text(&clock_str(&n,self.data.settings.time_format),&self.f15.clone(),rect(rx+30.0,ry,rx+110.0,ry+40.0),&self.ink(a));
   self.glyph(x1-38.0,ry+20.0,a);
   self.text("Pratinjau idle",&self.f10.clone(),rect(rx+120.0,ry,x1-70.0,ry+40.0),&self.faint(a));ry+=50.0;
  }
  if self.stab==3{
   let vol=self.volume.as_ref().map(|v|v.percent).unwrap_or(0);
   self.text(&format!("Volume sistem {}%",vol),&self.f12.clone(),rect(rx+14.0,ry,rx+170.0,ry+24.0),&self.ink(a));
   self.slider(rect(rx+180.0,ry+5.0,x1-20.0,ry+19.0),vol as f32/100.0,a);self.hit(rect(rx+180.0,ry,x1-20.0,ry+24.0),120,0);ry+=30.0;
   let br=self.brightness.as_ref().and_then(|b|b.percent);
   self.text(&match br{Some(v)=>format!("Kecerahan {}%",v),None=>"Kecerahan —".into()},&self.f12.clone(),rect(rx+14.0,ry,rx+170.0,ry+24.0),&self.ink(a));
   self.slider(rect(rx+180.0,ry+5.0,x1-20.0,ry+19.0),br.unwrap_or(0) as f32/100.0,a);self.hit(rect(rx+180.0,ry,x1-20.0,ry+24.0),121,0);ry+=36.0;
  }
  let rows=self.setting_rows();
  let two_col=self.stab==2;
  for(i,(id,label,value,kind,on,frac)) in rows.iter().enumerate(){
   let (col,rowi)=if two_col{(i%2,i/2)}else{(0,i)};
   let colw=if two_col{(x1-rx-36.0)/2.0}else{x1-rx-28.0};
   let cx=rx+14.0+col as f32*(colw+8.0);let cy2=ry+rowi as f32*34.0;
   if cy2+30.0>h-20.0{continue}
   self.text(label,&self.f12.clone(),rect(cx,cy2,cx+colw-120.0,cy2+30.0),&self.ink(a));
   match kind{
    0=>{self.toggle(cx+colw-42.0,cy2+4.0,*on,a,100,*id);}
    1=>{self.slider(rect(cx+colw-150.0,cy2+8.0,cx+colw-58.0,cy2+22.0),*frac,a);
        self.text(value,&self.f11.clone(),rect(cx+colw-54.0,cy2,cx+colw,cy2+30.0),&self.dim(a));
        self.hit(rect(cx+colw-150.0,cy2,cx+colw-58.0,cy2+30.0),101,*id);}
    3=>{self.btn(rect(cx+colw-118.0,cy2+2.0,cx+colw,cy2+30.0),value,false,a,100,*id);}
    _=>{self.btn(rect(cx+colw-150.0,cy2+2.0,cx+colw,cy2+30.0),&format!("{} ›",value),false,a,100,*id);}
   }
  }
  if self.stab==2{
   // Pilih quick toggles yang tampil di Dash (katalog 12).
   let qy=ry+5.0*34.0+4.0;
   self.head(rx+14.0,qy,"QUICK TOGGLES DI DASH",a);
   self.btn(rect(x1-196.0,qy-4.0,x1-108.0,qy+20.0),"Semua halaman",false,a,100,50);
   self.btn(rect(x1-100.0,qy-4.0,x1-14.0,qy+20.0),"Ringkas",false,a,100,51);
   let cw=(x1-rx-28.0-24.0)/4.0;
   for i in 0..12{
    let cx=rx+14.0+(i%4) as f32*(cw+8.0);let cy2=qy+24.0+(i/4) as f32*27.0;
    let on=self.data.settings.quick_toggles[i];
    let r=rect(cx,cy2,cx+cw,cy2+23.0);
    self.rr(r,8.0,&if on{self.accb(a)}else{self.cardb(a)});
    let b=if on{self.brush(color(0.03,0.03,0.04,a))}else{self.dim(a)};
    self.icon(QUICK[i].0,cx+13.0,cy2+11.5,13.0,&b);
    self.text(QUICK[i].1,&self.f10.clone(),rect(cx+22.0,cy2,cx+cw-4.0,cy2+23.0),&b);
    self.hit(r,318,i as i32);}
  }
 }
 fn draw_modal(&mut self,w:f32,h:f32,a:f32){
  if self.modal==0{return}
  self.rr(rect(0.0,0.0,w,h),0.0,&self.brush(color(0.0,0.0,0.0,0.55*a)));
  let mw=448.0;let mx=(w-mw)/2.0;let my=(h-170.0)/2.0;
  self.rr(rect(mx,my,mx+mw,my+170.0),20.0,&self.brush(color(0.08,0.08,0.10,a)));
  let title=if self.modal==1{"Gemini API Key"}else{"Sapaan"};
  self.text(title,&self.f15.clone(),rect(mx+22.0,my+16.0,mx+mw-22.0,my+46.0),&self.ink(a));
  let shown=if self.modal==1{"•".repeat(self.modal_input.chars().count())}else{self.modal_input.clone()};
  self.input_box(rect(mx+22.0,my+56.0,mx+mw-22.0,my+96.0),&shown,if self.modal==1{"Tempel API key Gemini…"}else{"Panggilan, mis. Mr Wan"},6,a);
  self.btn(rect(mx+mw-216.0,my+112.0,mx+mw-126.0,my+146.0),"Batal",false,a,111,0);
  self.btn(rect(mx+mw-118.0,my+112.0,mx+mw-22.0,my+146.0),"Simpan",true,a,110,0);
 }
 fn draw_expanded(&mut self,w:f32,h:f32,a:f32){
  let(x0,x1)=self.draw_topbar(w,a);let y=if self.island(){50.0}else{46.0};
  match self.page{
   0=>self.page_home(x0,x1,y,h,a),1=>self.page_dash(x0,x1,y,h,a),2=>self.page_todo(x0,x1,y,h,a),
   3=>self.page_note(x0,x1,y,h,a),4=>self.page_shelf(x0,x1,y,h,a),5=>self.page_islamic(x0,x1,y,h,a),
   6=>self.page_quran(x0,x1,y,h,a),7=>self.page_health(x0,x1,y,h,a),8=>self.page_system(x0,x1,y,h,a),9=>self.page_agent(x0,x1,y,h,a),
   _=>self.page_settings(x0,x1,y,h,a),
  }
  self.quran_mini(x0,x1,h,a);
  if !self.toast.is_empty(){
   // Toast jangan ikut aksen tema (Classic = merah banget): sukses/info hijau
   // lembut, gagal merah lembut.
   let low=self.toast.to_lowercase();
   let err=low.contains("gagal")||low.contains("error")||low.contains("tidak bisa");
   let c=if err{color(1.0,0.55,0.55,a)}else{color(0.55,0.88,0.62,a)};
   self.text(&self.toast.clone(),&self.f11.clone(),rect(x0,h-16.0,x1,h-2.0),&self.brush(c));}
  self.draw_modal(w,h,a);
 }
 fn draw(&mut self){
  self.hits.clear();
  let(w,h,r,yoff)=self.dims();
  let w_px=(w*self.scale).round() as i32;let h_px=(h*self.scale).round() as i32;
  self.ensure_dib(w_px,h_px);self.draw_count+=1;
  unsafe{
   let sub=RECT{left:0,top:0,right:w_px,bottom:h_px};
   if let Err(e)=self.target.BindDC(self.mem_dc,&sub){log(&format!("BindDC gagal: {e}"));return}
   self.target.SetDpi(96.0*self.scale,96.0*self.scale);
   self.target.BeginDraw();self.target.Clear(Some(&color(0.0,0.0,0.0,0.0)));
   let shape=self.shape(w,h,r);
   let tr=self.data.settings.transparency.clamp(0.0,30.0)/100.0;
   if self.island(){
    // Kaca Island persis Tauri 0.4.6: base rgb(10,10,13) alpha expanded
    // 1-tr (default 6% -> .94), idle max(.86,.95-tr); gradasi highlight
    // putih .07/.055 -> .015/.01 @42% -> hitam .18/.14; border white.11;
    // inset highlight atas white.10. (backdrop blur 14px + shadow Tauri
    // tidak bisa di layered window tanpa acrylic/padding: gradasi+alpha
    // ini padanannya, RAM tetap ringan.)
    let tc=smooth(self.t.clamp(0.0,1.0));
    let alpha=lerp((0.95-tr).max(0.86),1.0-tr,tc);
    let alpha=alpha*(1.0-smooth(self.hide_t.clamp(0.0,1.0)));
    let _=self.target.FillGeometry(&shape,&self.brush(color(10.0/255.0,10.0/255.0,13.0/255.0,alpha)),None);
    let stops=[(0.0,color(1.0,1.0,1.0,lerp(0.07,0.055,tc))),
     (0.42,color(1.0,1.0,1.0,lerp(0.015,0.01,tc))),
     (1.0,color(0.0,0.0,0.0,lerp(0.18,0.14,tc)))];
    let gs:Vec<_>=stops.iter().map(|(p,c)|D2D1_GRADIENT_STOP{position:*p,color:*c}).collect();
    if let Ok(coll)=self.target.CreateGradientStopCollection(&gs,D2D1_GAMMA_2_2,D2D1_EXTEND_MODE_CLAMP){
     let props=D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES{startPoint:pt(0.0,0.0),endPoint:pt(0.0,h)};
     if let Ok(br)=self.target.CreateLinearGradientBrush(&props,None,&coll){
      let _=self.target.FillGeometry(&shape,&br,None);}}
    let _=self.target.DrawGeometry(&shape,&self.brush(color(1.0,1.0,1.0,0.11*alpha)),1.0,None);
    let e=self.ear();
    let _=self.target.DrawLine(pt(e+2.0,0.5),pt(w-e-2.0,0.5),&self.brush(color(1.0,1.0,1.0,0.10*alpha)),1.0,None);
   }else{
    let alpha=lerp((0.95-tr).max(0.70),1.0-tr,smooth(self.t.clamp(0.0,1.0)))*(1.0-smooth(self.hide_t.clamp(0.0,1.0)));
    let _=self.target.FillGeometry(&shape,&self.brush(color(0.02,0.02,0.03,alpha)),None);
    let _=self.target.DrawGeometry(&shape,&self.brush(color(1.0,1.0,1.0,0.08*alpha)),1.0,None);
   }
   let ht=smooth(self.hide_t.clamp(0.0,1.0));
   let tc=self.t.clamp(0.0,1.0);
   if tc<0.4&&ht<0.9{self.draw_idle(w,h,(1.0-smooth(tc/0.4))*(1.0-ht));}
   if tc>0.25&&ht<0.9{
    // konten expanded meluncur naik + fade mengikuti spring (bukan muncul patah)
    let slide=(1.0-smooth((tc-0.25)/0.75))*10.0;
    self.target.SetTransform(&Matrix3x2{M11:1.0,M12:0.0,M21:0.0,M22:1.0,M31:0.0,M32:slide});
    self.draw_expanded(w,h,smooth((tc-0.25)/0.75)*(1.0-ht));
    self.target.SetTransform(&Matrix3x2{M11:1.0,M12:0.0,M21:0.0,M22:1.0,M31:0.0,M32:0.0});
   }
   if ht>0.02{ // garis tipis pengganti pill
    self.rr(rect(14.0,h/2.0-2.0,w-14.0,h/2.0+2.0),2.0,
     &self.brush(color(0.78,0.78,0.84,ht)));}
   if let Err(e)=self.target.EndDraw(None,None){log(&format!("EndDraw gagal: {e}"));return}
   let stride=self.dib_w as usize;let n=(w_px*h_px) as usize;self.mask_buf.resize(n,0);
   for yy in 0..h_px as usize{let row=self.dib_bits.add(yy*stride);
    std::ptr::copy_nonoverlapping(row,self.mask_buf.as_mut_ptr().add(yy*w_px as usize),w_px as usize);}
   self.target.BeginDraw();self.target.Clear(Some(&color(0.0,0.0,0.0,0.0)));
   let ht2=smooth(self.hide_t.clamp(0.0,1.0));
   let malpha=(if self.island(){lerp((0.95-tr).max(0.86),1.0-tr,smooth(self.t.clamp(0.0,1.0)))}
    else{lerp((0.95-tr).max(0.70),1.0-tr,smooth(self.t.clamp(0.0,1.0)))})*(1.0-ht2);
   let _=self.target.FillGeometry(&shape,&self.brush(color(1.0,1.0,1.0,malpha)),None);
   if ht2>0.02{self.rr(rect(14.0,h/2.0-2.0,w-14.0,h/2.0+2.0),2.0,
    &self.brush(color(1.0,1.0,1.0,ht2)));}
   if let Err(e)=self.target.EndDraw(None,None){log(&format!("EndDraw mask gagal: {e}"));return}
   for yy in 0..h_px as usize{let row=self.dib_bits.add(yy*stride);
    for xx in 0..w_px as usize{let mask=*row.add(xx);
     let cov=(mask&0xff).max((mask>>8)&0xff).max((mask>>16)&0xff);
     let px=self.mask_buf[yy*w_px as usize+xx];
     *row.add(xx)=(px&0x00ff_ffff)|(cov<<24);}}
   if let Ok(path)=std::env::var("NOMAD_SHOT_BMP"){
    let shot_after:u32=std::env::args().find_map(|a|a.strip_prefix("--shot-after=").and_then(|v|v.parse().ok())).unwrap_or(4);
    if self.draw_count>=shot_after{
     use std::io::Write;
     let stride=self.dib_w as usize;let row_bytes=(w_px*4) as usize;
     let img_size=row_bytes*h_px as usize;
     let mut out:Vec<u8>=Vec::with_capacity(14+124+img_size);
     out.extend_from_slice(b"BM");out.extend_from_slice(&((14+124+img_size) as u32).to_le_bytes());
     out.extend_from_slice(&[0;4]);out.extend_from_slice(&((14+124) as u32).to_le_bytes());
     out.extend_from_slice(&124u32.to_le_bytes());out.extend_from_slice(&w_px.to_le_bytes());
     out.extend_from_slice(&(-h_px).to_le_bytes());out.extend_from_slice(&1u16.to_le_bytes());
     out.extend_from_slice(&32u16.to_le_bytes());out.extend_from_slice(&3u32.to_le_bytes()); // BI_BITFIELDS
     out.extend_from_slice(&(img_size as u32).to_le_bytes());out.extend_from_slice(&[0;16]);
     out.extend_from_slice(&0x00ff0000u32.to_le_bytes());out.extend_from_slice(&0x0000ff00u32.to_le_bytes());
     out.extend_from_slice(&0x000000ffu32.to_le_bytes());out.extend_from_slice(&0xff000000u32.to_le_bytes());
     out.extend_from_slice(b"Win ");out.extend_from_slice(&[0;64]);
     for yy in 0..h_px as usize{let row=self.dib_bits.add(yy*stride) as *const u8;
      out.extend_from_slice(std::slice::from_raw_parts(row,row_bytes));}
     if let Ok(mut f)=std::fs::File::create(&path){let _=f.write_all(&out);}
     std::env::remove_var("NOMAD_SHOT_BMP");
     if std::env::args().any(|a|a=="--shot-exit"){std::process::exit(0);}
    }
   }
   let mon_w=self.mon.right-self.mon.left;
   let dx=match self.data.settings.position{0=>self.mon.left+(16.0*self.scale) as i32,
    2=>self.mon.right-w_px-(16.0*self.scale) as i32,_=>self.mon.left+(mon_w-w_px)/2};
   let dst=POINT{x:dx,y:self.mon.top+(yoff*self.scale) as i32};
   let size=SIZE{cx:w_px,cy:h_px};let src=POINT{x:0,y:0};
   let blend=BLENDFUNCTION{BlendOp:AC_SRC_OVER as u8,BlendFlags:0,SourceConstantAlpha:255,AlphaFormat:AC_SRC_ALPHA as u8};
   match UpdateLayeredWindow(self.hwnd,None,Some(&dst),Some(&size),self.mem_dc,Some(&src),COLORREF(0),Some(&blend),ULW_ALPHA){
    Ok(())=>{if self.draw_count<=3{log(&format!("draw #{} ok {}x{} dst=({},{}) page={}",self.draw_count,w_px,h_px,dst.x,dst.y,self.page));}}
    Err(e)=>log(&format!("UpdateLayeredWindow gagal: {e}"))}
   let _=SetWindowPos(self.hwnd,if self.data.settings.always_on_top{HWND_TOPMOST}else{HWND_NOTOPMOST},
    dst.x,dst.y,w_px,h_px,SWP_NOACTIVATE|SWP_SHOWWINDOW);
  }
 }
 fn refresh_monitor(&mut self){unsafe{
  let mut cursor=POINT::default();let _=GetCursorPos(&mut cursor);
  let hmon=MonitorFromPoint(cursor,MONITOR_DEFAULTTOPRIMARY);
  let mut mi=MONITORINFO{cbSize:std::mem::size_of::<MONITORINFO>() as u32,..Default::default()};
  if GetMonitorInfoW(hmon,&mut mi).as_bool(){self.mon=mi.rcMonitor;}
 }}
 fn kick_anim(&mut self){
  if self.anim_last.is_none(){self.anim_last=Some(Instant::now());}
  unsafe{SetTimer(self.hwnd,TIMER_ANIM,8,None);}
 }
 fn animate_to(&mut self,to:f32){
  self.t_to=to;self.kick_anim();
  if to<0.5&&self.data.settings.trim_memory{backend::trim_memory();}
 }
 fn anim_tick(&mut self){
  let now=Instant::now();
  let dt=self.anim_last.map(|t|now.duration_since(t).as_secs_f32()).unwrap_or(0.016).clamp(0.001,0.05);
  self.anim_last=Some(now);
  // spring expand/collapse: sedikit overshoot kayak Poni, tidak kaku, tidak patah
  spring(&mut self.t,&mut self.t_vel,self.t_to,dt,190.0,23.0);
  spring(&mut self.hide_t,&mut self.hide_vel,if self.hidden{1.0}else{0.0},dt,170.0,24.0);
  // tinggi/lebar halaman ikut spring saat ganti halaman
  spring(&mut self.cur_h,&mut self.h_vel,PAGE_H[self.page],dt,170.0,25.0);
  let ew_t=(if self.page==10{580.0}else{560.0})+if self.island(){4.0}else{0.0};
  spring(&mut self.cur_ew,&mut self.ew_vel,ew_t,dt,170.0,25.0);
  // scroll lirik ayat: spring ke ayat aktif, halus ikut murottal
  spring(&mut self.quran_scroll,&mut self.quran_scroll_vel,self.quran_idx as f32,dt,90.0,17.0);
  spring(&mut self.lyrics_scroll,&mut self.lyrics_scroll_vel,self.lyrics_idx as f32,dt,90.0,17.0);
  // pill nav aktif meluncur
  let (tx,tw)=unsafe{(NAV_TX,NAV_TW)};
  if tx!=0.0{spring(&mut self.nav_x,&mut self.nav_vel,tx,dt,240.0,27.0);
             spring(&mut self.nav_w,&mut self.nav_wvel,tw,dt,240.0,27.0);}
  let settled=(self.t-self.t_to).abs()<0.001&&self.t_vel.abs()<0.01
   &&(self.hide_t-if self.hidden{1.0}else{0.0}).abs()<0.002&&self.hide_vel.abs()<0.02
   &&(self.quran_scroll-self.quran_idx as f32).abs()<0.002&&self.quran_scroll_vel.abs()<0.02
   &&(self.lyrics_scroll-self.lyrics_idx as f32).abs()<0.002&&self.lyrics_scroll_vel.abs()<0.02
   &&(self.cur_h-PAGE_H[self.page]).abs()<0.4&&self.h_vel.abs()<4.0
   &&(tx==0.0||(self.nav_x-tx).abs()<0.4);
  if settled{self.t=self.t_to;self.t_vel=0.0;self.hide_t=if self.hidden{1.0}else{0.0};self.hide_vel=0.0;self.quran_scroll=self.quran_idx as f32;self.quran_scroll_vel=0.0;self.lyrics_scroll=self.lyrics_idx as f32;self.lyrics_scroll_vel=0.0;self.cur_h=PAGE_H[self.page];
   self.anim_last=None;unsafe{let _=KillTimer(self.hwnd,TIMER_ANIM);}}
  self.draw();
 }
 fn toast(&mut self,msg:String){self.toast=msg;self.toast_at=Some(Instant::now());}
 fn set_hidden(&mut self,on:bool){
  self.hidden=on;
  if on{self.pinned=false;self.focus=0;self.modal=0;self.animate_to(0.0);}
  self.kick_anim();}
 fn spawn<F:FnOnce()->Msg+Send+'static>(&self,f:F){
  let tx=self.tx.clone();let hwnd=self.hwnd.0 as isize;
  std::thread::spawn(move||{let m=f();if tx.send(m).is_ok(){
   unsafe{let _=PostMessageW(HWND(hwnd),WM_ASYNC,WPARAM(0),LPARAM(0));}}});
 }
 fn quran_ensure(&mut self){
  let need=self.quran.as_ref().map(|q|q.nomor!=self.data.settings.quran_surah).unwrap_or(true);
  if need&&!self.quran_loading{
   self.quran_loading=true;self.quran_err.clear();
   let n=self.data.settings.quran_surah;
   self.spawn(move||Msg::Quran(services::fetch_quran_surah(n)));}
  if self.quran_list.is_empty(){
   self.spawn(||Msg::QuranList(services::fetch_quran_list()));}
 }
 fn quran_play_current(&mut self){
  let Some(q)=self.quran.clone() else{self.quran_ensure();self.toast("Memuat surah dulu, Mr Wan…".into());return};
  let Some(ay)=q.ayat.get(self.quran_idx).cloned() else{return};
  let qari=self.data.settings.quran_qari.clamp(0,5);
  let url=ay.audio[qari as usize].clone();
  self.quran_token+=1;let token=self.quran_token;
  self.quran_playing=true;self.quran_paused=false;self.quran_pos_ms=0;self.quran_len_ms=0;
  self.data.settings.quran_ayah=ay.nomor;self.save();
  log(&format!("quran play {}:{} qari {}",q.nomor,ay.nomor,qari+1));
  if self.quran_demo{return}
  unsafe{SetTimer(self.hwnd,TIMER_QURAN,250,None);}
  let (surah,ayah)=(q.nomor,ay.nomor);
  self.spawn(move||Msg::QuranAudio(services::quran_audio_file(&url,qari,surah,ayah),token));
  // prefetch ayat berikutnya biar sambungan antar ayat mulus
  if let Some(next)=q.ayat.get(self.quran_idx+1).cloned(){
   let nurl=next.audio[qari as usize].clone();let nayah=next.nomor;
   std::thread::spawn(move||{let _=services::quran_audio_file(&nurl,qari,surah,nayah);});}
 }
 fn quran_toggle(&mut self){
  if self.quran_playing&&!self.quran_paused{
   if !self.quran_demo{backend::quran_pause();}
   self.quran_paused=true;
  }else if self.quran_paused{
   if !self.quran_demo{backend::quran_resume();}
   self.quran_paused=false;
   unsafe{SetTimer(self.hwnd,TIMER_QURAN,250,None);}
  }else{
   if self.quran.is_none(){self.quran_ensure();}
   self.quran_play_current();
  }
  self.draw();
 }
 fn quran_stop(&mut self){
  self.quran_token+=1;self.quran_playing=false;self.quran_paused=false;
  self.quran_pos_ms=0;self.quran_len_ms=0;
  if !self.quran_demo{backend::quran_stop();}
  unsafe{let _=KillTimer(self.hwnd,TIMER_QURAN);}
 }
 fn quran_goto(&mut self,idx:i32,autoplay:bool){
  let total=self.quran.as_ref().map(|q|q.ayat.len() as i32).unwrap_or(0);
  if total==0{return}
  self.quran_idx=idx.clamp(0,total-1) as usize;self.kick_anim();
  self.quran_pos_ms=0;self.quran_len_ms=0;
  if let Some(q)=&self.quran{self.data.settings.quran_ayah=self.quran_idx as i32+1;let _=q;self.save();}
  if autoplay||self.quran_playing||self.quran_paused{self.quran_play_current();}
  self.draw();
 }
 fn quran_set_surah(&mut self,nomor:i32){
  let nomor=nomor.clamp(1,114);
  if nomor==self.data.settings.quran_surah&&self.quran.is_some(){self.quran_picker=false;self.draw();return}
  let was=self.quran_playing||self.quran_paused;
  self.quran_stop();
  self.data.settings.quran_surah=nomor;self.data.settings.quran_ayah=1;self.save();
  self.quran=None;self.quran_idx=0;self.quran_scroll=0.0;self.quran_scroll_vel=0.0;self.quran_picker=false;self.quran_err.clear();
  self.quran_ensure();
  if was{self.toast("Surah diganti, klik play buat murottal.".into());}
  self.draw();
 }
 fn quran_poll(&mut self){
  if self.quran_demo||!self.quran_playing||self.quran_paused{return}
  let mode=backend::quran_mode();
  if mode=="playing"||mode=="paused"{
   self.quran_pos_ms=backend::quran_position_ms();
   self.quran_len_ms=backend::quran_length_ms();
   self.wave_phase+=0.14;
   self.draw();return;
  }
  if mode=="stopped"{
   // ayat selesai -> ayat berikutnya, teks pill ikut pindah (sinkron)
   let total=self.quran.as_ref().map(|q|q.ayat.len()).unwrap_or(0);
   if self.quran_idx+1<total{
    self.quran_idx+=1;self.kick_anim();self.quran_play_current();
   }else{
    let name=self.quran.as_ref().map(|q|q.nama_latin.clone()).unwrap_or_default();
    self.quran_stop();
    self.toast(format!("Surah {} selesai, Mr Wan.",name));
   }
   self.draw();
  }
 }
 fn fetch_prayer(&self){
  let city=self.data.settings.prayer_city.clone();let n=now();
  self.spawn(move||Msg::Prayer(services::fetch_prayer(&city,n.y,n.mo,n.d)));
 }
 fn fetch_weather(&mut self){
  if self.weather_asked{return}
  // throttle retry gagal 60 detik, data sukses refresh 30 menit
  if let Some(t)=self.weather_try{
   let wait=if self.weather.is_some(){1800}else{60};
   if t.elapsed().as_secs()<wait{return}}
  self.weather_asked=true;self.weather_try=Some(Instant::now());
  let city=self.data.settings.prayer_city.clone();
  self.spawn(move||Msg::Weather(services::fetch_weather(&city)));
 }
 fn heavy_probe(&mut self){
  self.heavy_at=Some(Instant::now());
  self.battery=backend::get_battery_status();
  self.spawn(||Msg::Media(backend::get_media_session()));
  self.spawn(||Msg::Wifi(backend::get_wifi_status()));
  if self.t>0.5&&(self.page==1||self.page==10){
   self.spawn(||Msg::Volume(backend::get_volume()));
   self.spawn(||Msg::Brightness(backend::get_brightness()));
  }
 }
 fn drain_async(&mut self){
  while let Ok(m)=self.rx.try_recv(){
   match m{
    Msg::Prayer(Ok(times))=>{let n=now();
     self.data.prayer_cache=times.to_vec();self.data.prayer_cache_date=today_key(&n);
     self.data.prayer_cache_city=self.data.settings.prayer_city.clone();self.data.save();
     self.prayer=Some(times);}
    Msg::Prayer(Err(e))=>log(&format!("prayer gagal: {e}")),
    Msg::Weather(Ok(w))=>{self.weather=Some(w);self.weather_err.clear();self.weather_asked=false;log("weather ok");}
    Msg::Weather(Err(e))=>{log(&format!("weather gagal: {e}"));self.weather_err=e;self.weather_asked=false;}
    Msg::Media(media)=>{
     if !self.lyrics_demo{
      let key=format!("{}|{}|{}",media.title,media.artist,media.duration_sec.round() as i64);
      if media.is_active&&self.data.settings.lyrics&&!media.title.trim().is_empty()&&key!=self.lyrics_key{
       self.lyrics_key=key.clone();self.lyrics.clear();self.lyrics_idx=0;self.lyrics_scroll=0.0;
       let(t,ar,al,d)=(media.title.clone(),media.artist.clone(),media.album.clone(),media.duration_sec);
       self.spawn(move||Msg::Lyrics(services::fetch_lyrics(&t,&ar,&al,d),key));}
      if !media.is_active{self.lyrics_key.clear();self.lyrics.clear();}
      self.media=media;self.media_at=Some(Instant::now());self.lyrics_update();
     }}
    Msg::Wifi(w)=>self.wifi=w,
    Msg::Lyrics(res,key)=>{
     if key==self.lyrics_key{match res{
      Ok((lines,synced))=>{log(&format!("lyrics ok {} baris synced={}",lines.len(),synced));
       self.lyrics=lines;self.lyrics_synced=synced;self.lyrics_idx=0;self.lyrics_scroll=0.0;
       self.lyrics_update();self.lyrics_scroll=self.lyrics_idx as f32;}
      Err(e)=>log(&format!("lyrics gagal: {e}"))}}}
    Msg::Agent(res)=>{self.agent_typing=false;self.agent_done=Some(Instant::now());
     let text=res.unwrap_or_else(|e|e);
     self.data.chats.push(ChatMsg{from_user:false,text});self.data.save();}
    Msg::Toast(t)=>self.toast(t),
    Msg::Shelf(files)=>{for f in files{
      if !self.data.shelf.iter().any(|x|x.path==f.path){
       self.data.shelf.push(ShelfItem{path:f.path,name:f.name,size:f.size});}}
     self.data.save();}
    Msg::Quran(res)=>{self.quran_loading=false;match res{
      Ok(q)=>{log(&format!("quran ok {} {} ayat",q.nama_latin,q.ayat.len()));
       self.quran_idx=((self.data.settings.quran_ayah-1).max(0) as usize).min(q.ayat.len().saturating_sub(1));
       self.quran_scroll=self.quran_idx as f32;self.quran_scroll_vel=0.0;
       self.quran=Some(q);self.quran_err.clear();
       if self.quran_demo{self.quran_playing=true;self.quran_paused=false;}}
      Err(e)=>{log(&format!("quran gagal: {e}"));self.quran_err=e;}}}
    Msg::QuranList(res)=>match res{Ok(l)=>self.quran_list=l,Err(e)=>{log(&format!("quran list gagal: {e}"));if self.quran_err.is_empty(){self.quran_err=e;}}}
    Msg::QuranAudio(res,token)=>{
     if token==self.quran_token&&self.quran_playing&&!self.quran_paused{
      match res{Ok(path)=>match backend::quran_play_file(&path){
        Ok(())=>{self.quran_len_ms=backend::quran_length_ms();}
        Err(e)=>{log(&format!("quran MCI gagal: {e}"));self.quran_stop();self.toast("Murottal gagal diputar di laptop ini.".into());}}
       Err(e)=>{log(&format!("quran audio gagal: {e}"));self.quran_stop();self.toast(e);}}}}
    Msg::Volume(v)=>self.volume=Some(v),
    Msg::Brightness(b)=>self.brightness=Some(b),
   }
  }
  self.draw();
 }
 fn tick(&mut self){
  let n=now();
  // reset harian water/pomodoro
  if self.data.water_date!=today_key(&n){self.data.water_ml=0;self.data.water_date=today_key(&n);self.data.save();}
  if self.data.pomodoro_date!=today_key(&n){self.data.pomodoro_done_today=0;self.data.pomodoro_date=today_key(&n);self.data.save();}
  if self.pomo_running{
   if self.pomo_left>0{self.pomo_left-=1;}
   if self.pomo_left<=0{
    if !self.pomo_break{self.data.pomodoro_done_today+=1;self.pomo_sessions+=1;self.data.save();
     self.pomo_break=true;self.pomo_left=self.data.settings.break_min*60;self.toast("Fokus selesai, rehat dulu Mr Wan.".into());}
    else{self.pomo_break=false;self.pomo_running=false;self.pomo_left=self.data.settings.focus_min*60;
     self.toast("Rehat selesai, siap fokus lagi.".into());}
   }
  }
  if self.media.is_playing||self.quran_playing{self.wave_phase+=0.55;}
  if self.quran_playing&&!self.quran_paused{self.quran_poll();}
  if self.media.is_active&&self.data.settings.lyrics{self.lyrics_update();}
  let heavy_due=self.heavy_at.map(|t|t.elapsed().as_secs()>=if self.t>0.5{2}else{10}).unwrap_or(true);
  if heavy_due{self.heavy_probe();}
  if self.t>0.5{
   if let Ok(s)=backend::get_system_stats(&self.sys){
    let ram=if s.total_memory>0{s.used_memory as f32*100.0/s.total_memory as f32}else{0.0};
    self.hist.push((s.cpu_usage,ram));if self.hist.len()>40{self.hist.remove(0);}
    self.stats=Some(s);}
  }
  if self.t>0.5&&self.page==1{self.fetch_weather();}
  if self.toast_at.map(|t|t.elapsed().as_secs()>=4).unwrap_or(false){self.toast.clear();self.toast_at=None;}
  self.standby=self.data.settings.standby&&(n.h>=23||n.h<5)&&self.t<0.5&&!self.quran_playing&&!self.quran_paused;
  // idle: trim working set berkala biar RAM idle tetap rendah
  if self.t<0.5&&self.data.settings.trim_memory&&n.s%30==0{backend::trim_memory();}
  self.draw();
 }
 fn save(&self){self.data.save();}
 fn agent_send(&mut self,msg:String){
  let msg=msg.trim().to_string();if msg.is_empty(){return}
  self.data.chats.push(ChatMsg{from_user:true,text:msg.clone()});self.save();
  let low=msg.to_lowercase();
  // parser lokal jujur: perintah yang bisa dieksekusi lokal
  let local:Option<String>=if low.starts_with("tambah task")||low.starts_with("catat task"){
   let title=msg.splitn(3,' ').nth(2).unwrap_or("Task baru").to_string();
   self.data.tasks.push(Task{title:title.clone(),done:false,priority:1,deadline:String::new()});self.save();
   Some(format!("Task “{}” masuk to-do, Mr Wan.",title))
  }else if low.contains("to-do hari ini")||low.contains("todo hari ini"){
   let open:Vec<String>=self.data.tasks.iter().filter(|t|!t.done).map(|t|t.title.clone()).collect();
   Some(if open.is_empty(){"To-do kosong, santai Mr Wan.".into()}else{format!("To-do terbuka: {}.",open.join(", "))})
  }else if low.starts_with("minum"){
   self.data.water_ml+=250;self.save();Some(format!("Air dicatat, total {} mL.",self.data.water_ml))
  }else{None};
  if let Some(reply)=local{
   self.data.chats.push(ChatMsg{from_user:false,text:reply});self.save();
   self.agent_done=Some(Instant::now());return;}
  if self.data.settings.gemini_key.trim().is_empty(){
   self.data.chats.push(ChatMsg{from_user:false,
    text:"API key Gemini belum diisi, Mr Wan. Isi di Settings Agent, atau perintah lokal: “tambah task …”, “to-do hari ini”, “minum”.".into()});
   self.save();self.agent_done=Some(Instant::now());return;}
  self.agent_typing=true;
  let key=self.data.settings.gemini_key.clone();
  let persona=self.persona().to_string();let address=self.data.settings.address.clone();
  let history:Vec<(bool,String)>=self.data.chats.iter().map(|c|(c.from_user,c.text.clone())).collect();
  self.spawn(move||Msg::Agent(services::gemini_chat(&key,&persona,&address,&history,&msg)));
 }
 fn apply_setting(&mut self,id:i32,frac:Option<f32>){
  if id==87{let fav=[1,18,36,55,56,67];let cur=fav.iter().position(|n|*n==self.data.settings.quran_surah).unwrap_or(2);
   let next=fav[(cur+1)%fav.len()];self.quran_set_surah(next);return}
  if id==88{self.data.settings.quran_qari=(self.data.settings.quran_qari+1)%6;self.save();
   if self.quran_playing||self.quran_paused{self.quran_play_current();}
   self.draw();return}
  let s=&mut self.data.settings;
  match id{
   100=>s.mode=0,101=>s.mode=1,102=>s.mode=2,
   110=>s.position=0,111=>s.position=1,112=>s.position=2,
   0=>if let Some(f)=frac{s.transparency=(f*30.0).clamp(0.0,30.0)},
   1=>if let Some(f)=frac{s.radius=12.0+f*28.0},
   2=>s.theme=(s.theme+1)%11,200..=210=>s.theme=id-200,3=>s.accent=(s.accent+1)%5,
   20=>s.time_format=(s.time_format+1)%4,
   21=>s.idle_left=(s.idle_left+1)%8,22=>s.idle_center=(s.idle_center+1)%8,23=>s.idle_right=(s.idle_right+1)%8,
   24=>if let Some(f)=frac{s.hover_delay_ms=(f*1000.0) as i32},
   25=>s.away_line=!s.away_line,26=>s.standby=!s.standby,
   41..=49=>{let i=(id-41) as usize;s.modules[i]=!s.modules[i];}
   50=>s.modules=[true;9],
   51=>s.modules=[true,true,false,false,true,true,false,false,true],
   60=>s.wave=!s.wave,61=>{s.lyrics=!s.lyrics;if s.lyrics{self.lyrics_key.clear();}},62=>s.hud_volume=!s.hud_volume,63=>s.media_controls=!s.media_controls,
   80=>{let cur=CITIES.iter().position(|c|*c==s.prayer_city).unwrap_or(0);
        s.prayer_city=CITIES[(cur+1)%CITIES.len()].into();
        self.prayer=None;self.weather=None;self.weather_asked=false;
        self.save();self.fetch_prayer();return}
   81=>s.prayer_method=if s.prayer_method=="Kemenag"{"Aladhan".into()}else{"Kemenag".into()},
   82=>s.adhan=!s.adhan,
   83=>s.remind_before_min=match s.remind_before_min{5=>10,10=>15,15=>30,_=>5},
   84=>s.verse=!s.verse,85=>s.qibla=!s.qibla,86=>s.hijri=!s.hijri,
   1000=>s.water_target_ml=match s.water_target_ml{1600=>2000,2000=>2400,2400=>3000,_=>1600},
   1001=>s.water_interval_min=match s.water_interval_min{30=>45,45=>60,60=>90,_=>30},
   1002=>s.bottle_ml=match s.bottle_ml{250=>500,500=>600,600=>1000,_=>250},
   1003=>{s.focus_min=match s.focus_min{15=>25,25=>45,45=>60,_=>15};
          if !self.pomo_running&&!self.pomo_break{self.pomo_left=s.focus_min*60;}}
   1004=>s.break_min=match s.break_min{5=>10,10=>15,_=>5},
   1005=>s.health_sound=!s.health_sound,
   120=>s.persona=1-s.persona,121=>s.agent_status_pill=!s.agent_status_pill,
   122=>{self.modal=1;self.modal_input=s.gemini_key.clone();self.focus=6;self.anchor=0;self.caret=self.modal_input.len();}
   123=>{self.data.chats.clear();self.toast("Ingatan chat dihapus.".into());}
   140=>{let next=!s.autostart;s.autostart=next;
         match backend::set_autostart(next){Ok(_)=>self.toast(if next{"Nomad jalan saat login.".into()}else{"Autostart mati.".into()}),
          Err(e)=>self.toast(format!("Autostart gagal: {e}"))}}
   141=>s.always_on_top=!s.always_on_top,142=>s.click_through_idle=!s.click_through_idle,
   143=>s.trim_memory=!s.trim_memory,
   146=>{backend::trim_memory();self.toast("Memory dibersihkan.".into());}
   160=>{self.modal=2;self.modal_input=s.address.clone();self.focus=6;self.anchor=0;self.caret=self.modal_input.len();}
   161=>s.greeting_lang=1-s.greeting_lang,162=>s.day_progress=!s.day_progress,
   163=>s.clipboard_copy=!s.clipboard_copy,164=>s.quota_rings=!s.quota_rings,
   166=>{self.save();std::process::exit(0);}
   _=>{}
  }
  self.save();
 }
 fn slider_to(&mut self,hit:Hit,x:f32){
  let frac=((x-hit.r.left)/(hit.r.right-hit.r.left)).clamp(0.0,1.0);
  match hit.action{
   101=>self.apply_setting(hit.arg,Some(frac)),
   120=>{let next=(frac*100.0) as u8;
     self.spawn(move||Msg::Volume(backend::set_volume(next).unwrap_or(backend::VolumeStatus{level:frac,percent:next,muted:false,available:true})));}
   121=>{let next=(frac*100.0) as u8;
     self.spawn(move||Msg::Brightness(backend::set_brightness(next).unwrap_or(backend::BrightnessStatus{percent:Some(next),available:true})));}
   25=>{if self.media.duration_sec>0.0{let pos=self.media.duration_sec*frac as f64;
      self.media.position_sec=pos;std::thread::spawn(move||{backend::media_seek(pos);});}}
   _=>{}
  }
  self.draw();
 }
 fn click(&mut self,x:f32,y:f32){
  if self.hidden{self.set_hidden(false);self.pinned=true;self.animate_to(1.0);return}
  if self.t<0.5{self.pinned=true;self.animate_to(1.0);return}
  let hit=self.hits.iter().rev().find(|h|x>=h.r.left&&x<=h.r.right&&y>=h.r.top&&y<=h.r.bottom).copied();
  let Some(hit)=hit else{self.focus=0;return};
  let(action,arg)=(hit.action,hit.arg);
  match action{
   0..=10=>{self.page=action as usize;self.focus=0;self.kick_anim();
     if self.page==1{self.fetch_weather();}
     if self.page==3{self.refresh_clip();}
     if self.page==6{self.quran_ensure();}
     if self.page==8&&self.stats.is_none(){self.tick();return}}
   20=>{let _=backend::media_prev();}
   21=>{let _=backend::media_play_pause();self.media.is_playing=!self.media.is_playing;}
   22=>{let _=backend::media_next();}
   23|24=>{let cur=self.volume.as_ref().map(|v|v.percent as i32).unwrap_or(50);
     let next=(cur+if action==24{5}else{-5}).clamp(0,100) as u8;
     self.spawn(move||Msg::Volume(backend::set_volume(next).unwrap_or(backend::VolumeStatus{level:next as f32/100.0,percent:next,muted:false,available:true})));}
   25=>{let frac=((x-hit.r.left)/(hit.r.right-hit.r.left)).clamp(0.0,1.0);
     if self.media.duration_sec>0.0{let pos=self.media.duration_sec*frac as f64;
      self.media.position_sec=pos;std::thread::spawn(move||{backend::media_seek(pos);});}}
   318=>{let i=arg as usize;if i<12{
     self.data.settings.quick_toggles[i]=!self.data.settings.quick_toggles[i];self.save();}}
   320=>self.set_hidden(true),
   319=>match arg{
    0=>{self.data.settings.keep_awake=!self.data.settings.keep_awake;
     let _=backend::toggle_keep_awake(self.data.settings.keep_awake);self.save();
     self.toast(if self.data.settings.keep_awake{"Layar tetap nyala.".into()}else{"Tetap nyala mati.".into()});}
    1=>{let _=backend::lock_workstation();}
    2=>{let _=backend::open_screen_clip();}
    3=>{let _=backend::open_windows_settings();}
    4=>self.spawn(||Msg::Volume(backend::toggle_mute().unwrap_or_else(|_|backend::get_volume()))),
    5=>backend::shell_open("ms-settings:network-wifi"),
    6=>backend::shell_open("ms-settings:quiethours"),
    7=>{let cur=self.brightness.as_ref().and_then(|b|b.percent).unwrap_or(50);
     let next=if cur>=90{40}else{100};
     self.spawn(move||Msg::Brightness(backend::set_brightness(next)
      .unwrap_or(backend::BrightnessStatus{percent:Some(next),available:true})));}
    8=>{self.pomo_running=!self.pomo_running;
     self.toast(if self.pomo_running{"Pomodoro jalan, Mr Wan.".into()}else{"Pomodoro jeda.".into()});}
    9=>{self.data.water_ml+=250;self.save();
     self.toast(format!("Air dicatat, total {} mL.",self.data.water_ml));}
    10=>{self.quran_ensure();self.quran_toggle();}
    11=>backend::shell_open("explorer.exe"),
    _=>{}}
   35=>{self.weather_try=None;self.weather_err.clear();self.fetch_weather();}
   40=>self.todo_filter=arg as usize,
   41=>self.submit_input(),
   42=>{let i=arg as usize;if i<self.data.tasks.len(){self.data.tasks[i].done=!self.data.tasks[i].done;self.save();}}
   43=>{let i=arg as usize;if i<self.data.tasks.len(){self.data.tasks.remove(i);self.save();}}
   44=>{self.data.tasks.retain(|t|!t.done);self.save();}
   50=>{self.data.notes.insert(0,Note{title:String::new(),body:String::new()});
     self.note_idx=0;self.focus=3;self.caret=0;self.anchor=0;self.input_scroll=(0.0,0.0);
     self.save();self.activate();}
   51=>{self.note_idx=arg as usize;self.focus=3;
     let len=self.data.notes.get(self.note_idx).map(|n|n.body.len()).unwrap_or(0);
     self.caret=len;self.anchor=len;self.input_scroll=(0.0,0.0);self.activate();}
   52=>{if self.note_idx<self.data.notes.len(){self.data.notes.remove(self.note_idx);
     self.note_idx=0;self.caret=0;self.anchor=0;self.save();self.toast("Catatan dihapus".into());}}
   57=>{let i=arg as usize;if i<self.data.notes.len(){self.data.notes.remove(i);
     if self.note_idx>=self.data.notes.len(){self.note_idx=0;}
     self.caret=0;self.anchor=0;self.save();self.toast("Catatan dihapus".into());}}
   53=>{self.note_format(arg);}
   54=>{if self.note_idx<self.data.notes.len(){
     let title=self.data.notes[self.note_idx].title.clone();
     self.data.tasks.push(Task{title:if title.is_empty(){"Dari catatan".into()}else{title},done:false,priority:1,deadline:String::new()});
     self.save();self.toast("Catatan jadi task.".into());}}
   55=>{if self.note_idx<self.data.notes.len(){
     let body=self.data.notes[self.note_idx].body.clone();
     if body.is_empty(){self.toast("Catatan masih kosong cuy!".into());}
     else if clip_set(self.hwnd,&body){self.push_clip(&body);
      self.toast("Catatan kesalin, Mr Wan.".into());}
     else{self.toast("Gagal menyalin catatan".into());}}}
   56=>{let i=arg as usize;if i<self.clip_hist.len(){
     let t=self.clip_hist[i].clone();
     if clip_set(self.hwnd,&t){self.toast("Kesalin lagi, Mr Wan.".into());}}}
   60=>self.spawn(||Msg::Shelf(backend::pick_files().unwrap_or_default())),
   61=>{let i=arg as usize;if i<self.data.shelf.len(){let _=backend::open_path(self.data.shelf[i].path.clone());}}
   62=>{let i=arg as usize;if i<self.data.shelf.len(){self.data.shelf.remove(i);self.save();}}
   63=>{self.data.shelf.clear();self.save();}
   70=>{self.data.water_ml=(self.data.water_ml+arg).max(0);self.save();}
   71=>self.pomo_running=!self.pomo_running,
   72=>{self.pomo_running=false;self.pomo_break=false;self.pomo_left=self.data.settings.focus_min*60;}
   80=>{let chips=["Pecah task landing page","To-do hari ini","Buat checklist meeting"];
     self.agent_send(chips[arg.clamp(0,2) as usize].into());}
   81=>{let msg=self.chat_input.clone();self.chat_input.clear();self.agent_send(msg);}
   82=>{self.data.chats.clear();self.save();self.toast("Ingatan chat dihapus.".into());}
   83=>{self.modal=1;self.modal_input=self.data.settings.gemini_key.clone();self.focus=6;self.anchor=0;self.caret=self.modal_input.len();self.activate();}
   90=>self.stab=arg as usize,
   100=>self.apply_setting(arg,None),
   101=>{let frac=((x-hit.r.left)/(hit.r.right-hit.r.left)).clamp(0.0,1.0);self.apply_setting(arg,Some(frac));}
   110=>{if self.modal==1{self.data.settings.gemini_key=self.modal_input.trim().to_string();}
     else if self.modal==2{self.data.settings.address=self.modal_input.trim().to_string();}
     self.modal=0;self.focus=0;self.save();self.toast("Tersimpan.".into());}
   111=>{self.modal=0;self.focus=0;}
   120=>{let frac=((x-hit.r.left)/(hit.r.right-hit.r.left)).clamp(0.0,1.0);
     let next=(frac*100.0) as u8;
     self.spawn(move||Msg::Volume(backend::set_volume(next).unwrap_or(backend::VolumeStatus{level:frac,percent:next,muted:false,available:true})));}
   121=>{let frac=((x-hit.r.left)/(hit.r.right-hit.r.left)).clamp(0.0,1.0);
     let next=(frac*100.0) as u8;
     self.spawn(move||Msg::Brightness(backend::set_brightness(next).unwrap_or(backend::BrightnessStatus{percent:Some(next),available:true})));}
   145=>{self.toast("Mengecek update…".into());
     self.spawn(||Msg::Toast(match services::check_update(env!("CARGO_PKG_VERSION")){
      Ok(Some(u))=>{let v=u.version.clone();match services::download_and_install(&u){
        Ok(())=>format!("Update v{v} dipasang, Nomad mulai ulang…"),Err(e)=>e}}
      Ok(None)=>"Sudah versi terbaru, Mr Wan.".into(),Err(e)=>e}));}
   302=>self.quran_toggle(),
   303=>{let i=self.quran_idx as i32-1;self.quran_goto(i,false);}
   304=>{let i=self.quran_idx as i32+1;self.quran_goto(i,false);}
   305=>{self.quran_stop();self.toast("Murottal berhenti.".into());}
   306=>{let n=self.data.settings.quran_surah-1;self.quran_set_surah(if n<1{114}else{n});}
   307=>{let n=self.data.settings.quran_surah+1;self.quran_set_surah(if n>114{1}else{n});}
   308=>self.apply_setting(88,None),
   309=>{self.quran_picker=!self.quran_picker;if self.quran_picker{self.quran_ensure();
     self.picker_page=((self.data.settings.quran_surah-1)/18).max(0) as usize;}}
   310=>self.quran_set_surah(arg),
   311=>self.picker_page=self.picker_page.saturating_sub(1),
   312=>self.picker_page+=1,
   313=>self.quran_set_surah(arg),
   315=>{self.page=6;self.quran_ensure();self.kick_anim();}
   317=>self.quran_goto(arg,false),
   316=>{self.quran_err.clear();self.quran_loading=false;self.quran_ensure();}
   200=>{self.focus=arg;self.activate();
     // klik = caret di titik klik; klik dua kali = pilih kata
     let now_i=Instant::now();
     let dbl=self.last_click.map(|(t,lx,ly,lf)|lf==arg
      &&now_i.duration_since(t).as_millis()<400&&(x-lx).abs()<6.0&&(y-ly).abs()<6.0)
      .unwrap_or(false);
     self.last_click=Some((now_i,x,y,arg));
     if let Some(pos)=self.caret_from_point(arg,x,y){
      if dbl{self.select_word_at(pos);}else{self.caret=pos;self.anchor=pos;}}}
   _=>{}
  }
  self.draw();
 }
 fn activate(&self){unsafe{
  let _=SetForegroundWindow(self.hwnd);let _=SetFocus(self.hwnd);
 }}
 fn submit_input(&mut self){
  match self.focus{
   1=>{let title=self.task_input.trim().to_string();
     if !title.is_empty(){self.data.tasks.push(Task{title,done:false,priority:1,deadline:String::new()});
      self.task_input.clear();self.save();}}
   4=>{let msg=self.chat_input.clone();self.chat_input.clear();self.agent_send(msg);}
   6=>self.click(0.0,0.0), // modal enter ditangani key handler
   _=>{}
  }
 }
 fn field_text(&self)->Option<String>{
  match self.focus{
   1=>Some(self.task_input.clone()),4=>Some(self.chat_input.clone()),
   5=>Some(self.search_input.clone()),6=>Some(self.modal_input.clone()),
   2=>self.data.notes.get(self.note_idx).map(|n|n.title.clone()),
   3=>Some(self.data.notes.get(self.note_idx).map(|n|n.body.clone()).unwrap_or_default()),
   _=>None}}
 fn set_field(&mut self,text:String){
  match self.focus{
   1=>self.task_input=text,4=>self.chat_input=text,
   5=>self.search_input=text,6=>self.modal_input=text,
   2=>{if self.note_idx<self.data.notes.len(){
     self.data.notes[self.note_idx].title=text;self.save();}}
   3=>{if self.data.notes.is_empty(){
      self.data.notes.insert(0,Note{title:String::new(),body:String::new()});self.note_idx=0;}
     if self.note_idx>=self.data.notes.len(){self.note_idx=0;}
     self.data.notes[self.note_idx].body=text;
     self.note_derive_title();self.save();}
   _=>{}}}
 fn note_derive_title(&mut self){
  // Judul dari baris pertama ala Tauri saveCurrentNote.
  if self.note_idx>=self.data.notes.len(){return}
  let body=self.data.notes[self.note_idx].body.clone();
  let first=body.trim().lines().next().unwrap_or("")
   .trim_start_matches(|c|matches!(c,'#'|' '|'-'|'*'|'•')).trim();
  self.data.notes[self.note_idx].title=if first.is_empty(){
   "Catatan Tanpa Judul".into()}else{first.chars().take(28).collect()};}
 fn clamp_caret(&mut self,text:&str){
  let fix=|mut i:usize|{i=i.min(text.len());
   while i>0&&!text.is_char_boundary(i){i-=1} i};
  self.caret=fix(self.caret);self.anchor=fix(self.anchor);}
 fn sel_range(&self)->(usize,usize){(self.anchor.min(self.caret),self.anchor.max(self.caret))}
 fn push_undo(&mut self){
  if let Some(text)=self.field_text(){
   let key=(self.focus,self.note_idx as i32,text,self.caret,self.anchor);
   if self.undo.last()!=Some(&key){self.undo.push(key);}
   if self.undo.len()>200{self.undo.remove(0);}
   self.redo.clear();}}
 fn edit_insert(&mut self,ins:&str){
  let Some(mut text)=self.field_text() else{return};
  self.clamp_caret(&text);
  let ins=if self.focus==3{ins.replace("\r\n","\n").replace('\r',"\n")}
   else{ins.replace(['\r','\n']," ")};
  if ins.is_empty(){return}
  // coalesce ketikan beruntun biar undo per kata/run, bukan per huruf
  let typing=ins.chars().count()==1&&!ins.chars().next().unwrap().is_whitespace();
  let coalesce=typing&&self.last_type.map(|t|t.elapsed().as_millis()<2000).unwrap_or(false)
   &&self.anchor==self.caret;
  if !coalesce{self.push_undo();}
  self.last_type=if typing{Some(Instant::now())}else{None};
  let (s0,s1)=self.sel_range();
  text.replace_range(s0..s1,&ins);
  self.caret=s0+ins.len();self.anchor=self.caret;
  self.set_field(text);self.draw();}
 fn edit_delete(&mut self,back:bool,word:bool){
  let Some(mut text)=self.field_text() else{return};
  self.clamp_caret(&text);
  let (s0,s1)=self.sel_range();
  let (d0,d1)=if s1>s0{(s0,s1)}
   else if back&&(word){(word_left(&text,self.caret),self.caret)}
   else if back{(prev_char(&text,self.caret),self.caret)}
   else if word{(self.caret,word_right(&text,self.caret))}
   else{(self.caret,next_char(&text,self.caret))};
  if d0==d1{return}
  self.push_undo();self.last_type=None;
  text.replace_range(d0..d1,"");
  self.caret=d0;self.anchor=d0;
  self.set_field(text);self.draw();}
 fn move_caret(&mut self,to:usize,extend:bool){
  if let Some(text)=self.field_text(){
   self.clamp_caret(&text);
   self.caret=to.min(text.len());
   while self.caret>0&&!text.is_char_boundary(self.caret){self.caret-=1}
   if !extend{self.anchor=self.caret;}
   self.last_type=None;self.draw();}}
 fn copy_selection(&mut self,cut:bool){
  let Some(text)=self.field_text() else{return};
  self.clamp_caret(&text);
  let (s0,s1)=self.sel_range();
  if s1<=s0{return}
  let sel=text[s0..s1].to_string();
  if clip_set(self.hwnd,&sel){self.push_clip(&sel);}
  if cut{self.edit_delete(true,false);}else{self.draw();}}
 fn paste_clip(&mut self){
  if let Some(t)=clip_get(){if !t.is_empty(){self.edit_insert(&t);}}}
 fn undo_redo(&mut self,redo:bool){
  let key=(self.focus,self.note_idx as i32);
  let stack=if redo{&mut self.redo}else{&mut self.undo};
  // hanya entri field+catatan yang sama; entri lain dibuang dari atas
  while let Some(top)=stack.last(){
   if (top.0,top.1)==key{break} stack.pop();}
  let Some((_,_,text,caret,anchor))=(if redo{self.redo.pop()}else{self.undo.pop()})
   else{return};
  if let Some(cur)=self.field_text(){
   let entry=(self.focus,self.note_idx as i32,cur,self.caret,self.anchor);
   if redo{self.undo.push(entry);}else{self.redo.push(entry);}}
  self.caret=caret;self.anchor=anchor;self.last_type=None;
  self.set_field(text);self.draw();}
 fn push_clip(&mut self,text:&str){
  if !self.data.settings.clipboard_copy{return}
  let t=text.trim().to_string();if t.is_empty(){return}
  self.clip_hist.retain(|x|x!=&t);
  self.clip_hist.insert(0,t);self.clip_hist.truncate(3);}
 fn refresh_clip(&mut self){
  if !self.data.settings.clipboard_copy{self.clip_hist.clear();return}
  if let Some(t)=clip_get(){self.push_clip(&t);}}
 fn note_format(&mut self,arg:i32){
  if self.data.notes.is_empty(){
   self.data.notes.insert(0,Note{title:String::new(),body:String::new()});self.note_idx=0;}
  self.focus=3;self.activate();
  let text=self.field_text().unwrap_or_default();self.clamp_caret(&text);
  match arg{
   0=>{ // Bold: bungkus seleksi, atau sisip **tebal** terseleksi
    let (s0,s1)=self.sel_range();
    if s1>s0{let sel=text[s0..s1].to_string();
     self.edit_insert(&format!("**{sel}**"));
     self.anchor=s0+2;self.caret=s0+2+sel.len();self.draw();}
    else{self.edit_insert("**tebal**");
     self.anchor=self.caret-7;self.draw();}}
   1=>self.edit_insert("\n• "),
   2=>self.edit_insert("\n- [ ] "),
   _=>{let n=now();
    self.edit_insert(&format!(" [{:02}/{:02}/{} {:02}:{:02}] ",
     n.d,n.mo,n.y,n.h,n.mi));}}}
 fn caret_from_point(&self,focus_id:i32,x:f32,y:f32)->Option<usize>{
  let r=self.input_rects.iter().find(|(id,_)|*id==focus_id).map(|(_,r)|*r)?;
  let text=match focus_id{
   1=>self.task_input.clone(),4=>self.chat_input.clone(),
   5=>self.search_input.clone(),
   6=>if self.modal==1{"•".repeat(self.modal_input.chars().count())}
      else{self.modal_input.clone()},
   2=>self.data.notes.get(self.note_idx).map(|n|n.title.clone()).unwrap_or_default(),
   3=>self.data.notes.get(self.note_idx).map(|n|n.body.clone()).unwrap_or_default(),
   _=>return None};
  if text.is_empty(){return Some(0)}
  let multi=focus_id==3;
  let inner=rect(r.left+10.0,r.top+if multi{8.0}else{0.0},r.right-8.0,r.bottom-if multi{6.0}else{0.0});
  let fmt=if multi{&self.f12w}else{&self.f12};
  let wide:Vec<u16>=text.encode_utf16().collect();
  let layout=unsafe{self.dw.CreateTextLayout(&wide,fmt,
   if multi{inner.right-inner.left}else{100000.0},
   if multi{100000.0}else{inner.bottom-inner.top})}.ok()?;
  let (sx,sy)=if self.focus==focus_id{self.input_scroll}else{(0.0,0.0)};
  let mut trailing=BOOL(0);let mut inside=BOOL(0);
  let mut m=DWRITE_HIT_TEST_METRICS::default();
  unsafe{layout.HitTestPoint(x-inner.left+sx,y-inner.top+sy,
   &mut trailing,&mut inside,&mut m).ok()?;}
  let pos=m.textPosition+if trailing.as_bool(){m.length}else{0};
  if focus_id==6&&self.modal==1{
   // bullet 1 char per char asli: pos = indeks char
   let byte=self.modal_input.char_indices().nth(pos as usize)
    .map(|(i,_)|i).unwrap_or(self.modal_input.len());
   Some(byte)
  }else{Some(byte_at_u16(&text,pos))}}
 fn select_word_at(&mut self,pos:usize){
  let Some(text)=self.field_text() else{return};
  if text.is_empty(){self.caret=0;self.anchor=0;return}
  let pos=pos.min(text.len());
  let mut s0=pos;let mut s1=pos;
  while s0>0{let p=prev_char(&text,s0);
   if !is_word(text[p..s0].chars().next().unwrap()){break} s0=p;}
  while s1<text.len(){
   if !is_word(text[s1..].chars().next().unwrap()){break} s1=next_char(&text,s1);}
  if s0==s1{s1=next_char(&text,s0);}
  self.anchor=s0;self.caret=s1;}
 fn key_down(&mut self,vk:u32){
  // Semua shortcut teks standar di semua input (task/chat/search/modal/note).
  if self.focus==0{return} self.input_scroll_manual=false;
  let key=|v:VIRTUAL_KEY|unsafe{GetKeyState(v.0 as i32)}<0;
  let ctrl=key(VK_CONTROL);let shift=key(VK_SHIFT);
  let Some(text)=self.field_text() else{return};
  self.clamp_caret(&text);
  let multi=self.focus==3;
  match VIRTUAL_KEY(vk as u16){
   VK_A if ctrl=>{self.anchor=0;self.caret=text.len();self.draw();}
   VK_C if ctrl=>self.copy_selection(false),
   VK_X if ctrl=>self.copy_selection(true),
   VK_V if ctrl=>self.paste_clip(),
   VK_Z if ctrl&&shift=>self.undo_redo(true),
   VK_Z if ctrl=>self.undo_redo(false),
   VK_Y if ctrl=>self.undo_redo(true),
   VK_B if ctrl&&multi=>self.note_format(0),
   VK_S if ctrl=>{self.save();self.toast("Tersimpan otomatis ●".into());self.draw();}
   VK_INSERT if ctrl=>self.copy_selection(false),
   VK_INSERT if shift=>self.paste_clip(),
   VK_DELETE if shift=>self.copy_selection(true),
   VK_BACK=>self.edit_delete(true,ctrl),
   VK_DELETE=>self.edit_delete(false,ctrl),
   VK_LEFT=>{
    let to=if ctrl{word_left(&text,self.caret)}
     else if !shift&&self.anchor!=self.caret{self.sel_range().0}
     else{prev_char(&text,self.caret)};
    self.move_caret(to,shift);}
   VK_RIGHT=>{
    let to=if ctrl{word_right(&text,self.caret)}
     else if !shift&&self.anchor!=self.caret{self.sel_range().1}
     else{next_char(&text,self.caret)};
    self.move_caret(to,shift);}
   VK_HOME=>{
    let to=if ctrl||!multi{0}else{line_start(&text,self.caret)};
    self.move_caret(to,shift);}
   VK_END=>{
    let to=if ctrl||!multi{text.len()}else{line_end(&text,self.caret)};
    self.move_caret(to,shift);}
   VK_UP|VK_DOWN if multi=>{
    // pindah baris visual via layout (wrap ikut), kolom dipertahankan
    let dir=if vk==VK_UP.0 as u32{-1.0f32}else{1.0};
    if let Some(r)=self.input_rects.iter().find(|(id,_)|*id==3).map(|(_,r)|*r){
     let inner_w=(r.right-8.0)-(r.left+10.0);
     let wide:Vec<u16>=text.encode_utf16().collect();
     if let Ok(layout)=(unsafe{self.dw.CreateTextLayout(&wide,&self.f12w,inner_w,100000.0)}){
      let mut m=DWRITE_HIT_TEST_METRICS::default();
      let (mut cx,mut cy)=(0.0f32,0.0f32);
      unsafe{let _=layout.HitTestTextPosition(u16_len(&text,self.caret),false,&mut cx,&mut cy,&mut m);}
      let mut trailing=BOOL(0);let mut inside=BOOL(0);
      let mut m2=DWRITE_HIT_TEST_METRICS::default();
      let ty=cy+m.height/2.0+dir*m.height.max(14.0);
      if unsafe{layout.HitTestPoint(cx,ty,&mut trailing,&mut inside,&mut m2)}.is_ok(){
       let pos=m2.textPosition+if trailing.as_bool(){m2.length}else{0};
       self.move_caret(byte_at_u16(&text,pos),shift);return;}}}
    // fallback baris logis
    let ls=line_start(&text,self.caret);
    let col=text[ls..self.caret].chars().count();
    let target=if dir<0.0{
      if ls==0{0}else{let pls=line_start(&text,ls-1);
       let line=&text[pls..ls-1];
       pls+line.char_indices().nth(col).map(|(i,_)|i).unwrap_or(line.len())}}
     else{let le=line_end(&text,self.caret);
      if le>=text.len(){text.len()}else{let nls=le+1;
       let line=&text[nls..line_end(&text,nls)];
       nls+line.char_indices().nth(col).map(|(i,_)|i).unwrap_or(line.len())}};
    self.move_caret(target,shift);}
   VK_PRIOR|VK_NEXT if multi=>{
    for _ in 0..8{self.key_down(if vk==VK_PRIOR.0 as u32{VK_UP.0 as u32}else{VK_DOWN.0 as u32});}}
   VK_TAB=>{
    // pindah field berikutnya di halaman yang sama
    let order:&[i32]=match self.page{2=>&[1],3=>&[5,3],9=>&[4],_=>&[self.focus]};
    if let Some(i)=order.iter().position(|f|*f==self.focus){
     let n=order.len();
     let next=order[(i+if shift{n-1}else{1})%n];
     self.focus=next;
     let len=self.field_text().map(|t|t.len()).unwrap_or(0);
     self.caret=len;self.anchor=len;self.input_scroll=(0.0,0.0);
     self.activate();self.draw();}}
   VK_ESCAPE=>{self.modal=0;self.focus=0;self.draw();}
   _=>{}}
 }
 fn key_char(&mut self,c:char){self.input_scroll_manual=false;
  if c=='\r'||c=='\n'{
   if self.focus==6{
    if self.modal==1{self.data.settings.gemini_key=self.modal_input.trim().to_string();}
    else if self.modal==2{self.data.settings.address=self.modal_input.trim().to_string();}
    self.modal=0;self.focus=0;self.save();self.toast("Tersimpan.".into());self.draw();
   }else if self.focus==3{self.edit_insert("\n");}
   else{self.submit_input();self.caret=0;self.anchor=0;self.draw();}
   return;}
  // Backspace/Tab/Escape/shortcut ditangani key_down (WM_KEYDOWN)
  if c.is_control(){return}
  if self.focus!=0{self.edit_insert(&c.to_string());}
 }
 fn tray_icon(&self,add:bool){unsafe{
  let hinst=GetModuleHandleW(None).unwrap_or_default();
  let icon=LoadIconW(hinst,PCWSTR(1 as *const u16)).unwrap_or_default();
  let mut data=NOTIFYICONDATAW{cbSize:std::mem::size_of::<NOTIFYICONDATAW>() as u32,hWnd:self.hwnd,uID:TRAY_ID,
   uFlags:NIF_MESSAGE|NIF_ICON|NIF_TIP,uCallbackMessage:WM_TRAY,hIcon:icon,..Default::default()};
  for(i,c) in "NOMAD".encode_utf16().enumerate(){data.szTip[i]=c;}
  if !Shell_NotifyIconW(if add{NIM_ADD}else{NIM_DELETE},&data).as_bool()&&add{log("tray NIM_ADD gagal");}
 }}
 fn show_menu(&mut self){unsafe{
  let menu=CreatePopupMenu().expect("menu");
  let _=AppendMenuW(menu,MF_STRING,CMD_OPEN,w!("Buka"));
  let _=AppendMenuW(menu,MF_STRING,CMD_HIDE,if self.hidden{w!("Tampilkan pill")}else{w!("Sembunyikan pill")});
  let _=AppendMenuW(menu,MF_SEPARATOR,0,PCWSTR::null());
  let _=AppendMenuW(menu,MF_STRING,CMD_QUIT,w!("Keluar"));
  let mut cursor=POINT::default();let _=GetCursorPos(&mut cursor);
  let _=SetForegroundWindow(self.hwnd);
  let cmd=TrackPopupMenu(menu,TPM_RIGHTBUTTON|TPM_RETURNCMD,cursor.x,cursor.y,0,self.hwnd,None);
  let _=DestroyMenu(menu);
  match cmd.0 as usize{CMD_OPEN=>{self.set_hidden(false);self.pinned=true;self.animate_to(1.0);}
   CMD_HIDE=>{let on=!self.hidden;self.set_hidden(on);if !on{self.pinned=true;self.animate_to(1.0);}}
   CMD_QUIT=>{self.save();let _=DestroyWindow(self.hwnd);} _=>{}}
 }}
}
unsafe fn state_from(hwnd:HWND)->Option<&'static mut State>{
 let ptr=GetWindowLongPtrW(hwnd,GWLP_USERDATA) as *mut State;
 if ptr.is_null(){None}else{Some(&mut *ptr)}
}
unsafe extern "system" fn wndproc(hwnd:HWND,msg:u32,wparam:WPARAM,lparam:LPARAM)->LRESULT{
 if let Some(st)=state_from(hwnd){
  if msg==st.taskbar_created&&st.taskbar_created!=0{st.tray_icon(true);return LRESULT(0)}
  match msg{
   m if m==WM_SHOW=>{st.refresh_monitor();let _=ShowWindow(hwnd,SW_SHOWNOACTIVATE);
     st.tray_icon(true);st.set_hidden(false);st.pinned=true;st.animate_to(1.0);return LRESULT(0)}
   m if m==WM_ASYNC=>{st.drain_async();return LRESULT(0)}
   WM_PAINT=>{st.draw();let _=ValidateRect(hwnd,None);return LRESULT(0)}
   WM_DISPLAYCHANGE=>{st.refresh_monitor();st.draw();return LRESULT(0)}
   WM_LBUTTONDOWN=>{
    let x=(lparam.0&0xffff) as i16 as f32/st.scale;
    let y=((lparam.0>>16)&0xffff) as i16 as f32/st.scale;
    if st.t>=0.5{
     if let Some(hit)=st.hits.iter().rev().find(|h|matches!(h.action,25|101|120|121)&&x>=h.r.left&&x<=h.r.right&&y>=h.r.top&&y<=h.r.bottom).copied(){
      st.drag=Some(hit);st.slider_to(hit,x);}
     else if let Some(hit)=st.hits.iter().rev().find(|h|h.action==200&&x>=h.r.left&&x<=h.r.right&&y>=h.r.top&&y<=h.r.bottom).copied(){
      // mulai drag seleksi teks (klik biasa tetap lewat WM_LBUTTONUP)
      st.focus=hit.arg;st.activate();
      if let Some(pos)=st.caret_from_point(hit.arg,x,y){
       st.caret=pos;st.anchor=pos;st.sel_drag=true;st.draw();}}}
    return LRESULT(0)}
   WM_MOUSEMOVE=>{
    if st.sel_drag{
     let x=(lparam.0&0xffff) as i16 as f32/st.scale;
     let y=((lparam.0>>16)&0xffff) as i16 as f32/st.scale;
     if let Some(pos)=st.caret_from_point(st.focus,x,y){
      if pos!=st.caret{st.caret=pos;st.draw();}}
     return LRESULT(0)}
    if let Some(hit)=st.drag{
     let x=(lparam.0&0xffff) as i16 as f32/st.scale;
     st.slider_to(hit,x);return LRESULT(0)}
    if st.hidden&&st.hide_t>0.4{
     // hover garis tipis: pill muncul lagi, lalu expand ikut hover delay
     st.set_hidden(false);st.inside=true;
     let mut tme=TRACKMOUSEEVENT{cbSize:std::mem::size_of::<TRACKMOUSEEVENT>() as u32,dwFlags:TME_LEAVE,hwndTrack:hwnd,dwHoverTime:0};
     let _=TrackMouseEvent(&mut tme);let _=KillTimer(hwnd,TIMER_COLLAPSE);
     let delay=st.data.settings.hover_delay_ms.clamp(0,1000) as u32;
     if delay==0{st.animate_to(1.0);}else{SetTimer(hwnd,TIMER_HOVER,delay,None);}
     return LRESULT(0)}
    if !st.inside{st.inside=true;
     let mut tme=TRACKMOUSEEVENT{cbSize:std::mem::size_of::<TRACKMOUSEEVENT>() as u32,dwFlags:TME_LEAVE,hwndTrack:hwnd,dwHoverTime:0};
     let _=TrackMouseEvent(&mut tme);let _=KillTimer(hwnd,TIMER_COLLAPSE);
     if st.t_to<1.0{let delay=st.data.settings.hover_delay_ms.clamp(0,1000) as u32;
      if delay==0{st.animate_to(1.0);}else{SetTimer(hwnd,TIMER_HOVER,delay,None);}}}
    return LRESULT(0)}
   WM_MOUSELEAVE=>{if std::env::var("NOMAD_SHOT_BMP").is_ok(){return LRESULT(0)} // mode screenshot: tahan expanded
    st.inside=false;st.pinned=false;
    let _=KillTimer(hwnd,TIMER_HOVER);
    if st.modal==0&&st.focus==0{SetTimer(hwnd,TIMER_COLLAPSE,1200,None);}
    return LRESULT(0)}
   WM_LBUTTONUP=>{
    if st.sel_drag{st.sel_drag=false;
     if st.anchor!=st.caret{return LRESULT(0)} // seleksi jadi, jangan reset klik
    }
    if st.drag.take().is_some(){return LRESULT(0)}
    let x=(lparam.0&0xffff) as i16 as f32/st.scale;
    let y=((lparam.0>>16)&0xffff) as i16 as f32/st.scale;
    st.click(x,y);return LRESULT(0)}
   WM_RBUTTONUP=>{st.show_menu();return LRESULT(0)}
   WM_MOUSEWHEEL=>{
    // Scroll TIDAK ganti halaman (Mr Wan 2026-12-09). Wheel hanya buat
    // konten yang memang scroll: editor Note, list ToDo/Note/Shelf,
    // riwayat chat Agent, picker surah / ayat Qur'an saat tidak main.
    if st.t>0.5&&st.modal==0{
     let delta=((wparam.0>>16)&0xffff) as i16 as i32;
     let lines=(delta.abs()/120).max(1);
     let dir=if delta>0{-1}else{1}; // wheel ke bawah = konten turun
     let mut cursor=POINT::default();let _=GetCursorPos(&mut cursor);
     let cx=(cursor.x-st.mon.left) as f32/st.scale;
     let mut changed=true;
     match st.page{
      3 if cx>200.0=>{ // editor Note
       st.input_scroll_manual=true;
       st.input_scroll.1=(st.input_scroll.1+dir as f32*lines as f32*45.0).max(0.0);}
      3=>{st.list_scroll[1]=(st.list_scroll[1]+dir*lines).clamp(0,(st.data.notes.len() as i32-1).max(0));}
      2=>{st.list_scroll[0]=(st.list_scroll[0]+dir*lines).clamp(0,(st.data.tasks.len() as i32-4).max(0));}
      4=>{st.list_scroll[2]=(st.list_scroll[2]+dir*lines).clamp(0,(st.data.shelf.len() as i32-4).max(0));}
      9=>{st.list_scroll[3]=(st.list_scroll[3]-dir*lines).clamp(0,(st.data.chats.len() as i32-4).max(0));}
      6 if st.quran_picker=>{
       let pages=((st.quran_list.len()+17)/18).max(1) as i32;
       st.picker_page=(st.picker_page as i32+dir*lines).clamp(0,pages-1) as usize;}
      6 if !st.quran_playing&&!st.quran_paused=>{
       if let Some(q)=&st.quran{
        st.quran_idx=(st.quran_idx as i32+dir*lines).clamp(0,(q.ayat.len() as i32-1).max(0)) as usize;}}
      _=>{changed=false;}
     }
     if changed{st.draw();}}
    return LRESULT(0)}
   WM_KEYDOWN|WM_SYSKEYDOWN=>{st.key_down(wparam.0 as u32);return LRESULT(0)}
   WM_CHAR=>{if let Some(c)=char::from_u32(wparam.0 as u32){st.key_char(c);}return LRESULT(0)}
   WM_DROPFILES=>{
    let hdrop=HDROP(lparam.0);
    let count=DragQueryFileW(hdrop,0xFFFFFFFF,None);
    for i in 0..count{
     let len=DragQueryFileW(hdrop,i,None);
     let mut buf=vec![0u16;(len+1) as usize];
     DragQueryFileW(hdrop,i,Some(&mut buf));
     let path=String::from_utf16_lossy(&buf[..len as usize]);
     let name=std::path::Path::new(&path).file_name().map(|n|n.to_string_lossy().to_string()).unwrap_or_else(||path.clone());
     let size=std::fs::metadata(&path).map(|m|m.len()).unwrap_or(0);
     if !st.data.shelf.iter().any(|x|x.path==path){st.data.shelf.push(ShelfItem{path,name,size});}}
    DragFinish(hdrop);st.page=4;st.save();st.draw();return LRESULT(0)}
   WM_TIMER=>{match wparam.0{
     TIMER_ANIM=>st.anim_tick(),
     TIMER_HOVER=>{let _=KillTimer(hwnd,TIMER_HOVER);if st.inside{st.animate_to(1.0);}}
     TIMER_COLLAPSE=>{let _=KillTimer(hwnd,TIMER_COLLAPSE);
       if !st.inside&&!st.pinned&&st.modal==0&&st.focus==0{st.animate_to(0.0);}}
     TIMER_CLOCK=>{st.draw();arm_clock(hwnd);}
     TIMER_TICK=>st.tick(),
     TIMER_QURAN=>st.quran_poll(),
     _=>{}}
    return LRESULT(0)}
   WM_DPICHANGED=>{st.scale=(wparam.0&0xffff) as f32/96.0;st.refresh_monitor();st.draw();return LRESULT(0)}
   m if m==WM_TRAY=>{match (lparam.0&0xffff) as u32{
     WM_LBUTTONUP=>{
      let now=Instant::now();
      let double=st.last_tray.map(|t|now.duration_since(t).as_millis()<400).unwrap_or(false);
      st.last_tray=Some(now);
      if !double{
       if st.pinned&&st.t_to>0.5{st.pinned=false;st.animate_to(0.0);}
       else{st.pinned=true;let _=KillTimer(hwnd,TIMER_COLLAPSE);st.animate_to(1.0);}}}
     WM_RBUTTONUP=>st.show_menu(),_=>{}}
    return LRESULT(0)}
   WM_DESTROY=>{st.tray_icon(false);PostQuitMessage(0);return LRESULT(0)}
   _=>{}
  }
 }
 DefWindowProcW(hwnd,msg,wparam,lparam)
}
fn arm_clock(hwnd:HWND){
 let n=unsafe{GetLocalTime()};
 let ms=(60-n.wSecond as u32)*1000-n.wMilliseconds as u32+60;
 unsafe{SetTimer(hwnd,TIMER_CLOCK,ms,None);}
}
fn make_format(dw:&IDWriteFactory,size:f32,weight:DWRITE_FONT_WEIGHT,align:DWRITE_TEXT_ALIGNMENT)->IDWriteTextFormat{
 make_format_wrap(dw,size,weight,align,false)
}
fn make_format_wrap(dw:&IDWriteFactory,size:f32,weight:DWRITE_FONT_WEIGHT,align:DWRITE_TEXT_ALIGNMENT,wrap:bool)->IDWriteTextFormat{unsafe{
 let fmt=dw.CreateTextFormat(w!("Segoe UI"),None,weight,DWRITE_FONT_STYLE_NORMAL,DWRITE_FONT_STRETCH_NORMAL,size,w!("id-ID")).expect("format");
 let _=fmt.SetTextAlignment(align);
 if wrap{let _=fmt.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_NEAR);
  let _=fmt.SetWordWrapping(DWRITE_WORD_WRAPPING_WRAP);}
 else{let _=fmt.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER);
  let _=fmt.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP);}
 fmt
}}
fn main(){
 std::panic::set_hook(Box::new(|info|log(&format!("PANIC: {info}"))));
 log(concat!("start NOMAD Win32 ",env!("CARGO_PKG_VERSION")));
 let mut data=AppData::load();data.settings.scroll_pages=false; // wheel tidak ganti halaman lagi
 // autostart status nyata dari registry, bukan tebakan JSON
 data.settings.autostart=backend::get_autostart_status();
 let n=now();
 if data.water_date!=today_key(&n){data.water_ml=0;data.water_date=today_key(&n);}
 if data.pomodoro_date!=today_key(&n){data.pomodoro_done_today=0;data.pomodoro_date=today_key(&n);}
 let prayer=if data.prayer_cache_date==today_key(&n)&&data.prayer_cache_city==data.settings.prayer_city&&data.prayer_cache.len()==5{
  Some([data.prayer_cache[0].clone(),data.prayer_cache[1].clone(),data.prayer_cache[2].clone(),data.prayer_cache[3].clone(),data.prayer_cache[4].clone()])}else{None};
 let args:Vec<String>=std::env::args().collect();
 let arg_val=|k:&str|args.iter().find_map(|a|a.strip_prefix(k).map(|v|v.to_string()));
 if let Some(shot)=arg_val("--shot="){std::env::set_var("NOMAD_SHOT_BMP",shot);}
 let page_env=arg_val("--page=").unwrap_or_else(||std::env::var("NOMAD_PAGE").unwrap_or_default());
 let page=match page_env.as_str(){"dash"=>1,"todo"=>2,"note"=>3,"shelf"=>4,"islamic"=>5,"quran"=>6,"health"=>7,"system"=>8,"agent"=>9,"settings"=>10,_=>0};
 let quran_demo=args.iter().any(|a|a=="--quran-demo");
 let page=if args.iter().any(|a|a=="--quran"||a=="--quran-demo"){6}else{page};
 if let Some(m)=arg_val("--mode="){data.settings.mode=m.parse().unwrap_or(data.settings.mode);}
 else if let Ok(m)=std::env::var("NOMAD_MODE"){data.settings.mode=m.parse().unwrap_or(data.settings.mode);}
 let demo_expand=args.iter().any(|a|a=="--demo-expand");
 let expanded=!demo_expand&&(std::env::var("NOMAD_EXPANDED").is_ok()||!page_env.is_empty()||args.iter().any(|a|a=="--expanded"));
 unsafe{
  let _=SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
  let _mutex=CreateMutexW(None,false,w!("Local\\NOMAD_WIN32")).ok();
  if GetLastError()==ERROR_ALREADY_EXISTS{
   let existing=FindWindowW(w!("NOMADWin32Window"),PCWSTR::null());
   if existing.0!=0{let _=PostMessageW(existing,WM_SHOW,WPARAM(0),LPARAM(0));}
   return;
  }
  let hinst=GetModuleHandleW(None).expect("module");
  let class_name=w!("NOMADWin32Window");
  let wc=WNDCLASSW{lpfnWndProc:Some(wndproc),hInstance:hinst.into(),lpszClassName:class_name,
   hCursor:LoadCursorW(None,IDC_ARROW).unwrap_or_default(),..Default::default()};
  RegisterClassW(&wc);
  let mut cursor=POINT::default();let _=GetCursorPos(&mut cursor);
  let hmon=MonitorFromPoint(cursor,MONITOR_DEFAULTTOPRIMARY);
  let mut mi=MONITORINFO{cbSize:std::mem::size_of::<MONITORINFO>() as u32,..Default::default()};
  let mon=if GetMonitorInfoW(hmon,&mut mi).as_bool(){mi.rcMonitor}
   else{RECT{left:0,top:0,right:GetSystemMetrics(SM_CXSCREEN),bottom:GetSystemMetrics(SM_CYSCREEN)}};
  log(&format!("monitor ({},{})-({},{})",mon.left,mon.top,mon.right,mon.bottom));
  let hwnd=CreateWindowExW(WS_EX_LAYERED|WS_EX_TOPMOST|WS_EX_TOOLWINDOW,
   class_name,w!("NOMAD"),WS_POPUP,mon.left+(mon.right-mon.left-200)/2,mon.top,200,36,None,None,hinst,None);
  assert!(hwnd.0!=0,"CreateWindowExW gagal");
  DragAcceptFiles(hwnd,true);
  let dpi=GetDpiForWindow(hwnd).max(96) as f32;
  let factory:ID2D1Factory=D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED,None).expect("D2D");
  let props=D2D1_RENDER_TARGET_PROPERTIES{r#type:D2D1_RENDER_TARGET_TYPE_DEFAULT,
   pixelFormat:D2D1_PIXEL_FORMAT{format:DXGI_FORMAT_B8G8R8A8_UNORM,alphaMode:D2D1_ALPHA_MODE_PREMULTIPLIED},
   dpiX:dpi,dpiY:dpi,usage:D2D1_RENDER_TARGET_USAGE_NONE,minLevel:D2D1_FEATURE_LEVEL_DEFAULT};
  let target=factory.CreateDCRenderTarget(&props).expect("target");
  let dw:IDWriteFactory=DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED).expect("DWrite");
  let mem_dc=CreateCompatibleDC(None);
  let(tx,rx)=channel::<Msg>();
  let pomo_left=data.settings.focus_min*60;
  let standby_init=data.settings.standby&&(now().h>=23||now().h<5)&&!expanded;
 let state=Box::new(State{
   hwnd,factory,target,mem_dc,dib:HBITMAP::default(),dib_w:0,dib_h:0,dib_bits:std::ptr::null_mut(),mask_buf:Vec::new(),
   mon,scale:dpi/96.0,draw_count:0,t:if expanded{1.0}else{0.0},t_to:if expanded{1.0}else{0.0},t_vel:0.0,
   cur_h:PAGE_H[page],h_vel:0.0,cur_ew:if page==10{580.0}else{560.0},ew_vel:0.0,nav_x:0.0,nav_w:0.0,nav_vel:0.0,nav_wvel:0.0,
   anim_last:None,inside:false,pinned:expanded,hidden:false,hide_t:0.0,hide_vel:0.0,last_tray:None,
   taskbar_created:RegisterWindowMessageW(w!("TaskbarCreated")),
   data,sys:backend::AppState::new(),page,stab:arg_val("--stab=").and_then(|v|v.parse().ok()).or_else(||std::env::var("NOMAD_STAB").ok().and_then(|v|v.parse().ok())).unwrap_or(0),
   hits:Vec::new(),focus:0,modal:0,task_input:String::new(),chat_input:String::new(),search_input:String::new(),
   modal_input:String::new(),note_idx:0,todo_filter:0,
   caret:0,anchor:0,undo:Vec::new(),redo:Vec::new(),last_type:None,input_rects:Vec::new(),
   input_scroll:(0.0,0.0),input_scroll_manual:false,list_scroll:[0;4],sel_drag:false,last_click:None,clip_hist:Vec::new(),dw:dw.clone(),
   media:backend::MediaSessionInfo{is_active:false,title:String::new(),artist:String::new(),album:String::new(),
    source_app:String::new(),is_playing:false,position_sec:0.0,duration_sec:0.0,can_seek:false},
   wifi:backend::WifiStatus{connected:false,signal:None,level:0,ssid:String::new(),available:false},
   battery:backend::get_battery_status(),prayer,weather:None,lyrics:Vec::new(),lyrics_key:String::new(),lyrics_synced:false,lyrics_idx:0,lyrics_scroll:0.0,lyrics_scroll_vel:0.0,media_at:None,lyrics_demo:args.iter().any(|a|a=="--lyrics-demo"),
   stats:None,hist:Vec::new(),volume:None,brightness:None,
   pomo_left,pomo_running:false,pomo_break:false,pomo_sessions:0,agent_typing:false,agent_done:None,
   toast:String::new(),toast_at:None,drag:None,tx,rx,heavy_at:None,weather_asked:false,weather_err:String::new(),weather_try:None,standby:standby_init,wave_phase:0.0,
   quran:None,quran_list:Vec::new(),quran_loading:false,quran_err:String::new(),quran_idx:0,quran_playing:false,quran_paused:false,quran_picker:args.iter().any(|a|a=="--quran-picker"),picker_page:0,quran_token:0,quran_pos_ms:0,quran_len_ms:0,quran_demo,quran_scroll:0.0,quran_scroll_vel:0.0,
   f11:make_format(&dw,11.0,DWRITE_FONT_WEIGHT_NORMAL,DWRITE_TEXT_ALIGNMENT_LEADING),
   f11b:make_format(&dw,11.0,DWRITE_FONT_WEIGHT_SEMI_BOLD,DWRITE_TEXT_ALIGNMENT_LEADING),
   f12:make_format(&dw,12.0,DWRITE_FONT_WEIGHT_NORMAL,DWRITE_TEXT_ALIGNMENT_LEADING),
   f13:make_format(&dw,13.0,DWRITE_FONT_WEIGHT_SEMI_BOLD,DWRITE_TEXT_ALIGNMENT_LEADING),
   f15:make_format(&dw,15.0,DWRITE_FONT_WEIGHT_SEMI_BOLD,DWRITE_TEXT_ALIGNMENT_CENTER),
   f20:make_format(&dw,20.0,DWRITE_FONT_WEIGHT_BOLD,DWRITE_TEXT_ALIGNMENT_LEADING),
   f28:make_format(&dw,28.0,DWRITE_FONT_WEIGHT_BOLD,DWRITE_TEXT_ALIGNMENT_CENTER),
   f11c:make_format(&dw,11.0,DWRITE_FONT_WEIGHT_SEMI_BOLD,DWRITE_TEXT_ALIGNMENT_CENTER),
   f12c:make_format(&dw,12.0,DWRITE_FONT_WEIGHT_SEMI_BOLD,DWRITE_TEXT_ALIGNMENT_CENTER),
   f13c:make_format(&dw,13.0,DWRITE_FONT_WEIGHT_SEMI_BOLD,DWRITE_TEXT_ALIGNMENT_CENTER),
   f10:make_format(&dw,10.0,DWRITE_FONT_WEIGHT_SEMI_BOLD,DWRITE_TEXT_ALIGNMENT_LEADING),
   f15l:make_format(&dw,15.0,DWRITE_FONT_WEIGHT_SEMI_BOLD,DWRITE_TEXT_ALIGNMENT_LEADING),
   f28l:make_format(&dw,28.0,DWRITE_FONT_WEIGHT_BOLD,DWRITE_TEXT_ALIGNMENT_LEADING),
   f10c:make_format(&dw,10.0,DWRITE_FONT_WEIGHT_SEMI_BOLD,DWRITE_TEXT_ALIGNMENT_CENTER),
   f40l:make_format(&dw,40.0,DWRITE_FONT_WEIGHT_LIGHT,DWRITE_TEXT_ALIGNMENT_LEADING),
   f11r:make_format(&dw,11.0,DWRITE_FONT_WEIGHT_NORMAL,DWRITE_TEXT_ALIGNMENT_TRAILING),
   f12w:make_format_wrap(&dw,12.0,DWRITE_FONT_WEIGHT_NORMAL,DWRITE_TEXT_ALIGNMENT_LEADING,true),
   f11w:make_format_wrap(&dw,11.0,DWRITE_FONT_WEIGHT_NORMAL,DWRITE_TEXT_ALIGNMENT_LEADING,true),
   f11cw:make_format_wrap(&dw,11.0,DWRITE_FONT_WEIGHT_NORMAL,DWRITE_TEXT_ALIGNMENT_CENTER,true),
   f14cw:make_format_wrap(&dw,14.0,DWRITE_FONT_WEIGHT_SEMI_BOLD,DWRITE_TEXT_ALIGNMENT_CENTER,true),
   far22:make_format_wrap(&dw,22.0,DWRITE_FONT_WEIGHT_SEMI_BOLD,DWRITE_TEXT_ALIGNMENT_TRAILING,true),
   far15:make_format_wrap(&dw,15.0,DWRITE_FONT_WEIGHT_SEMI_BOLD,DWRITE_TEXT_ALIGNMENT_TRAILING,true),
   f13w:make_format_wrap(&dw,13.0,DWRITE_FONT_WEIGHT_NORMAL,DWRITE_TEXT_ALIGNMENT_LEADING,true),icon_cache:Vec::new(),
  });
  SetWindowLongPtrW(hwnd,GWLP_USERDATA,Box::into_raw(state) as isize);
  let st=state_from(hwnd).expect("state");
  let _=ShowWindow(hwnd,SW_SHOWNOACTIVATE);
  st.draw();st.tray_icon(true);arm_clock(hwnd);
  if demo_expand{st.animate_to(1.0);}
  SetTimer(hwnd,TIMER_TICK,1000,None);
  if st.prayer.is_none(){st.fetch_prayer();}
  st.heavy_probe();
  st.fetch_weather();
  if st.lyrics_demo{
   st.media=backend::MediaSessionInfo{is_active:true,title:"Lagu Demo".into(),artist:"Artis Demo".into(),
    album:String::new(),source_app:"Demo".into(),is_playing:true,position_sec:32.0,duration_sec:214.0,can_seek:true};
   st.media_at=Some(Instant::now());
   st.lyrics=(0..9).map(|i|services::LyricLine{at:i as f64*8.0,
    text:format!("Baris lirik demo nomor {}",i+1)}).collect();
   st.lyrics_synced=true;st.lyrics_update();st.lyrics_scroll=st.lyrics_idx as f32;}
  if args.iter().any(|a|a=="--hide-demo"){st.hidden=true;st.hide_t=1.0;st.t=0.0;st.t_to=0.0;}
  if args.iter().any(|a|a=="--note-demo"){
   st.data.notes=vec![
    Note{title:"Ide konten minggu ini".into(),
     body:"Ide konten minggu ini\n- Carousel branding Altair\n- [ ] Draft caption Threads\n- Motion logo reveal 3 detik\n\nCatatan: paste, seleksi, undo semua jalan.".into()},
    Note{title:"Brief klien logo".into(),body:"Brief klien logo\nWarna navy gold, serif elegan.".into()},
    Note{title:"Link penting".into(),body:"Link penting\nbywan.my.id".into()}];
   st.note_idx=0;st.focus=3;st.anchor=26;st.caret=44;
   st.clip_hist=vec!["bywan.my.id".into(),"Catatan kesalin contoh".into()];}
  if st.page==6||st.quran_demo{st.quran_ensure();}
  log("message loop jalan");
  let mut msg=MSG::default();
  while GetMessageW(&mut msg,None,0,0).as_bool(){
   let _=TranslateMessage(&msg);DispatchMessageW(&msg);
  }
 }
}
