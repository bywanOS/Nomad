# NOMAD Win32 Full 0.6.0

Win32 + Direct2D/DirectWrite, layered alpha window tanpa window region.
Backend Rust reuse dari Tauri/Slint: `src/backend.rs`, `src/services.rs`, `src/state.rs`.
UI ditulis ulang di `src/main.rs`: 10 halaman, Settings 9 tab, idle conditions,
3 mode Notch/Capsule/Island kuping concave.

Build: `cargo build --release --target x86_64-pc-windows-gnu`
MSI: `cd installer && wixl -o NOMAD-setup-0.6.0.msi nomad.wxs` (Product Id="*", ProductCode baru tiap build)

Verifikasi laptop Mr Wan 2026-12-08 via Tailscale SSH + PsExec sesi 1:
idle 18,3 MB sesudah 55 detik, expanded 51–61 MB (Poni expand 101 MB).
Screenshot asli di `shots-terang/`, PDF `nomad-win32-full-review-terang.pdf`.
Belum push, menunggu vonis Mr Wan.

## 0.6.1 — UI + motion dirapihin (2026-12-08)
Island kuping CEKUNG reverse-rounded persis ear-left/right.svg Slint 18x18
(pusat arc di sudut luar bawah kuping), morph 12 idle -> 18 expanded ikut spring.
Expand/collapse, tinggi/lebar halaman, pill nav aktif: spring physics overshoot halus;
konten expanded slide+fade. Layout semua halaman gap satu token (16/8/14),
label nav utuh, overlap/clip beres, quick toggles icon-only, teks panjang wrap.
Grafik System: grid 0/50/100 + label, area, nilai kini, titik akhir; sampling tiap detik saat expanded.
Idle trim working set berkala. Terinstall diam-diam di laptop (msiexec /qn, PsExec -i 1),
screenshot asli + zoom kuping di shots-terang-0.6.1/, PDF nomad-win32-0.6.1-review-terang.pdf.
Belum push, menunggu vonis Mr Wan (rasa spring/hover, klik tembus, tray, SMTC live).

## 0.6.2 — ikon asli balik (2026-12-08)
Audit: ikon Win32 0.6.0/0.6.1 ternyata glyph Unicode/emoji (⌂ ▦ ✓ ✎ ☪ ♥ ⚙ 🐱 🗑 dll),
bukan ikon asli. Sekarang semua ikon mask alpha raster verbatim dari
`nomad-app/src/js/icons.js` (original Mr Wan + Phosphor fill MIT), di `assets/icon-*.alpha`
+ `src/icons.rs`, digambar DrawBitmap BGRA premultiplied ditint warna brush
(FillOpacityMask diam di DC render target). Catty original + pupil merah #ff3b30.
Preview BMP sekarang BITMAPV5HEADER + alpha mask: sudut bawah alpha 0 (rounded bener,
sebelumnya header 40 byte bikin alpha hilang -> idle kotak hitam di preview).
Terinstall diam-diam di laptop, jalan idle sesi 1. Tidak push. Tanpa PDF (app tayang langsung).

## 0.6.3 — updater anti-downgrade + wave/glyph/header/transparansi/system/weather (2026-12-08)
Updater: check_update hanya menerima versi strictly lebih baru (semver) DAN
manifest Win32 top-level url+sha256; manifest Tauri lama 0.4.6 (platforms)
ditolak, download_and_install cek ulang. Tauri 0.4.6 di laptop di-uninstall.
Wave idle: layout sekuensial jam->gap8->wave->gap8->glyph, wave biru #45a3ff
5 bar 2.5px gap2 tinggi maks10 + dot3, lebar pill ngikutin isi (tidak numpuk jam).
Glyph 18px proporsi Tauri: ring r7.9 stroke1.15 arc maks88% gap bawah,
Wi-Fi r2.5/4.55/6.6 stroke0.95 dot0.92 optik tengah.
Header semua halaman: head_i ikon14+gap6+label pusat sama (Tauri .card-head),
topbar nav/gear14 glyph18 gap8 rata kanan, Shelf trash14 rata padding14.
Transparansi: slider ber-thumb + drag, alpha berlaku semua mode
(idle lebih pekat ala Tauri), bukan Island saja.
System: warna status bukan aksen tema — CPU hijau/oranye/merah ikut beban,
RAM biru, Disk biru-abu/merah hampir penuh, Baterai 100% hijau; grafik CPU hijau RAM biru.
Weather: fetch Open-Meteo retry2x, validasi data, fetch dari startup,
error jujur di kartu + klik coba lagi, throttle retry60dtk/refresh30mnt.
Build gnullvm (llvm-mingw), MSI wixl ProductCode baru, terinstall diam-diam
di laptop sesi1, weather ok di log, screenshot shots-0.6.3/. Tidak push.

