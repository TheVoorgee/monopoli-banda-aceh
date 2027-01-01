# Aturan Kolaborasi & AI Agent — Monopoli Banda Aceh

Panduan wajib untuk semua kontributor dan AI coding agent (Claude Code, Antigravity/Gemini, Codex, Cursor, GitHub Copilot, dll.) yang bekerja di repository ini.

## 1. Aturan Wajib Urutan Pull Request (Sequential PR)
- **DILARANG me-merge atau menutup (close) sebuah PR jika masih ada PR bernomor lebih kecil yang berstatus `OPEN` pada base branch yang sama.**
  - Contoh: jika **PR #9** masih `OPEN`, maka **PR #10 tidak boleh di-merge atau di-close** sebelum PR #9 selesai (`MERGED` atau `CLOSED`).
- Sebelum me-merge atau menutup PR mana pun, AI **wajib** mengecek daftar PR yang sedang terbuka terlebih dahulu:
  ```bash
  gh pr list --state open --base main --json number,title,author
  ```
- Jika masih ada PR bernomor lebih kecil yang terbuka:
  1. **Berhenti dan beri tahu pengguna** nomor PR yang masih terbuka.
  2. Biarkan PR baru tetap berstatus `OPEN` (antre).
  3. Tunggu sampai PR sebelumnya selesai, pastikan check **`Urutan PR`** dan **`CI`** hijau, dan sinkronkan branch dengan `main` terbaru jika perlu sebelum merge.
- Aturan ini juga diperiksa otomatis oleh workflow `.github/workflows/pr-order.yml` (check **`Urutan PR`**).

## 2. Alur Kerja Git
- **Jangan pernah push langsung ke `main`** dan jangan pernah `force push` ke `main`.
- Selalu mulai dari `main` terbaru (`git pull --ff-only origin main`), lalu buat branch baru (`git switch -c feat/nama-fitur`).
- Setelah membuka PR, **jangan langsung merge sendiri** tanpa persetujuan pengguna dan tanpa memeriksa urutan PR.
- Sebelum push, wajib lulus semua pemeriksaan CI yang sama dengan [CONTRIBUTING.md](CONTRIBUTING.md):
  ```bash
  cargo clippy --all-targets --locked -- -D warnings
  cargo test --locked
  for f in web/*.js; do node --check "$f"; done
  ```

## 3. Aturan Teknis & Desain
Baca [CONTRIBUTING.md](CONTRIBUTING.md) untuk peta kode, gaya tampilan, ikon Lucide, serta larangan aset eksternal (`https://`) di folder `web/`.
