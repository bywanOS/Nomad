# Kontribusi ke Nomad / Contributing to Nomad

[English](#english)

## Bahasa Indonesia

Terima kasih sudah membantu Nomad. Project ini dikembangkan dengan
standar sederhana: **klaim harus disertai bukti**. Standar yang sama
berlaku untuk kontribusi.

### Sebelum mulai

- Untuk perubahan besar, buka issue dulu dan jelaskan masalah serta
  usulan Anda, supaya pekerjaan yang sama tidak dilakukan dua kali.
- Stack project ini: Tauri 2 (Rust + WebView2).
- Jangan menyertakan kredensial, token, atau data pribadi apa pun di
  commit, issue, maupun pull request.

### Mengirim perubahan

1. Fork repo ini dan buat branch dari `main`.
2. Buat perubahan sekecil mungkin yang menyelesaikan satu masalah.
3. Perintah verifikasi utama:

```bash
npm install && npm run tauri dev
```
4. Sertakan bukti di pull request: tangkapan layar untuk perubahan
   tampilan, log untuk perubahan perilaku, dan sebutkan dengan jujur
   bagian yang belum diuji.
5. Tulis commit message yang menjelaskan *apa* yang berubah dan *kenapa*.

### Standar project

- Jangan mengarang hasil tes, nomor versi, atau tangkapan layar.
- Aset visual harus berasal dari library/aset asli dengan lisensi yang
  jelas, bukan gambar tangan asal-asalan.
- Kalau belum teruji, tulis belum teruji. Itu jauh lebih membantu
  daripada klaim selesai tanpa bukti.

---

## English

Thank you for helping with Nomad. The project is developed to a simple
standard: **claims need receipts**. The same standard applies to
contributions.

### Before you start

- For larger changes, open an issue first describing the problem and
  the proposal, so work is not duplicated.
- This project's stack: Tauri 2 (Rust + WebView2).
- Never include credentials, tokens, or personal data in commits,
  issues, or pull requests.

### Sending a change

1. Fork this repository and branch from `main`.
2. Make the smallest change that solves one problem.
3. Main verification command:

```bash
npm install && npm run tauri dev
```
4. Include evidence in the pull request: screenshots for visual changes,
   logs for behavior changes, and state honestly what has not been tested.
5. Write commit messages that explain *what* changed and *why*.

### Project standard

- Do not fabricate test results, version numbers, or screenshots.
- Visual assets must come from real libraries/assets with a clear
  license, not hand-drawn placeholders.
- If it is untested, say it is untested. That helps far more than an
  unproven claim of done.
