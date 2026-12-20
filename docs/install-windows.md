# Memasang CATerm di Windows

Installer Windows CATerm **belum ditandatangani** (code signing Authenticode). Sertifikatnya dibeli dari hasil penjualan awal CATerm Pro. Sampai saat itu, Windows SmartScreen menampilkan peringatan. Ini wajar untuk aplikasi baru tanpa tanda tangan, bukan tanda bahwa file rusak. Periksa SHA256 dulu supaya Anda yakin file yang diunduh sama persis dengan yang kami rilis.

## 1. Unduh dari sumber resmi

Ambil installer (`.exe` atau `.msi`) **dan** `SHA256SUMS.txt` dari halaman [GitHub Releases](https://github.com/cecepazhar/caterm/releases) versi yang sama.

## 2. Periksa SHA256

Buka PowerShell di folder unduhan:

```powershell
Get-FileHash .\CATerm_2.1.50_x64-setup.exe -Algorithm SHA256
```

Bandingkan nilai `Hash` (huruf besar/kecil tidak berpengaruh) dengan baris nama file yang sama di `SHA256SUMS.txt`. **Kalau berbeda, jangan jalankan file itu.** Unduh ulang, dan bila tetap berbeda, laporkan lewat GitHub Issues.

## 3. Lewati SmartScreen

1. Jalankan installer. Muncul "Windows protected your PC".
2. Klik **More info** (Info selengkapnya).
3. Pastikan nama aplikasinya CATerm, lalu klik **Run anyway** (Tetap jalankan).

Langkah ini hanya perlu dilakukan sekali per versi.

## 4. Aktifkan CATerm Pro (opsional)

Buka **Settings → Pro & Lisensi**, masukkan serial number dari email pembelian, lalu klik **Aktivasi**. Satu serial berlaku untuk satu perangkat. Untuk pindah komputer, klik **Lepas perangkat ini** di komputer lama selagi online.