## 0.6.4 — idle standby tidak numpuk + bolt AC + grafik weather per jam (2026-12-08)
Biang numpuk: standby malam gambar NOMAD kiri + jam tengah di lebar idle
biasa (120px). Sekarang standby sekuensial NOMAD->gap->jam->gap->glyph,
lebar ikut isi (166px format detik), fokus idle diukur lebih longgar.
Bolt: tampil saat ngecas ATAU colok AC (100% penuh flag charging Windows
mati, BatteryStatus=2) — bolt hijau 8.5px di gap bawah glyph.
Weather: Open-Meteo hourly=temperature_2m forecast 2 hari, grafik biru
12 jam ke depan di kartu Dash + label jam tiap 3 jam + range lo-hi.
Mode screenshot tahan expanded (mouse-leave diabaikan saat --shot).
Terinstall diam-diam di laptop sesi 1, screenshot shots-0.6.4/. Tidak push.

## 0.6.5 — weather card ala referensi + idle standby tanpa NOMAD (2026-12-08)
Weather card Dash redesign ala referensi Mr Wan (Tuscany): ilustrasi vektor
Direct2D langit gradasi + bukit berlapis + sungai + pohon, matahari ikut jam/
bulan+bintang malam, awan/hujan/salju/kabut/petir ikut weather_code, palet
siang/senja/malam/hujan/berawan. Lokasi pin + kota, suhu besar 40 light,
kondisi, min/maks+lembap+angin, panel bawah terang "Cuaca hari ini" strip
5 jam ikon+jam+suhu. Data Open-Meteo asli (current+hourly weather_code/is_day
ditambah), tanpa bitmap -> RAM ringan. Kartu cuaca dilebarkan 198px, Dash
216->240px, dua kartu lain berbagi sisa, teks Wi-Fi dipotong biar tidak clip.
Idle standby: tulisan NOMAD dicabut, idle hanya jam+glyph (166->120px).
Build gnu (gnullvm linker tidak ada di VM), MSI wixl ProductCode baru,
terinstall diam-diam di laptop sesi 1, weather ok, idle 13,5 MB,
screenshot asli shots-0.6.5/. Tidak push.

## 0.6.6 — page Qur'an sendiri di nav + murottal sinkron ayat (2026-12-09)
Page baru "Qur'an" di nav sesudah Islamic (ikon book-open), bukan tab nempel
Islamic. Data equran.id API v2 asli: teks Arab + Latin + terjemahan Indonesia
+ audio murottal PER AYAT 6 qari (Juhany, Qasim, Sudais, Dossari, Afasi
default, Yasser). Pilih surah: prev/next, chip favorit (Fatihah/Kahf/Yasin/
Rahman/Waqi'ah/Mulk), daftar 114 surah grid 18/halaman; pilih qari klik
tombol qari (ganti qari saat main = ayat aktif diputar ulang qari baru).
Play murottal: audio ayat diunduh ke cache %LOCALAPPDATA%\NOMAD\quran-cache
(prefetch ayat berikutnya), diputar MCI winmm, poll 250ms — ayat selesai
langsung lanjut ayat berikut dan teks pill ikut pindah (sinkron persis,
bukan tebak timestamp). Ayat tampil di idle pill (surah nomor:ayat + Arab
+ wave biru), di page Qur'an (Arab besar kanan + Latin + terjemahan +
progress), dan strip mini di halaman expanded lain. Pause/lanjut/ayat
sebelum/berikut/stop, posisi surah+qari+ayat terakhir kesimpan.
Settings Shalat tambah Surah murottal + Qari murottal. Modul nav sekarang
10 halaman (modules[9] lama = halaman 1..9, JSON lama kompatibel).
Expanded dilebarkan 540->560 biar nav 10 ikon tidak nabrak jam.
Bukti laptop: msiexec /qn exit 0, log "quran ok Yasin 83 ayat", MCI buka
mp3 ayat Afasi Yasin 1 length 4658ms (tanpa play, malam), idle 13,3 MB
sesi 1, screenshot asli shots-0.6.6/ (quran, quran-picker, quran-idle demo
tanpa suara). Belum push. OMONG DOANG: rasa play/pause/sambungan antar
ayat di tangan Mr Wan.

