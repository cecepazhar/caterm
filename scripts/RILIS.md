# Rilis tanpa GitHub Actions

Build di komputer sendiri, lalu unggah sebagai **draft** release.

## Sekali saja
- Pasang Node 22, Rust, Git, dan GitHub CLI (`gh auth login`).
- Linux (Fedora): `sudo dnf install webkit2gtk4.1-devel libappindicator-gtk3-devel librsvg2-devel patchelf openssl-devel`
- Windows: Visual Studio Build Tools (C++) dan WebView2.

## Setiap rilis
1. Naikkan versi, commit, push.
2. Aplikasi dengan auto-update (CATerm, CAMark): set kunci signing lebih dulu.
   - Linux/macOS: `export TAURI_SIGNING_PRIVATE_KEY="$(cat /path/kunci.key)"` dan `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`
   - PowerShell: `$env:TAURI_SIGNING_PRIVATE_KEY = Get-Content C:\path\kunci.key -Raw`
3. Cek: `node scripts/rilis.mjs v1.2.3 --cek`
4. Build saja: `node scripts/rilis.mjs v1.2.3`
5. Build dan unggah: `node scripts/rilis.mjs v1.2.3 --upload`
6. Ulangi langkah 5 di OS lain (mis. PC Windows) pada **commit yang sama**, satu per satu.
   File dan `latest.json` digabung ke draft yang sama.
7. Uji installer, baru tekan **Publish release**.

## Catatan
- Opsi: `--bundles deb,rpm,appimage`, `--target <triple>`.
- AppImage di Fedora bisa gagal saat strip; coba `NO_STRIP=true`.
- Paket Linux yang di-build di distro baru belum tentu jalan di distro lama (versi glibc).
- macOS butuh Mac. Tanpa Mac, rilis itu tidak berisi file macOS.
- Hasil build ada di `dist/rilis/<tag>/`.
