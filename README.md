# Monopoli Banda Aceh (Rust 3D Multiplayer LAN / Online)

Game papan **Monopoli 3D Klasik 40 Petak** bertema kota **Banda Aceh** dengan engine authoritative **Rust (`axum` + WebSocket)** dan papan cetak krem dan zamrud di atas meja kayu, dengan motif Pinto Aceh di tengahnya, yang ter-embed langsung di dalam binary.

![Papan permainan di laptop](docs/tampilan-laptop.jpg)

## Fitur Utama
- **Papan Datar atau 3D**: Permainan dibuka tegak dari atas supaya mudah dibaca. Tombol kubus beralih ke 3D, dan pilihanmu diingat. Papan dapat diputar (drag), digeser (Shift/klik-kanan + drag), dan di-zoom (scroll).
- **Multiplayer Real-Time LAN & Online**: Kapasitas meja 2–6 pemain, kode room 5 huruf, deteksi IP LAN otomatis, *reconnect* otomatis, obrolan room, dan Bot AI opsional.
- **Tahan Putus & AFK**: Pemain yang terputus lebih dari 45 detik digantikan *autopilot* sampai kembali; tombol robot menitipkan giliran sendiri, dan host bisa menandai AFK atau mengeluarkan pemain. Host pindah otomatis kalau host lama pergi.
- **Penonton**: Teman yang datang saat permainan berjalan atau kursinya penuh otomatis menonton, paling banyak 10 orang. Penonton bisa mengobrol dan memberi reaksi, lalu ikut duduk di *Main lagi* kalau ada kursi.
- **Permainan Tersimpan**: Permainan berlanjut setelah server dimulai ulang atau diperbarui, dan menunggu sampai 24 jam kalau semua pemain pergi.
- **Dua Mode**: Saat host menekan *Mulai main*, game bertanya mau main sampai bangkrut (default) atau dibatasi 20 / 35 / 50 ronde dengan pemenang kekayaan bersih terbanyak. Setelah selesai, **Main lagi** di room yang sama.
- **Batas Waktu**: 45 detik, 90 detik (default), 3 menit, atau bebas untuk tiap keputusan. Waktu habis berarti satu langkah otomatis; dua kali berturut-turut, pemain dianggap pergi dan *autopilot* menyala.
- **Bot Bisa Menawar**: Bot mengajukan trade untuk melengkapi warnanya, dengan harga yang sama seperti yang ia minta kalau kamu yang menawar.
- **Ramah HP**: Tata letak potret khusus, geser dan cubit untuk menggeser/zoom papan, dan bisa dipasang ke layar utama.
- **Momen di Tengah Papan**: Kartu, sewa, pembelian, lelang, trade, hotel, penjara, dan kebangkrutan tampil beberapa detik di tengah papan tanpa menutup tombol.
- **Reaksi Cepat**: Delapan reaksi siap ketuk ("Bayar!", "Nego dong", "Apes", ...) muncul sebagai balon di samping nama pemain.
- **Hasil Permainan**: Peringkat akhir, grafik kekayaan per ronde, dan gelar seperti Juragan Tanah, Dompet Bocor, dan Korban Parkir.
- **Tanda Giliran**: Bunyi, judul tab berkedip, getar (Android), dan layar yang tetap menyala. Semuanya bisa dimatikan di menu suara.
- **22 Kawasan Banda Aceh + 4 Transportasi + 2 Utilitas**: Masing-masing petak dilengkapi ilustrasi ikonik khas Banda Aceh (Masjid Raya Baiturrahman, Gunongan, Seulawah Blang Padang, PLTD Apung, Pelabuhan Ulee Lheue, Kopelma Darussalam, Pasar Aceh, Peunayong, dll.) dan 6 **bidak catur** (Raja, Ratu, Benteng, Gajah, Kuda, Pion).
- **Animasi Interaktif & Shortcut Keyboard**: Animasi kocok dadu, bidak catur berjalan melompat petak per petak, animasi flip kartu 3D, efek suara sintetis, serta shortcut `[R]` Kocok Dadu, `[B]` Beli, `[A]` Lelang, `[E]` Akhiri Giliran.
- **Aturan Khas Banda Aceh**:
  - **1 Putaran Pertama (Gajian)**: Pemain baru boleh membeli tanah setelah melewati *MULAI* minimal 1× (+Rp 2.000.000).
  - **Wajib Lelang & Trade**: Tanah milik pemain lain tidak bisa diambil alih paksa (hanya lewat Trade). Tanah kosong yang tidak dibeli **wajib dilelang**.
  - **Upgrade Rumah & Hotel**: Wajib memiliki 1 set warna lengkap dan bangun secara merata bebas sampai Hotel; boleh upgrade kapan saja saat giliran sendiri walau belum jalan dan dari petak mana saja **kecuali saat di Penjara**.
  - **Sudut Kiri Atas — PETAK BONUS**: Mengklaim seluruh **Pot Bonus** (akumulasi pajak, denda, & tiket kapal Sabang, min Rp 500 Rb) + **1× Upgrade Rumah/Hotel GRATIS** jika punya 1 set warna lengkap.
  - **Sudut Kanan Atas — SABANG (Pulau Weh)**: Setiap mendarat wajib membayar **Tiket Kapal Rp 1.000.000 ke Bank** (mengisi Pot Bonus), terlepas siapa pemilik wilayah mana pun.
  - **Deck PEMUTIHAN (17 Kartu Positif) & PENGHITAMAN (17 Kartu Negatif)**: Dua deck terpisah dengan *discard pile*, *auto-reshuffle*, *Keep Cards* (*Kartu Pemutihan Pajak*, *Bebas Penjara*), pemilihan target interaktif (*Investasi Berhasil, Renovasi Gratis, Harga Tanah Naik 2×, Santet Orang, Malaikat Penolong, Gempa Bumi, Kena Gusur, Kebakaran Rumah, Jalan Rusak*), efek durasi giliran (*Orang Dalam, Mati Lampu, Memuliakan Tamu, Diskon Beli Tanah 50%*), dan konfigurasi balancing terpusat (`CardConfig`).
  - **🦺 Tukang Parkir Mendadak**: Peluang kecil (`4%`, dapat diatur di `CardConfig`) saat mendarat di petak mana pun untuk tiba-tiba muncul tukang parkir dengan biaya santai `Rp 50.000` (suara peluit dan celotehan di tengah papan, tidak pernah memicu kebangkrutan).
  - **Menang & Lelang Bangkrut Diskon 70%**: Menang saat semua pemain lain bangkrut, atau terkaya saat batas ronde habis. Seluruh aset pemain bangkrut masuk ke Bank dan langsung dilelang **paket sebaris** (per sisi papan) dengan harga awal **diskon 70%**.

