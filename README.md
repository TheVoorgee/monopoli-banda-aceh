# Monopoli Banda Aceh (Rust Multiplayer LAN / Online)

Game papan **Monopoli Klasik 40 Petak** bertema kota **Banda Aceh** yang dikembangkan dengan engine authoritative **Rust (`axum` + WebSocket)** dan antarmuka web klasik bernuansa Aceh yang ter-embed langsung di dalam binary.

## Fitur Utama
- **Multiplayer Real-Time LAN & Online**: Buat room dengan kode 5 huruf, bagikan link LAN (otomatis mendeteksi IP Wi-Fi lokal), main dari browser PC maupun HP, lengkap dengan fitur **reconnect otomatis** dan **obrolan room**.
- **22 Kawasan Banda Aceh + 4 Transportasi + 2 Utilitas**: Gampong Jawa, Alue Naga, Kopelma Darussalam, Rukoh, Lamnyong, Lampineung, Beurawe, Kuta Alam, Pasar Aceh, Peunayong, Merduati, Ulee Lheue, Lampaseh, Punge Blang Cut, Batoh, Lueng Bata, Lamdom, Neusu Jaya, Blang Padang, Simpang Lima, Baiturrahman, Kuta Raja, Pelabuhan Ulee Lheue, Terminal Batoh, Bandara SIM, Trans Koetaradja, PDAM Tirta Daroy, dan PLN Banda Aceh.
- **Aturan Khusus Sudut Kanan Atas — SABANG (Pulau Weh)**: Setiap pemain yang mendarat di sudut kanan atas **SABANG** (baik dari dadu maupun kartu) **wajib membayar Tiket Kapal Rp 1.000.000 ke Bank**, terlepas dari siapa pemilik daerah atau pelabuhan mana pun.
- **Aturan Monopoli Lengkap**: Lempar dadu & dadu kembar (3× masuk Penjara), beli/lelang properti, bangun & jual rumah/hotel secara merata, hipotek/tebus gadai, **trade antar pemain**, 32 kartu **Kesempatan & Dana Umum** khas Aceh, pajak, penjara, dan penyelesaian utang/bangkrut.
- **Bot AI Opsional**: Host dapat menambahkan Bot AI di lobby untuk bermain sendiri atau melengkapi slot hingga 6 pemain.

## Cara Menjalankan
```powershell
cd e:\pro-jeck\monopoli-banda-aceh
cargo run
```
Lalu buka di browser:
- **PC lokal**: `http://localhost:3000`
- **Teman 1 Wi-Fi (LAN)**: gunakan alamat `http://<IP-LAN>:3000` yang tampil di terminal atau tombol **Salin Link** di lobby.

Untuk mengubah port:
```powershell
$env:PORT = "8080"; cargo run
```

## Menjalankan Unit Test
```powershell
cargo test
```
