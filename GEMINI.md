# Panduan Gemini / Antigravity — Monopoli Banda Aceh

Wajib ikuti seluruh aturan di [AGENTS.md](AGENTS.md) dan [CONTRIBUTING.md](CONTRIBUTING.md).

## Ringkasan Aturan Kritis (Wajib Dipatuhi)
1. **Aturan Urutan PR (Strict)**: **Jangan pernah me-merge atau menutup PR jika masih ada PR bernomor lebih kecil yang berstatus `OPEN` pada base branch yang sama** (contoh: jika PR #9 masih terbuka, PR #10 tidak boleh di-merge/di-close sebelum PR #9 selesai). Selalu cek `gh pr list --state open --base main` sebelum merge/close, dan pastikan check **`Urutan PR`** + **`CI`** hijau.
2. **Jangan push langsung ke `main`**: selalu tarik `main` terbaru, buat branch fitur baru, buka PR, dan tunggu konfirmasi sebelum merge.
3. **Verifikasi sebelum push**: jalankan `cargo clippy --all-targets --locked -- -D warnings`, `cargo test --locked`, dan `for f in web/*.js; do node --check "$f"; done`.
4. **Tanpa aset eksternal di `web/`**: semua font, ikon (`web/icons.js`), dan audio harus dilayani lokal dari server ini (tidak boleh mengandung `https://`).
