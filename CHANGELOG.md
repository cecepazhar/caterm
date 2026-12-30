# Changelog

Semua perubahan penting pada CATerm didokumentasikan dalam berkas ini.
Format mengacu pada [Keep a Changelog](https://keepachangelog.com/id/), dan proyek mematuhi [Semantic Versioning](https://semver.org/).

---

## [Unreleased] - v2.1.51

### Changed
- **CATerm Pro = serial number saja.** Login akun, Cloud Sync, Team, trial, kuota AI hosted, dan kartu langganan disembunyikan; 17 command Tauri-nya tidak lagi terdaftar (ditandai `HOLD(serial-v1)` di `lib.rs`, `build.rs`, `commands.rs`, dan dihapus dari `capabilities/default.json`). Layar kunci hanya membuka vault (tab Local/Cloud dihapus).
- **Harga di aplikasi:** satu serial lifetime **$29 / Rp 299.000** (Rupiah untuk antarmuka bahasa Indonesia), 1 perangkat, update gratis 2.x. Skema v5.1 (License Key bulanan/tahunan, langganan, Founder All-Package) disimpan di `HELD_PRICING`.
- **Cek lisensi hemat server:** `pro::sync()` hanya meminta token baru pada 7 hari terakhir masa token (`RENEW_WINDOW_SECS`); timer 6 jam dan panggilan `/health` server akun saat membuka Settings dihapus. Sesi akun dari versi lama dihapus secara lokal tanpa menghubungi API akun.
- Tombol **Beli serial** membuka halaman harga tanpa parameter akun; ProGate menampilkan harga sekali bayar dan tombol **Masukkan serial**.
- **Tugas Terjadwal disembunyikan.** Fitur ini mencatat "berhasil" tanpa menjalankan perintah apa pun, dan jadwalnya tidak pernah berjalan. Menu, halaman, dan 5 command-nya ditahan (`HOLD(scheduler)`); tugas yang sudah tersimpan tetap ada di vault.
- **Satu aplikasi CATerm untuk semua orang.** Gratis tanpa serial; memasukkan serial di Settings membuka fitur Pro tanpa memasang aplikasi lain. Lihat [ADR-0002](docs/adr-0002-single-app-distribution.md).
- **Build Community dari kode publik tidak meminta serial.** Form aktivasi di Settings diganti petunjuk ke aplikasi CATerm resmi. Serial yang sudah pernah diaktifkan di perangkat ini tetap bisa dilepas.
- **Ephemeral SSH Keys (Pro) disembunyikan** (`HOLD(ephemeral-keys)`). Versi lama membuat kunci yang tidak bisa dipakai login. Penggantinya memasang dan mencabut kunci di server lewat SSH, dan baru ditampilkan setelah lulus uji di server OpenSSH nyata.
- **Kode CATerm Pro pindah ke repo privat.** Security Suite (11 command), diagnostik jaringan (9 command `run_*`), dan Directory Sync (5 command) kini plugin Tauri `caterm-pro` milik aplikasi Pro. Repo ini membangun CATerm Community, dan fitur Cargo `pro`/`community` dihapus. Lihat `docs/adr-0001-pro-extension-point.md`.
- **Rilis dibangun dari repo privat.** `release.yml` dan `build-macos.yml` dihapus dari repo ini; tag `v*` di sini tidak lagi menerbitkan build. CI kini menyiapkan CAUI lewat `scripts/setup-caui.sh`, yang sebelumnya terlewat.

### Added
- **Dialog Dukung** di dalam aplikasi: SociaBuzz, Ko-fi, GitHub Sponsors, PayPal, GCC Payment, QRIS, Bank Jago Syariah, dan Bitcoin, semuanya dari `donation.json`.
- **Cadangan Otomatis (Pro)** di Settings → Backup: folder tujuan, jadwal (tiap N jam, harian, mingguan), dan jumlah cadangan yang disimpan. Berjalan selama aplikasi terbuka dan vault tidak terkunci; jadwal yang terlewat dijalankan sekali saat dibuka lagi. Menyalakan atau mengubahnya meminta master password.
- **Menu Vault** (sebelum Autentikasi 2FA): menyimpan sandi, API key, akses server, dan catatan rahasia. Mendukung field tambahan, Grup Kerja, tag, favorit, pencarian, pembuat sandi acak, riwayat 5 sandi terakhir, dan peringatan 14 hari sebelum kedaluwarsa.
- **Minta master password lagi** per item Vault. Diperiksa di backend untuk membuka, menyalin, mengubah, dan menghapus item, serta untuk mengekspor cadangan selama ada item yang dilindungi. Berlaku 5 menit untuk satu item.
- Rahasia yang disalin dari Vault dihapus dari clipboard setelah 30 detik. Di Windows dan macOS juga tidak masuk riwayat clipboard.
- Item Vault selalu ikut di cadangan terenkripsi, termasuk di edisi Free.
- Pesan "Lisensi perlu diperpanjang" (Settings dan ProGate) bila token habis saat offline, tombol **Perpanjang sekarang**, dan tanggal token berikutnya habis.
- Unit test jendela perpanjangan 7 hari dan sesi akun lama.

### Fixed
- **Menutup Local Terminal di Windows bisa membekukan semua terminal.** Terjadi bila terminal ditutup sebelum menjawab pertanyaan posisi kursor dari Windows, misalnya tepat setelah dibuka.
- **Mengganti master password merusak semua token 2FA.** Rahasia 2FA dienkripsi dengan kunci dari master password lama dan tidak ikut diperbarui, sehingga tampil `------`. Kini memakai kunci acak yang tidak bergantung pada master password; token lama dipindahkan otomatis saat password diganti.
- **Security Suite Pro tidak bisa dipakai:** 11 command `pro_*` (Blast Shield, Paste Sentinel, Laptop Posture, Integrity Tripwire, Ephemeral Keys, Jump Proxy, Docker Probe, Session Audit) terdaftar di handler tetapi tidak punya izin ACL, sehingga ditolak "not allowed by ACL". Kini izinnya ada di plugin `caterm-pro`.
- **Tes Koneksi memeriksa identitas server** sebelum mengirim password atau memakai kunci, sama seperti koneksi biasa. Sebelumnya server yang host key-nya berubah tetap menerima password.
- **Login dengan kunci SSH di Windows:** kunci dari vault membuat koneksi macet tanpa akhir, dan kunci Ed25519 tidak didukung. Penyebabnya backend WinCNG di `libssh2`; kini memakai OpenSSL seperti di OS lain. Host yang sudah dikenal tetap dicocokkan dengan jenis host key yang tersimpan.
- **Alat jaringan & keamanan Pro tidak lagi menampilkan angka karangan.** Nilai yang tidak terukur tampil sebagai "tidak terukur" atau pesan gagal, bukan angka bawaan. Audit TLS membaca sertifikat asli server (termasuk yang kedaluwarsa dan self-signed) dan menghitung sisa hari dari `notAfter`.
- Audit keamanan, benchmark, speed test, bufferbloat, MTU, matriks latensi, subnet sweep, watchdog, jump host, Docker probe, Laptop Posture, dan Integrity Tripwire hanya melaporkan hasil yang benar-benar diamati. Uji egress port 445/3306/5432/6379 kini ditandai dilewati karena tidak ada server ujinya.
- **Paste Sentinel (Pro) tidak lagi menutup aplikasi** saat rahasia yang terdeteksi memuat huruf non-ASCII, misalnya `é` di password dalam URL.
- **Daftar folder SFTP tidak lagi terpotong diam-diam:** bila koneksi putus saat folder dibaca, aplikasi menampilkan error, bukan sebagian isi folder.
- **Splash:** `splash_ready` / `splash_step` diizinkan ACL (sejak v2.1.49 ditolak diam-diam).

### Security
- Directory & Broadcast Sync (`plan_sync`, `execute_sync`, `start_watch`) kini memeriksa lisensi di backend (`require_pro()`), bukan hanya lewat ProGate. `stop_watch` / `list_watches` tetap bebas supaya watcher selalu bisa dihentikan.

---

## [v2.1.49] - 2026-12-16

### Added
- **Native splash window (port CAFramework)**: kartu splash terpisah, frameless, transparan, terpusat, always-on-top dan skip-taskbar — menampilkan logo, nama aplikasi, tagline, badge versi, progress bar merah, animasi ring/glow kanonik, footer "Cecep Azhar - Founder Fathforce Studio" + www.fathforce.com. Langkah boot (`splash_step`) dan sinyal siap (`splash_ready`) diteruskan dari `lib/boot.ts` ke jendela splash; jendela utama ditampilkan setelah minimal 1,2 dtk atau maksimal 3 dtk. In-page boot splash dipertahankan sebagai fallback/overlay.
- Argumen Chromium splash dan jendela utama disamakan (preferensi GPU tetap dihormati).

---

## [v2.1.48] - 2026-12-02

### Added
- **Auto-inject 2FA/TOTP untuk SSH (REQ-37)**: host dapat ditautkan ke entri 2FA di vault (`HostOptions.totp_entry_id`). Prompt keyboard-interactive "Verification code / OTP / token" dijawab dengan kode TOTP saat itu juga, prompt password dengan password. Login key/agent yang masih menuntut faktor kedua juga dijawab otomatis. Secret yang ditempel di form host kini tersimpan ke vault dan tertaut ke host (sebelumnya field tidak pernah disimpan).

### Fixed
- **Double-click Title Bar**: toggle maximize/restore kembali berfungsi. Drag jendela baru dimulai setelah pointer bergeser dan tidak pada klik kedua, sehingga `start_dragging` (Wayland) tidak lagi menelan `dblclick`. Handler bawaan `data-tauri-drag-region` dihapus agar tidak terjadi double-toggle.

---

## [v2.1.47] - 2026-11-26

### Fixed
- **Branding Installer NSIS**: `sidebar.bmp` dan `header.bmp` masih memakai logo lama; keduanya dibuat ulang dari ikon resmi CATerm (latar gelap, prompt `>_` merah).

---

## [v2.1.46] - 2026-11-25

### Added
- **Boot Splash + Progress**: Splash HTML/CSS inline (logo CATerm, cincin "bernapas", progress bar, label langkah boot en/id) yang tergambar di frame pertama, mengikuti pola CAPost. Progres nyata dari `lib/boot.ts` (cek vault, layout, font), minimal 0,9 dtk dan maksimal 3,5 dtk.
- **Perf Mode** (`lib/perfMode.ts`): animasi Ambient Glow dijeda saat jendela tidak fokus/minimize, statis saat akselerasi GPU off, dan mengikuti `prefers-reduced-motion`. `backdrop-blur` dimatikan saat GPU off (render software).
- **Ring Fokus Keyboard**: outline `:focus-visible` global untuk semua kontrol interaktif (kecuali textarea xterm).

### Changed
- **Jendela Selalu Maximized**: jendela dibuat tersembunyi di latar gelap, lalu di-maximize dan ditampilkan saat halaman (splash) selesai dimuat, sehingga tidak ada kilatan layar putih atau lompatan ukuran 1200x800. Membuka aplikasi kedua kali kini juga memulihkan jendela yang sedang minimize.
- **Startup Lebih Ringan**: AiChatPanel, FeedbackModal, CrashReportModal, dan AboutModal dimuat saat pertama dibuka (lazy). Pengecekan update ditunda 8 dtk setelah start.
- **Tutup Tab Terakhir → Hosts**: menutup semua tab sesi langsung membuka halaman Hosts, tidak lagi menampilkan layar "tidak ada sesi".
- **Keterbacaan**: teks 9–10px dinaikkan ke 11px (badge berukuran tetap dikecualikan).

### Fixed
- **i18n**: 75 teks hardcoded (Hosts, Groups, Tasks, 2FA, AI Skills, Hana AI, Network Audit, Ambient, dll.) dipindahkan ke namespace `ui.*` en/id, sehingga UI bahasa Inggris tidak lagi bercampur bahasa Indonesia.
- Tombol hapus aturan guardrail di AI Personas kini punya label aksesibilitas.

---

## [v2.1.44] - 2026-11-22

### Added
- **GCC License v2 (Ed25519 Signature)**: Transisi penuh dari HMAC legacy ke tanda tangan kriptografis asimetris Ed25519 (`key_version: 1`). Public key produksi `ac5b9954c8dc7648131e9682a90999de4d38a15deb00095eee4f6be9521e1dcf` ditanam langsung di biner aplikasi.
- **Device Deactivation Flow**: Menambahkan dukungan endpoint `POST /licenses/deactivate` untuk melepaskan ikatan perangkat Pro secara mandiri langsung dari aplikasi (tombol "Lepas perangkat ini" pada tab Settings).
- **Grace Period Offline 14 Hari**: Dukungan operasional penuh offline hingga 14 hari sebelum status otomatis turun ke Free tanpa mengunci data lokal pengguna.
- **Suite Regresi Lisensi Offline**: Menambahkan 6 unit test regresi komprehensif di `caterm-core/src/pro.rs` (boundary token expired, HWID mismatch, SKU mismatch, verifikasi signature rusak, clock rollback 300s, dan lifecycle offline grace).
- **Infrastruktur Local CI/CD Pipeline**:
  - `scripts/check-version-sync.sh`: Memvalidasi sinkronisasi 4 konfigurasi versi (`Cargo.toml` == `tauri.conf.json` == `package.json` == `package-lock.json`).
  - `scripts/ci.sh`: Eksekusi 5 tahap otomatis (`check-version-sync`, `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`, `svelte-check`).
  - `scripts/release.sh`: Skrip packaging rilis aman dengan proteksi fail-closed jika `TAURI_SIGNING_PRIVATE_KEY` belum diset.
  - `scripts/hooks/pre-push` & `scripts/install-hooks.sh`: Git hook opt-in pre-push.

### Changed
- **Device Limit Error Mapping**: Respons server `maximum device limit reached` kini dipetakan secara akurat ke kode translatable `DEVICE_LIMIT_EXCEEDED`.
- **Gating Fitur Cloud Sync & Team Space**: Diselaraskan dengan ketetapan D-3; Cloud Sync dan Team Space diberi label "Coming Soon (Q1 2027)" pada landing page dan dinonaktifkan secara aman saat aktivasi berbasis license key saja.
- **Pembersihan UI Lisensi**: Menghapus tombol "Owner Quick Unlock" yang menanam key di frontend.

### Fixed
- **Clippy Warnings Cleanup**: Menyelesaikan 57 peringatan clippy di seluruh workspace (`caterm-core`, `caterm-pro`, `caterm-cli`, `caterm-app`) tanpa suppress `#[allow]`.
- **Frontend Svelte Check**: Menyelesaikan diskrepansi tipe unik `Snippet` pada Svelte 5 / `@cecepazhar/caui` (0 errors pada `svelte-check`).
- **Audit String & Secret 100% Bersih**: Menghilangkan seluruh jejak rahasia, IP pribadi, dan secret lama dari biner rilis Linux (`.deb`, `.rpm`, `.AppImage`). Checksum `dist/SHA256SUMS.txt` tervalidasi.
