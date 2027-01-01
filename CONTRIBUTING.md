# Panduan Kontribusi

## Alur kerja
1. Buat branch dari `main`: `git switch -c feat/nama-fitur`
2. Sebelum push, jalankan pemeriksaan yang sama dengan CI:
   ```bash
   cargo clippy --all-targets -- -D warnings
   cargo test
   node --check web/app.js
   ```
3. Buka Pull Request ke `main` dan tunggu CI hijau.

`cargo fmt` belum dijadikan syarat CI karena kode lama belum diformat. Jangan format ulang file yang tidak kamu ubah supaya diff tetap mudah dibaca.

## Peta kode
| File | Isi |
|---|---|
| `src/board.rs` | 40 petak, harga, sewa, konstanta ekonomi |
| `src/cards.rs` | Kartu Pemutihan & Penghitaman, `CardConfig` untuk balancing |
| `src/game.rs` | Aturan permainan (murni, tanpa jaringan) |
| `src/bot.rs` | Keputusan Bot AI & autopilot, simulasi game penuh |
| `src/room.rs` | Room, token sesi, kick, autopilot, host, pembersihan room |
| `src/main.rs` | HTTP + WebSocket |
| `web/` | Antarmuka (di-embed ke binary, jadi build ulang setelah mengubahnya) |

## Yang perlu dijaga
- Semua aturan divalidasi di server. Klien hanya menampilkan state.
- ID pemain adalah indeks dan **bergeser** saat ada yang keluar dari lobby. Di luar `GameState`, kenali pemain lewat token.
- `step_bot` harus selalu menghasilkan langkah yang sah. Kalau ia mengembalikan `false` saat giliran bot, permainan macet. Test simulasi di `src/bot.rs` menjaga hal ini, jadi tambahkan fase atau aturan baru ke sana.
