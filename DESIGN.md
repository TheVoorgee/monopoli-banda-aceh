# Desain Proyek — Monopoli Banda Aceh (Rust)

## Ringkasan Pemahaman
- **Aplikasi**: Game papan **Monopoli Banda Aceh** berbasis web dengan backend engine **Rust** (`axum` + WebSocket), dirancang untuk **Multiplayer LAN / Online** melalui *room code* secara real-time di PC dan HP.
- **Papan**: 40 petak Monopoli Klasik bertema Banda Aceh lengkap (22 kawasan Banda Aceh dalam 8 grup warna, 4 transportasi, 2 utilitas, 3 Kesempatan, 3 Dana Umum, 2 Pajak, dan 4 sudut).
- **Aturan Khusus Sabang**: **Sudut Kanan Atas (Petak 30)** adalah **SABANG (Pulau Weh)**. Setiap kali pemain mendarat di petak ini (baik dari lemparan dadu maupun kartu), pemain **wajib membayar Tiket Kapal Rp 1.000.000 ke Bank**, terlepas dari siapa pemilik daerah atau pelabuhan mana pun.
- **Gaya Visual**: Klasik hangat bernuansa Aceh (palet hijau zamrud, emas antik, krem papan cetak klasik, aksen motif Pintu Aceh), responsif di layar desktop dan HP.

## Asumsi & Kebutuhan Non-Fungsional
1. **Authoritative Server**: Seluruh state game, lemparan dadu, transaksi uang, lelang, dan validasi aturan diproses di server Rust agar adil dan bebas manipulasi klien.
2. **Skala & Reliabilitas**: State room disimpan di memori server (tanpa database eksternal) dengan dukungan *reconnect* otomatis lewat token sesi di `localStorage`.
3. **Mata Uang**: Rupiah penuh (modal awal Rp 15.000.000, bonus lewat Mulai Rp 2.000.000, tiket kapal Sabang Rp 1.000.000).
4. **Bot AI Opsional**: Host dapat menambahkan Bot AI di lobby untuk melengkapi pemain atau menguji permainan sendiri.
5. **Single Binary**: Aset web (`index.html`, `styles.css`, `app.js`) di-embed langsung ke dalam binary Rust (`include_str!`), sehingga cukup jalankan `cargo run` atau executable hasil build untuk langsung mabar di LAN.

## Decision Log
| Keputusan | Alternatif | Alasan |
|---|---|---|
| Rust `axum` + WebSocket + UI Web ter-embed | Pure WASM client / Desktop GUI native | Mendukung multiplayer LAN/Online lintas PC & HP tanpa instalasi klien, dengan single authoritative engine di Rust. |
| 4 Sudut: 0=Mulai (BR), 10=Penjara (BL), 20=Masuk Penjara (TL), 30=Sabang (TR) | Parkir Bebas di 20 & Masuk Penjara di 30 | Memenuhi permintaan user menempatkan **Sabang** tepat di **sudut kanan atas** dengan mekanik bayar tiket kapal ke Bank sambil mempertahankan mekanik Penjara klasik. |
| Simpan nominal uang dalam Rupiah penuh (`i64`) | Unit kecil ($1–$400) | Lebih natural untuk konteks Indonesia & Banda Aceh, tanpa kehilangan presisi integer. |

## Tata Letak 40 Petak Banda Aceh
- **0 (Kanan Bawah)**: MULAI (+Rp 2.000.000)
- **1–9 (Bawah, kanan→kiri)**: Gampong Jawa, Dana Umum, Alue Naga, Pajak Daerah, Pelabuhan Ulee Lheue, Kopelma Darussalam, Kesempatan, Rukoh, Lamnyong
- **10 (Kiri Bawah)**: PENJARA (Rutan Banda Aceh)
- **11–19 (Kiri, bawah→atas)**: Lampineung, PDAM Tirta Daroy, Beurawe, Kuta Alam, Terminal Batoh, Pasar Aceh, Dana Umum, Peunayong, Merduati
- **20 (Kiri Atas)**: MASUK PENJARA
- **21–29 (Atas, kiri→kanan)**: Ulee Lheue, Kesempatan, Lampaseh, Punge Blang Cut, Bandara SIM, Batoh, Lueng Bata, PLN Banda Aceh, Lamdom
- **30 (Kanan Atas)**: **SABANG (Pulau Weh)** — Wajib bayar Tiket Kapal Rp 1.000.000 ke Bank
- **31–39 (Kanan, atas→bawah)**: Neusu Jaya, Blang Padang, Dana Umum, Simpang Lima, Trans Koetaradja, Kesempatan, Kawasan Baiturrahman, Pajak Kota, Kuta Raja