## 0.6.9 — ayat & lirik kayak lirik + quick toggles dipilih (2026-12-09)
Page Qur'an: ayat tampil kayak lirik — ayat aktif besar terang di tengah
(highlight hijau, badge nomor:ayat, Arab + terjemahan), ayat sebelum/sesudah
redup lebih kecil, scroll spring halus ikut murottal per ayat, klik ayat
redup buat lompat. Page Qur'an ditinggikan 344->384.
Lirik musik sinkron LRCLIB untuk SMTC semua platform (Spotify/YouTube/
browser): judul dibersihkan (Official Video/feat dibuang), exact get
track+artist+album+durasi lalu search kandidat synced durasi terdekat,
parse LRC [mm:ss.xx], fallback plain timing estimasi (label beda).
Posisi lagu diinterpolasi antar probe SMTC, baris aktif ikut posisi:
Home kanan karaoke (aktif besar terang tengah, sekitar redup, scroll
spring), idle pill nampilin baris lirik aktif. Ganti lagu = lirik lama
dibersihkan, hasil fetch basi ditolak pakai key.
Quick toggles: katalog 12 (Nyala/Kunci/Snip/Settings/Mute/Wi-Fi/Fokus/
Cerah/Pomodoro/Minum/Murottal/Explorer), yang tampil dipilih di
Settings > Modul (chip ikon+label), grid Dash menyesuaikan jumlah
(2/3/4 kolom, label di bawah ikon). Mute beneran Core Audio, Cerah
toggle 100/40, Pomodoro/Minum/Murottal jalan dari Dash.
Bukti laptop: msiexec /qn exit 0, screenshot asli shots-0.6.9/
(quran-lyrics Yasin 36:1 aktif + 36:2 redup, home-lyrics demo sinkron,
dash-toggles 6 toggle, settings-modul pemilih 12). Tidak push.
OMONG DOANG: lirik sinkron lagu asli di tangan Mr Wan (demo berlabel),
rasa scroll ayat saat murottal beneran jalan.

## 0.6.10 — Island persis Tauri 0.4.6 (2026-12-09)
Island (mode 2 saja, Notch/Capsule tidak disentuh) disamakan tokennya ke
Tauri `nomad.css`/`app.js` benchmark 'ajib': kuping cekung reverse-rounded
tetap nempel bezel (ide Mr Wan, Tauri Island aslinya float top 12 tanpa
kuping), radius idle full-pill h/2 + expanded pill-radius+17 (slider Win32
default 26 dipetakan +6 = 32 persis default Tauri), kaca base rgb(10,10,13)
alpha expanded 1-tr / idle max(.86,.95-tr) + gradasi highlight putih
.07/.055 -> .015/.01 @42% -> hitam .18/.14 + border white.11 + inset atas
white.10 (backdrop blur 14px + shadow Tauri tidak bisa di layered window
tanpa acrylic/padding, gradasi+alpha padanannya), spacing padding 18,
idle h34 padding14 gap12, expanded lebar +4 (564/584) tinggi +4, topbar
padding 10/18/6 nav white.05 border white.10 tombol h24 ikon13 aktif
padding 0 9, gear 24 radius999 aktif bg ink ikon hitam, card radius10
bg white.05 border white.09.
Bukti laptop: MSI sha256 df4fb709..., msiexec /qn exit 0, exe hash cocok
build 94f44d08..., jalan sesi 1 via PsExec -i 1 diam-diam, idle WS 14,4 MB
sesudah trim, screenshot asli shots-0.6.10/ (island-settings 616x390,
island-idle 144x34; diambil --mode=2, setting asli Mr Wan Notch/
transparansi 0%/radius 30,6 dipulihkan utuh). Tidak push, tanpa PDF.
OMONG DOANG: rasa kaca di atas wallpaper asli + hover Island di tangan
Mr Wan (screenshot di atas background terang, transparansi beliau 0%).

