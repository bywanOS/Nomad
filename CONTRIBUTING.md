# Kontribusi ke Nomad / Contributing to Nomad

[English](#english)

## Bahasa Indonesia

Terima kasih sudah mau membantu Nomad. Gw mengembangkan project ini
dengan standar sederhana: **klaim harus disertai bukti**. Itu berlaku juga
untuk kontribusi.

### Sebelum mulai

- Untuk perubahan besar, buka issue dulu dan jelaskan masalah serta
  usulan lu, supaya kita tidak mengerjakan hal yang sama dua kali.
- Stack project ini: Tauri 2 (Rust + WebView2).
- Jangan menyertakan kredensial, token, atau data pribadi apa pun di
  commit, issue, maupun pull request.

### Mengirim perubahan

1. Fork repo ini dan buat branch dari `main`.
2. Buat perubahan sekecil mungkin yang menyelesaikan satu masalah.
3. Perintah verifikasi utama gw:

```bash
npm install && npm run tauri dev
```
4. Sertakan bukti di pull request: tangkapan layar untuk perubahan
   tampilan, log untuk perubahan perilaku, dan sebutkan dengan jujur
   bagian yang belum lu uji.
5. Tulis commit message yang menjelaskan *apa* yang berubah dan *kenapa*.

### Standar gw

- Jangan mengarang hasil tes, nomor versi, atau tangkapan layar.
- Aset visual harus berasal dari library/aset asli dengan lisensi yang
  jelas, bukan gambar tangan asal-asalan.
- Kalau belum teruji, tulis belum teruji. Itu jauh lebih membantu
  daripada klaim selesai tanpa bukti.

---

## English

Thank you for helping with Nomad. I build this project to a simple
standard: **claims need receipts**. That applies to contributions too.

### Before you start

- For larger changes, open an issue first describing the problem and
  your proposal, so we do not duplicate work.
- This project's stack: Tauri 2 (Rust + WebView2).
- Never include credentials, tokens, or personal data in commits,
  issues, or pull requests.

### Sending a change

1. Fork this repository and branch from `main`.
2. Make the smallest change that solves one problem.
3. My main verification command:

```bash
npm install && npm run tauri dev
```
4. Include evidence in the pull request: screenshots for visual changes,
   logs for behavior changes, and state honestly what you have not tested.
5. Write commit messages that explain *what* changed and *why*.

### My standard

- Do not fabricate test results, version numbers, or screenshots.
- Visual assets must come from real libraries/assets with a clear
  license, not hand-drawn placeholders.
- If it is untested, say it is untested. That helps far more than an
  unproven claim of done.
