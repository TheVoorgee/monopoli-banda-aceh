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

Di VM:
```bash
docker run -d --name monopoli --restart unless-stopped \
  --memory 256m --read-only --cap-drop ALL --security-opt no-new-privileges \
  -p 3000:3000 monopoli-banda-aceh
```
```bash
curl http://localhost:3000/healthz
```
Jawabannya `ok`. Game tidak menulis file apa pun, jadi kontainer boleh `--read-only`.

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

## Perbarui
Kirim image baru seperti di atas, lalu di VM:
```bash
docker rm -f monopoli
```
Setelah itu ulangi `docker run`. Room hanya ada di memori, jadi perbarui saat tidak ada yang main.
