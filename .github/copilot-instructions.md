# Instruksi GitHub Copilot — Monopoli Banda Aceh

Ikuti aturan lengkap di `AGENTS.md` dan `CONTRIBUTING.md`:

- **Aturan Urutan PR**: Dilarang me-merge atau menutup PR selama masih ada PR bernomor lebih kecil yang masih `OPEN` pada base branch yang sama (misal: jika PR #9 masih terbuka, PR #10 harus menunggu sampai PR #9 selesai). Selalu periksa daftar PR terbuka dan pastikan check `Urutan PR` dan `CI` hijau.
- **Alur kerja**: Jangan push langsung ke `main`; buat branch baru dari `main` terbaru dan buka Pull Request.
- **Pemeriksaan sebelum push**: `cargo clippy --all-targets --locked -- -D warnings`, `cargo test --locked`, dan `node --check` untuk semua `web/*.js`.
- **Aset web lokal**: Jangan tambahkan URL `https://` eksternal di `web/`.