## Cara Menjalankan

**Tanpa instal Rust:** unduh binary untuk Windows / Linux / macOS dari halaman *Releases* (tersedia setelah tag versi pertama dibuat), lalu jalankan.

**Dari kode sumber:**
```bash
cargo run --release
```

**Docker:**
```bash
docker build -t monopoli-banda-aceh .
docker run -d --restart unless-stopped -p 3000:3000 monopoli-banda-aceh
```

Lalu buka `http://localhost:3000`. Port bisa diganti lewat variabel `PORT`.

Untuk dipasang di VM atau homelab, termasuk spesifikasinya, lihat [docs/DEPLOY.md](docs/DEPLOY.md).

## Main Bareng
- **Satu Wi-Fi:** bagikan alamat LAN yang tampil di terminal (`http://<IP-LAN>:3000`) atau tekan **Salin Link** di lobby. Kalau teman tidak bisa membuka, izinkan port 3000 di firewall komputer host.
- **Beda jaringan:** arahkan tunnel atau reverse proxy yang mendukung WebSocket ke port 3000, misalnya:
  ```bash
  cloudflared tunnel --url http://localhost:3000
  ```
  Buka alamat publiknya lalu buat room dari sana, supaya **Salin Link** ikut memakai alamat itu.

### Lewat NetBird Reverse Proxy
Teman cukup membuka URL HTTPS-nya, tanpa memasang NetBird. Fitur [NetBird Reverse Proxy](https://docs.netbird.io/manage/reverse-proxy) masih beta; kalau NetBird-nya *self-hosted*, reverse proxy di depannya harus Traefik.

**Sementara (CLI):** aktifkan **Settings → Clients → Peer Expose** di dashboard, jalankan game, lalu:
```bash
netbird expose 3000 --with-pin 123456 --with-name-prefix monopoli
```
Ganti PIN contoh di atas (harus 6 digit). Alamatnya hilang setelah perintah dihentikan.

**Permanen (dashboard):** pasang NetBird client di mesin yang menjalankan game, lalu buka **Reverse Proxy → Services → Add Service**:
- Mode **HTTP**, target tipe **Peer**, protokol `http`, port `3000`.
- **Authentication:** PIN atau password. SSO hanya untuk teman yang punya user di akun NetBird yang sama.

Setelah statusnya `active`, buat room dari URL publik itu. Kalau muncul 502 atau timeout, pastikan firewall host mengizinkan port 3000 dari interface NetBird (`wt0` di Linux).

Isi `DATA_DIR` dengan sebuah folder supaya room disimpan dan bisa dilanjutkan setelah server dinyalakan lagi, misalnya `DATA_DIR=data cargo run --release`. Tanpa itu, room hilang saat server dimatikan.

## Pengembangan
```bash
cargo test
```
Lihat [CONTRIBUTING.md](CONTRIBUTING.md) untuk alur kerja dan peta kode. Rilis baru dibuat dengan mendorong tag `v*`.