## 0.6.10 lanjutan — Note ala Tauri + shortcut teks + hide garis + audit alignment (2026-12-09)
Note dirapihin persis Tauri notes-layout: index 166 + gap8 + editor, item
30px radius8 (aktif border #3a3a40), x per item, clipboard strip maks 2 tampil
(klik salin lagi, riwayat sesi maks 3, ikut setting Clipboard klik-salin),
toolbar mini-btn h24 (B/List/Checklist/Waktu + Jadikan Task/Salin/Hapus
danger), tanpa kotak judul — judul dari baris pertama ala Tauri, footer
"kata · karakter" + Tersimpan otomatis. Page Note 288->312.
Mesin teks semua input (task/chat/search/modal API key/note): caret asli +
highlight seleksi + scroll ikut caret, klik posisi caret, klik dua kali pilih
kata, drag seleksi, Ctrl+V/C/X/A/Z/Y (+Ctrl+Shift+Z), Ctrl+panah kata,
Ctrl+Backspace/Delete, Home/End (+Ctrl), panah atas/bawah baris visual,
PageUp/Down, Tab/Shift+Tab pindah field, Ctrl+Insert/Shift+Insert/
Shift+Delete, Ctrl+B bold di note, Ctrl+S. Clipboard Win32 CF_UNICODETEXT
extern manual. Undo coalesce ketikan, per field+catatan.
Toast tidak lagi ikut aksen tema: sukses/info hijau lembut (termasuk
"Sudah versi terbaru"), gagal merah lembut.
Hide ala Poni: tombol mata dicoret di topbar kiri gear (+ menu tray
Sembunyikan/Tampilkan pill) -> pill spring menyusut jadi garis tipis
148x10 di tepi atas; hover/klik garis pill muncul lagi lalu expand ikut
hover delay.
Audit alignment semua halaman/header/nav: gap antar kartu satu token 8
(Home/Health/Shalat was 12), pad kartu 14, label kalender center, kontrol
musik center kartu, thumb slider tidak nongol keluar track, ayat harian
tidak nabrak kompas kiblat, tile Hijriah rapi, tombol ToDo tidak overflow,
grid quick toggles pad14, item Shelf pad14, kartu System pad14, bubble chat
tidak lewat pad, tab Settings tidak nabrak versi/Update, grup ikon+label
center optik diukur DirectWrite asli (bukan tebakan), ikon kecil di-downscale
box-average (palang plus tidak hilang lagi).
Bukti laptop: msiexec /qn exit 0, jalan sesi 1 idle 12,9 MB sesudah 35 dtk,
screenshot asli shots-0.6.10/ (note3, home2, dash2, islamic3, system2,
settings3, hide-line). Data catatan asli utuh (demo tidak kesimpan).
Tidak push. OMONG DOANG: rasa shortcut/paste/hide-hover di tangan Mr Wan.

## 0.6.11 — scroll tidak ganti halaman (2026-12-09)
Wheel tidak lagi ganti halaman (toggle Settings Sistem dicabut, setting lama
dipaksa off saat load). Wheel hanya buat konten yang memang scroll: editor
Note (manual scroll tidak snap balik ke caret, clamp tinggi konten; ketik/
shortcut balik ikut caret), list ToDo/Note/Shelf, riwayat chat Agent,
picker surah + ayat Qur'an saat murottal tidak main. Halaman lain wheel diam.
MSI NOMAD-setup-0.6.11.msi sha256 4fefa45c...eda8, exe 248dcaa1...75c.
Belum terinstall ke laptop: hasil build kena execution-risk check, menunggu
persetujuan plain-words Mr Wan sebelum install. Tidak push.
