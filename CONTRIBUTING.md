# Panduan Kontribusi

## Alur kerja
1. Buat branch dari `main` terbaru: `git pull --ff-only origin main && git switch -c feat/nama-fitur`
2. Sebelum push, jalankan pemeriksaan yang sama dengan CI:
   ```bash
   cargo clippy --all-targets -- -D warnings
   cargo test
   for f in web/*.js; do node --check "$f"; done
   ```
3. Buka Pull Request ke `main` dan tunggu CI hijau. Yang masuk ke `main` otomatis terpasang di server, lihat [docs/DEPLOY.md](docs/DEPLOY.md#perbarui-otomatis-dari-github).
4. **Ikuti urutan nomor PR**: jangan me-merge atau menutup PR jika masih ada PR bernomor lebih kecil yang berstatus `OPEN` pada branch tujuan yang sama (contoh: bila PR #9 masih terbuka, PR #10 wajib menunggu PR #9 selesai). Aturan ini dijaga otomatis oleh check **`Urutan PR`** (`.github/workflows/pr-order.yml`) dan dirangkum untuk semua AI di [AGENTS.md](AGENTS.md) dan [CLAUDE.md](CLAUDE.md).

`cargo fmt` belum dijadikan syarat CI karena kode lama belum diformat. Jangan format ulang file yang tidak kamu ubah supaya diff tetap mudah dibaca.

## Peta kode
| File | Isi |
|---|---|
| `src/board.rs` | 40 petak, harga, sewa, konstanta ekonomi |
| `src/cards.rs` | Kartu Pemutihan & Penghitaman, `CardConfig` untuk balancing |
| `src/game/` | Aturan permainan murni tanpa jaringan (`mod.rs`, `turn.rs`, `cards.rs`, `economy.rs`, `trade.rs`, `tests.rs`) |
| `src/story.rs` | Catatan untuk tampilan: momen di tengah papan, kekayaan per ronde, peringkat, gelar |
| `src/bot.rs` | Keputusan Bot AI & autopilot, simulasi game penuh |
| `src/room.rs` | Room, token sesi, kick, autopilot, host, pembersihan room |
| `src/store.rs` | Menyimpan room ke disk. Field baru di `GameState` atau `SavedRoom` perlu `serde(default)` supaya simpanan lama tetap terbaca |
| `src/main.rs` | HTTP + WebSocket |
| `web/` | Antarmuka (di-embed ke binary, jadi build ulang setelah mengubahnya) |

## Gaya tampilan
- Warna kuat hanya untuk papan, kartu, dan warna pemain. Panel memakai token netral di awal `web/styles.css`; emas dipakai untuk tombol utama dan penanda giliran.
- Jarak memakai kelipatan 4px. Ukuran di dalam papan memakai `cqw` (persen lebar papan) supaya ikut membesar dan mengecil.
- Jangan memasang `overflow`, `filter`, atau `opacity` pada `.board-slab`, `.board-grid`, `.tile`, atau `.board-center`. Ketiganya meratakan elemen 3D di dalamnya.
- Ikon berasal dari [Lucide](https://lucide.dev) (lisensi ISC) dan disimpan di `web/icons.js`, jadi jangan pakai emoji. Kolom `icon` di `src/cards.rs` berisi nama ikon dari file itu.

## Yang perlu dijaga
- Semua aturan divalidasi di server. Klien hanya menampilkan state.
- ID pemain adalah indeks dan **bergeser** saat ada yang keluar dari lobby. Di luar `GameState`, kenali pemain lewat token.
- Waktu giliran ada di `src/room.rs`, bukan di `GameState`, supaya simulasi tetap cepat dan bisa diulang. Fase baru yang menunggu pemain harus ditambahkan ke `GameState::waiting_on`.
- `step_bot` harus selalu menghasilkan langkah yang sah. Kalau ia mengembalikan `false` saat giliran bot, permainan macet. Test simulasi di `src/bot.rs` menjaga hal ini, jadi tambahkan fase atau aturan baru ke sana.
