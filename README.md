# Monopoli Banda Aceh (Rust 3D Multiplayer LAN / Online)

Game papan **Monopoli 3D Klasik 40 Petak** bertema kota **Banda Aceh** dengan engine authoritative **Rust (`axum` + WebSocket)** dan antarmuka full-bleed 3D tabletop gelap-emas bernuansa Aceh yang ter-embed langsung di dalam binary.

## Fitur Utama
- **Meja 3D Interaktif**: Kamera 3D dapat digeser/diputar (drag), di-pan (Shift/klik-kanan + drag), di-zoom (scroll), dan diganti cepat ke **2D Datar**.
- **Multiplayer Real-Time LAN & Online**: Kapasitas meja 2–6 pemain, kode room 5 huruf, deteksi IP LAN otomatis, *reconnect* otomatis, obrolan room, dan Bot AI opsional.
- **22 Kawasan Banda Aceh + 4 Transportasi + 2 Utilitas**: Masing-masing petak dilengkapi ilustrasi ikonik khas Banda Aceh (Masjid Raya Baiturrahman, Gunongan, Seulawah Blang Padang, PLTD Apung, Pelabuhan Ulee Lheue, Kopelma Darussalam, Pasar Aceh, Peunayong, dll.) dan 6 **bidak catur** (Raja, Ratu, Benteng, Gajah, Kuda, Pion).
- **Animasi Interaktif & Shortcut Keyboard**: Animasi kocok dadu, bidak catur berjalan melompat petak per petak, animasi flip kartu 3D, efek suara sintetis, serta shortcut `[R]` Kocok Dadu, `[B]` Beli, `[A]` Lelang, `[E]` Akhiri Giliran.
- **Aturan Khas Banda Aceh**:
  - **1 Putaran Pertama (Gajian)**: Pemain baru boleh membeli tanah setelah melewati *MULAI* minimal 1× (+Rp 2.000.000).
  - **Wajib Lelang & Trade**: Tanah milik pemain lain tidak bisa diambil alih paksa (hanya lewat Trade). Tanah kosong yang tidak dibeli **wajib dilelang**.
  - **Upgrade Rumah & Hotel**: Wajib memiliki 1 set warna lengkap dan bangun secara merata bebas sampai Hotel; boleh upgrade kapan saja saat giliran sendiri walau belum jalan dan dari petak mana saja **kecuali saat di Penjara**.
  - **Sudut Kiri Atas — PETAK BONUS**: Mengklaim seluruh **Pot Bonus** (akumulasi pajak, denda, & tiket kapal Sabang, min Rp 500 Rb) + **1× Upgrade Rumah/Hotel GRATIS** jika punya 1 set warna lengkap.
  - **Sudut Kanan Atas — SABANG (Pulau Weh)**: Setiap mendarat wajib membayar **Tiket Kapal Rp 1.000.000 ke Bank** (mengisi Pot Bonus), terlepas siapa pemilik wilayah mana pun.
  - **Deck PEMUTIHAN (17 Kartu Positif) & PENGHITAMAN (17 Kartu Negatif)**: Dua deck terpisah dengan *discard pile*, *auto-reshuffle*, *Keep Cards* (*Kartu Pemutihan Pajak*, *Bebas Penjara*), pemilihan target interaktif (*Investasi Berhasil, Renovasi Gratis, Harga Tanah Naik 2×, Santet Orang, Malaikat Penolong, Gempa Bumi, Kena Gusur, Kebakaran Rumah, Jalan Rusak*), efek durasi giliran (*Orang Dalam, Mati Lampu, Memuliakan Tamu, Diskon Beli Tanah 50%*), dan konfigurasi balancing terpusat (`CardConfig`).
  - **🦺 Tukang Parkir Mendadak**: Peluang kecil (`4%`, dapat diatur di `CardConfig`) saat mendarat di petak mana pun untuk tiba-tiba muncul tukang parkir dengan biaya santai `Rp 50.000` (suara pluit online + banner celotehan, tidak pernah memicu kebangkrutan).
  - **Menang & Lelang Bangkrut Diskon 70%**: Menang hanya saat semua pemain lain bangkrut. Seluruh aset pemain bangkrut masuk ke Bank dan langsung dilelang **paket sebaris** (per sisi papan) dengan harga awal **diskon 70%**.

## Cara Menjalankan
```powershell
cd e:\pro-jeck\monopoli-banda-aceh
cargo run
```
Lalu buka `http://localhost:3000` di browser (atau bagikan alamat LAN `http://<IP-LAN>:3000` ke teman satu Wi-Fi).

## Menjalankan Unit Test
```powershell
cargo test
```
