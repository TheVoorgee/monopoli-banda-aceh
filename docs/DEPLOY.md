# Menjalankan di VM sendiri

## Spesifikasi
| | Cukup untuk main | Kalau image juga di-build di VM |
|---|---|---|
| CPU | 1 vCPU | 2 vCPU |
| RAM | 512 MB sampai 1 GB | 2 GB atau lebih |
| Disk | 10 GB | 15 GB |
| Upload | 1 sampai 2 Mbps per meja berisi 6 orang | sama |

Hampir semuanya dipakai sistem operasi, bukan game. Hasil uji beban selama 60 detik dengan semua pemain tersambung:

| Meja penuh (6 orang) | RAM server | CPU (1 core) | Data keluar |
|---|---|---|---|
| 1 | 7,5 MB | 0,02% | 0,55 Mbps |
| 20 | 27 MB | 0,35% | 10,6 Mbps |
| 100 | 110 MB | 1,6% | 53 Mbps |

Kolom build adalah perkiraan, belum diukur.

## Pasang
Yang dibutuhkan di VM hanya Docker. Build di laptop supaya VM tetap kecil, lalu kirim image-nya (±2 MB). Laptop dan VM harus sama-sama x86_64.

```bash
docker build -t monopoli-banda-aceh .
```
```bash
docker save monopoli-banda-aceh | gzip | ssh USER@IP_VM 'gunzip | docker load'
```

Di VM, siapkan folder untuk menyimpan room lalu jalankan:
```bash
sudo install -d -o 1000 -g 1000 -m 700 /var/lib/monopoli/rooms
```
```bash
docker run -d --name monopoli --restart unless-stopped \
  --memory 256m --read-only --cap-drop ALL --security-opt no-new-privileges \
  -v /var/lib/monopoli/rooms:/data -e DATA_DIR=/data \
  -p 3000:3000 monopoli-banda-aceh
```
```bash
curl http://localhost:3000/healthz
```
Jawabannya `ok`. Game hanya menulis ke `DATA_DIR`, jadi sisa kontainer boleh `--read-only`. Folder itu harus bisa ditulis uid 1000; kalau tidak, game menolak menyala. Isinya termasuk token pemain, jadi jangan dibagikan. Tanpa `DATA_DIR`, room hilang saat server berhenti.

## Buka untuk teman di jaringan lain
Tidak perlu port forwarding di router. Pasang NetBird di VM, lalu:

1. Admin akun NetBird menyalakan **Settings → Clients → Peer Expose**.
2. Di VM, ganti PIN contoh dengan 6 digit milikmu:
   ```bash
   netbird expose 3000 --with-pin 123456 --with-name-prefix monopoli
   ```
3. Buka URL HTTPS yang muncul, buat room **dari URL itu**, lalu tekan **Salin link**. Teman memasukkan PIN, tanpa memasang apa pun.

Alamatnya hilang saat perintah dihentikan. Untuk alamat tetap, pakai dashboard seperti di [README](../README.md#lewat-netbird-reverse-proxy).

- Lalu lintas masuk lewat alamat NetBird milik VM, jadi jangan publish port hanya ke `127.0.0.1`.
- `netbird expose` gagal kalau **Block Inbound Connections** menyala di VM.

## Perbarui otomatis dari GitHub
Setiap merge ke `main` yang lolos CI diterbitkan ke `ghcr.io/thevoorgee/monopoli-banda-aceh`. VM mengecek setiap 5 menit dan memasangnya sendiri:

- Update ditunda selama masih ada room yang sedang dimainkan. Room berhenti menahan update setelah ditinggal semua pemain 10 menit, atau setelah 30 menit tidak ada pemain yang menekan apa pun walaupun tabnya terbuka. Permainannya tersimpan, jadi bisa dilanjutkan setelah update: halaman yang masih terbuka menyambung sendiri. Halaman depan menampilkan siapa yang sedang bermain, tanpa kode room.
- Lobby yang ditinggal kosong otomatis dihapus setelah 3 menit, permainan yang sudah selesai setelah 1 jam, dan permainan yang belum selesai setelah 24 jam.
- Kalau versi baru gagal menyala, versi sebelumnya dijalankan lagi.

Pasang sekali di VM, dari folder repo. Skripnya tidak ikut memperbarui diri, jadi ulangi langkah pertama kalau `deploy/monopoli-update` berubah:
```bash
sudo install -m 755 deploy/monopoli-update /usr/local/bin/
```
```bash
sudo install -m 644 deploy/monopoli-update.service deploy/monopoli-update.timer /etc/systemd/system/
```
```bash
sudo monopoli-update --force
```
```bash
sudo systemctl daemon-reload && sudo systemctl enable --now monopoli-update.timer
```

`--force` memasang versi terbaru sekarang juga, walaupun ada yang sedang main. Riwayatnya ada di `journalctl -u monopoli-update`, dan `sudo systemctl disable --now monopoli-update.timer` menghentikan update otomatis.

Package di GHCR harus publik supaya VM tidak perlu token. Pemilik repo mengaturnya sekali di **Package settings → Change visibility**.

Perubahan pada file di folder `deploy/` tidak ikut terpasang otomatis, jadi ulangi dua perintah `install` di atas.

## Mode Admin (`/admin`)
Untuk memantau siapa yang sedang main, mengeluarkan pemain, menutup room nyangkut, mengirim pengumuman, atau menyalakan mode maintenance sebelum update, buat file `/etc/default/monopoli` di VM:

```bash
sudo tee /etc/default/monopoli >/dev/null <<'EOF'
ADMIN_PASSWORD=ganti-dengan-password-kuat
EOF
sudo chmod 600 /etc/default/monopoli
sudo monopoli-update --force
```

Setelah itu buka `https://<alamat-server>/admin` dan masuk dengan password tersebut. Jika `ADMIN_PASSWORD` tidak diset, seluruh API admin otomatis nonaktif (`503`).

## Server Preview Terpisah (port 3001)
Supaya bisa langsung melihat versi terbaru meskipun server utama (port `3000`) sedang dipakai main, jalankan kontainer kedua khusus preview yang selalu langsung update (`FORCE_UPDATE=1`) dan tampil dengan badge **PREVIEW**:

```bash
sudo install -m 644 deploy/monopoli-preview.service deploy/monopoli-preview.timer /etc/systemd/system/
sudo systemctl daemon-reload
sudo systemctl enable --now monopoli-preview.timer
sudo systemctl start monopoli-preview.service
```

Opsional: buat `/etc/default/monopoli-preview` dengan `ADMIN_PASSWORD=...` jika ingin panel `/admin` juga aktif di server preview. Lalu ekspos port `3001` di NetBird dengan subdomain terpisah (misalnya `monopoli-preview`).

## Perbarui manual
Kirim image baru seperti di bagian Pasang, lalu di VM:
```bash
docker stop monopoli && docker rm monopoli
```
Setelah itu ulangi `docker run`. Pakai `docker stop`, bukan `docker rm -f`, supaya perubahan terakhir sempat tersimpan.
