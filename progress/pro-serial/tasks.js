// Sumber data tunggal untuk dashboard progres (index.html di folder ini).
// Claude memperbarui file ini setiap kali sebuah langkah selesai; dashboard membacanya ulang tiap 60 detik.
//
// Status task : todo | doing | waiting (menunggu keputusan/izin) | blocked (terhalang task lain) | done
// Pemilik     : claude | anda
// Langkah     : ['teks', true] = selesai, ['teks'] = belum
// Penanda kode yang ditahan (akun, Cloud Sync, Team): HOLD(serial-v1)
window.CATERM_PROGRESS = {
  project: 'CATerm Pro: peluncuran serial number',
  version: 'v2.1.49 → v2.1.50',
  updatedAt: '2026-12-20T19:45:00+07:00',
  updatedBy: 'Claude',
  summary:
    'CATerm Pro dijual sebagai serial sekali beli (1 serial = 1 device) tanpa akun, langganan, maupun telemetri. Kode Pro pindah ke repo privat; Community tetap MIT di repo publik.',

  decisions: [
    { id: 'D1', title: 'Serial asli di STATUS.md', value: 'Disamarkan menjadi CATM99-XXXXXX-X.', date: '2026-12-20' },
    { id: 'D2', title: 'Lokasi dan lisensi kode Pro', value: 'Dua repo: caterm publik (MIT) + repo privat untuk Pro, termasuk 9 fitur jaringan Pro yang sekarang ada di caterm-core.', date: '2026-12-20' },
    { id: 'D3', title: 'Model jual', value: 'Hanya serial number, dijual di luar aplikasi. Tanpa akun, langganan, dan telemetri. Login akun, Cloud Sync, dan Team dikomentari dan disembunyikan.', date: '2026-12-20' },
    { id: 'D4', title: 'Cek lisensi', value: 'Token 30 hari, diperpanjang saat aplikasi dibuka dalam 7 hari terakhir. Pindah lewat dashboard berlaku setelah token lama habis; lepas dari aplikasi berlaku langsung.', date: '2026-12-20' },
    { id: 'D5', title: 'Masa update', value: 'Gratis seumur hidup untuk 2.x; 3.x dijual sebagai upgrade berdiskon.', date: '2026-12-20' },
    { id: 'D6', title: 'Harga', value: 'Rp 299rb / $29 (harga perkenalan). Bertabrakan dengan skema harga v5.1, lihat Q1.', date: '2026-12-20' },
    { id: 'D7', title: 'Code signing Windows', value: 'Ditunda; sertifikat OV dibeli dari hasil penjualan awal.', date: '2026-12-20' }
  ],

  openQuestions: [
    {
      id: 'Q1',
      title: 'Harga baru vs skema harga v5.1 di pricing.ts',
      owner: 'anda',
      blocks: ['T0.5', 'T4.1', 'T4.2', 'T4.4', 'T4.7'],
      detail:
        'frontend/src/lib/pro/pricing.ts (v5.1, merujuk "0 - Bussines Plan/08-pricing/01-master-pricing-strategy.md" di luar repo) sudah berisi: License Key 1 device lifetime $9,9 / yearly $6,9 / monthly $1,9; langganan $10/bln atau $120/thn (5 device); Founder All-Package $129-139 (CATerm + CAMark + CAShell, 7 device); gateway USD = Creem; Rupiah dijual lewat Shopee. D6 (Rp 299rb / $29) tiga kali lipat License Key lifetime $9,9. Rekomendasi Rp 299rb / $29 dibuat sebelum skema ini ditemukan.',
      recommendation:
        'Putuskan satu harga lifetime untuk CATerm saja; tahan opsi yearly/monthly dan langganan; tentukan nasib Founder All-Package secara terpisah karena mencakup produk lain.'
    },
    {
      id: 'Q2',
      title: 'Pengguna lama yang sudah login akun atau berlangganan',
      owner: 'anda',
      blocks: ['T0.6', 'T1.3'],
      detail:
        'pricing.ts dan pricingUrl() menunjukkan alur langganan lewat akun pernah ada (Creem). Kalau ada pelanggan aktif, menyembunyikan login akun membuat mereka kehilangan Pro.',
      recommendation:
        'Cek jumlah akun Pro dan langganan aktif di GCC/Creem. Kalau ada, beri serial lifetime pengganti sebelum rilis v2.1.50.'
    },
    {
      id: 'Q3',
      title: 'Nama repo privat dan cara build Pro mengambil kode publik',
      owner: 'anda',
      blocks: ['T3.1', 'T3.5'],
      detail:
        'Repo privat harus bergantung pada repo publik, bukan sebaliknya, supaya orang lain tetap bisa membangun Community dari kode publik.',
      recommendation:
        'Repo privat cecepazhar/caterm-pro dengan repo publik sebagai git submodule di folder oss/. Frontend, tauri.conf.json, dan crate publik dipakai langsung tanpa salin.'
    }
  ],

  phases: [
    {
      id: 'P0',
      title: 'Persiapan dan pengamanan',
      goal: 'Bereskan hal mendesak dan keputusan yang menghalangi fase lain.',
      tasks: [
        {
          id: 'T0.0',
          title: 'Tetapkan model jual (7 keputusan)',
          owner: 'anda',
          status: 'done',
          priority: 'tinggi',
          why: 'Semua fase bergantung pada model jual, cara cek lisensi, harga, dan lokasi kode Pro.',
          files: ['~/.claude/projects/C--Product-caterm/memory/caterm-pro-sales-model.md'],
          steps: [
            ['Jawab 7 pertanyaan keputusan satu per satu', true],
            ['Simpan keputusan ke memori Claude', true]
          ],
          acceptance: ['D1-D7 tercatat di panel Keputusan.'],
          verify: [],
          dependsOn: []
        },
        {
          id: 'T0.1',
          title: 'Samarkan serial asli di STATUS.md',
          owner: 'claude',
          status: 'done',
          priority: 'tinggi',
          why: 'Repo publik. Serial asli CATM99-W8****-9 tertulis di STATUS.md (perubahan belum di-commit). Kalau ikut ter-push, siapa pun bisa membacanya.',
          files: ['STATUS.md:27', 'STATUS.md:45', 'progress/pro-serial/tasks.js'],
          steps: [
            ['Pastikan serial belum pernah masuk riwayat git (git log --all -S): hasilnya tidak ada', true],
            ['Ganti CATM99-W8****-9 menjadi CATM99-XXXXXX-X di STATUS.md:27', true],
            ['Ganti CATM99-W8****-9 menjadi CATM99-XXXXXX-X di STATUS.md:45', true],
            ['Cari sisa kemunculan di seluruh repo; kunci dummy di pro.rs (CATM99-AAAAAA-9, CATM99-ABCDEF-9) aman dibiarkan', true],
            ['Samarkan juga serial di file data dashboard ini (tasks.js, belum dilacak git)', true]
          ],
          notes: 'Selesai 20 Des. git grep "CATM99-" kini hanya menemukan CATM99-XXXXXX-X, kunci dummy test di pro.rs, dan placeholder CATM99-R64108-3 di Settings (lihat T0.2 dan T1.5).',
          acceptance: ['git grep "CATM99-" hanya menemukan CATM99-XXXXXX-X dan kunci dummy test di pro.rs.', 'Catatan bahwa aktivasi serial sudah diverifikasi end-to-end tetap ada.'],
          verify: ['git grep -n "CATM99-"'],
          dependsOn: []
        },
        {
          id: 'T0.2',
          title: 'Cabut serial uji CATM99-W8****-9 di GCC',
          owner: 'anda',
          status: 'todo',
          priority: 'sedang',
          why: 'Serial uji ber-tier lifetime sempat tertulis di file kerja. Mencabutnya menutup risiko jika file itu pernah tersalin ke tempat lain.',
          files: ['Dashboard GCC (gcc.fathforce.com)'],
          steps: [
            ['Buka dashboard lisensi GCC dan cari serial CATM99-W8****-9'],
            ['Nonaktifkan atau cabut serial tersebut'],
            ['Pastikan /licenses/verify untuk serial itu mengembalikan valid = false'],
            ['Cek apakah CATM99-R64108-3 (placeholder di Settings, sudah ada di riwayat git publik) serial asli; kalau ya, cabut juga']
          ],
          acceptance: ['Serial uji tidak bisa dipakai untuk aktivasi baru.', 'Placeholder di Settings dipastikan bukan serial aktif.'],
          verify: [],
          dependsOn: []
        },
        {
          id: 'T0.3',
          title: 'Perbaiki arch test splash_ready / splash_step',
          owner: 'claude',
          status: 'done',
          priority: 'tinggi',
          why: 'Test tauri_command_registry_build_script_and_acl_agree gagal sejak commit 9bc5669: command splash terdaftar di lib.rs tetapi tidak ada di daftar COMMANDS build.rs dan ACL. Akibatnya di aplikasi, panggilan splash_step/splash_ready dari jendela utama ditolak ACL (dan ditelan diam-diam oleh lib/boot.ts). Fase 1 mengubah daftar yang sama, jadi test ini harus hijau dulu.',
          files: ['crates/caterm-app/src/lib.rs:221-222', 'crates/caterm-app/build.rs:10-12 (COMMANDS)', 'crates/caterm-app/capabilities/default.json:10-11', 'crates/caterm-app/permissions/autogenerated/splash_ready.toml (baru, hasil build)', 'crates/caterm-app/permissions/autogenerated/splash_step.toml (baru, hasil build)', 'crates/caterm-core/tests/arch.rs:254'],
          steps: [
            ['Jalankan test arch dan baca pesan gagalnya: ["splash_ready", "splash_step"] tidak ada di COMMANDS build.rs', true],
            ['Tambahkan "splash_ready" dan "splash_step" ke COMMANDS di build.rs', true],
            ['Tambahkan izin allow-splash-ready dan allow-splash-step ke capability jendela yang memakainya (default.json, jendela main)', true],
            ['Jalankan ulang test arch sampai 5/5 lulus', true],
            ['Clippy -D warnings untuk caterm-core dan caterm-app hijau (build.rs Tauri menerima izin baru)', true]
          ],
          acceptance: ['cargo test -p caterm-core --test arch: 5 lulus, 0 gagal.', 'Splash window tetap tampil saat aplikasi dibuka (dicek visual di T1.9).'],
          verify: ['cargo test -p caterm-core --test arch'],
          dependsOn: [],
          notes: 'Selesai 20 Des. Dibuktikan dua arah: dengan versi HEAD kedua file, test gagal menyebut splash_ready dan splash_step; dengan perbaikan, 5/5 lulus. Uji visual splash di aplikasi belum dilakukan dan dimasukkan ke T1.9.'
        },
        {
          id: 'T0.4',
          title: 'Commit pekerjaan require_pro (Blocker #1)',
          owner: 'claude',
          status: 'done',
          priority: 'tinggi',
          why: '12 file berubah dan belum di-commit (+283 / -25): guard require_pro() di 9 command run_*, AI hosted, dan 11 command Security Suite, plus arch test pro_only_tauri_commands_check_the_licence_in_backend. Ditambah perbaikan T0.1 (STATUS.md) dan T0.3 (build.rs, default.json, 2 file izin baru).',
          files: ['crates/caterm-core/src/pro.rs', 'crates/caterm-app/src/commands.rs', 'crates/caterm-app/src/commands/pro_security.rs', 'crates/caterm-app/src/lib.rs', 'crates/caterm-core/src/network_audit.rs', 'crates/caterm-core/tests/arch.rs', 'crates/caterm-pro/src/docker_probe.rs', 'crates/caterm-pro/src/laptop_audit.rs', 'frontend/src/lib/i18n/locales/en.ts', 'frontend/src/lib/i18n/locales/id.ts', 'README.md', 'STATUS.md', 'crates/caterm-app/build.rs (T0.3)', 'crates/caterm-app/capabilities/default.json (T0.3)', 'crates/caterm-app/permissions/autogenerated/splash_ready.toml (T0.3)', 'crates/caterm-app/permissions/autogenerated/splash_step.toml (T0.3)'],
          steps: [
            ['Tinjau ulang diff semua file: tidak ada serial asli, secret, atau sisa debug; dua celah ditemukan (T0.7, T0.8)', true],
            ['Jalankan cargo clippy -D warnings untuk caterm-core dan caterm-app: hijau (20 Des, 07.59)', true],
            ['Jalankan cargo test -p caterm-core --lib pro: 40 lulus, 0 gagal (20 Des, 08.01)', true],
            ['cargo fmt --check: satu selisih format di arch.rs diperbaiki; arch test tetap 5/5', true],
            ['Minta izin commit kepada Anda: disetujui', true],
            ['Commit di branch main tanpa push: 142716a', true]
          ],
          acceptance: ['Commit berisi guard require_pro, tanpa serial asli.', 'Clippy dan test pro hijau.'],
          verify: ['git show --stat 142716a'],
          dependsOn: ['T0.1', 'T0.3'],
          notes: 'Commit 142716a (16 file, +311 / -25), belum di-push. Tidak ikut: .claude/launch.json, HANDOFF-pro-readiness.md, folder progress/.'
        },
        {
          id: 'T0.5',
          title: 'Putuskan harga baru vs skema harga v5.1',
          owner: 'anda',
          status: 'waiting',
          priority: 'tinggi',
          why: 'Lihat Q1. Teks harga di aplikasi, website, dan dokumen tidak bisa diubah sebelum ini diputuskan.',
          files: ['frontend/src/lib/pro/pricing.ts', '0 - Bussines Plan/08-pricing/01-master-pricing-strategy.md (di luar repo)'],
          steps: [
            ['Baca ringkasan Q1', true],
            ['Tetapkan harga lifetime CATerm (Rp dan USD)', true],
            ['Tetapkan nasib License Key yearly/monthly, langganan, dan Founder All-Package', true],
            ['Tetapkan kanal jual Rupiah (Shopee?) dan USD (Creem?)'],
            ['Perbarui dokumen master pricing di luar repo']
          ],
          acceptance: ['Satu tabel harga final yang menjadi acuan P4.'],
          verify: [],
          dependsOn: []
        },
        {
          id: 'T0.6',
          title: 'Cek pengguna lama yang login akun atau berlangganan',
          owner: 'anda',
          status: 'waiting',
          priority: 'tinggi',
          why: 'Lihat Q2. Menyembunyikan login akun akan memutus akses Pro mereka.',
          files: ['Dashboard GCC', 'Dashboard Creem'],
          steps: [
            ['Hitung akun Pro aktif dan langganan aktif', true],
            ['Jika ada: siapkan serial lifetime pengganti untuk masing-masing', true],
            ['Jika ada: kirim pemberitahuan sebelum v2.1.50 dirilis', true],
            ['Hentikan penjualan langganan di Creem']
          ],
          acceptance: ['Tidak ada pelanggan berbayar yang kehilangan Pro tanpa pengganti.'],
          verify: [],
          dependsOn: []
        },
        {
          id: 'T0.7',
          title: 'Guard backend untuk Directory & Broadcast Sync',
          owner: 'claude',
          status: 'done',
          priority: 'tinggi',
          why: 'Ditemukan saat meninjau diff T0.4. Directory & Broadcast Sync adalah fitur Pro di UI (ProGate), tetapi plan_sync, execute_sync, dan start_watch di backend tidak memanggil require_pro(). Celah blocker #1 yang sama: frontend yang dimodifikasi tetap bisa memakainya.',
          files: ['crates/caterm-app/src/commands.rs:960-990 (plan_sync, execute_sync, start_watch)', 'frontend/src/routes/sftp/+page.svelte:2432 (ProGate)', 'crates/caterm-core/tests/arch.rs:345 (pro_only_tauri_commands_check_the_licence_in_backend)'],
          steps: [
            ['Pastikan daftar command Directory Sync yang Pro (stop_watch dan list_watches sebaiknya tetap bebas supaya watcher selalu bisa dihentikan)'],
            ['Tambahkan caterm_core::pro::require_pro()? di awal plan_sync, execute_sync, start_watch'],
            ['Perluas arch test supaya command ini wajib memanggil require_pro()'],
            ['Jalankan arch test, test pro, dan clippy -D warnings']
          ],
          acceptance: ['Tanpa lisensi, ketiga command mengembalikan PRO_REQUIRED.', 'Arch test gagal bila guard dihapus.'],
          verify: ['cargo test -p caterm-core --test arch', 'cargo clippy -p caterm-core -p caterm-app --all-targets -- -D warnings'],
          dependsOn: []
        },
        {
          id: 'T0.8',
          title: 'Izin ACL untuk 11 command Security Suite',
          owner: 'claude',
          status: 'todo',
          priority: 'tinggi',
          why: 'Ditemukan saat meninjau diff T0.4. commands_pro_security::* terdaftar di handler dan dipanggil frontend (api/proSecurity.ts), tetapi tidak ada di build.rs COMMANDS maupun default.json. Menurut komentar build.rs, panggilan seperti ini gagal saat runtime dengan "not allowed by ACL", jadi fitur Security Suite kemungkinan tidak jalan bagi pembeli. Arch test tidak menangkapnya karena hanya membaca baris commands::.',
          files: ['crates/caterm-app/build.rs (COMMANDS)', 'crates/caterm-app/capabilities/default.json', 'crates/caterm-app/src/lib.rs:373-394', 'crates/caterm-core/tests/arch.rs:254', 'frontend/src/lib/api/proSecurity.ts'],
          steps: [
            ['Buktikan dulu di aplikasi Pro bahwa satu command Security Suite ditolak ACL', true],
            ['Perluas arch test supaya ikut membaca commands_pro_security::', true],
            ['Tambahkan 11 command ke COMMANDS dan izin allow-* ke default.json', true],
            ['Pastikan build Community (tanpa feature pro) tetap lolos dengan izin untuk command yang tidak terdaftar', true],
            ['Uji di aplikasi Pro: satu fitur Security Suite berjalan']
          ],
          acceptance: ['Fitur Security Suite berjalan di build Pro.', 'Arch test memeriksa command Security Suite.'],
          verify: ['cargo test -p caterm-core --test arch', 'cargo build -p caterm-app --no-default-features --features community'],
          dependsOn: [],
          notes: 'Di Fase 3 command ini pindah ke plugin dengan izinnya sendiri, tetapi selama v2.1.50 masih satu repo, perbaikan ini tetap diperlukan.'
        }
      ]
    },

    {
      id: 'P1',
      title: 'Fokus serial: tahan akun, Cloud Sync, Team',
      goal: 'Login akun, Cloud Sync, Team, trial, dan kuota AI hosted dikomentari dan disembunyikan; yang tersisa hanya aktivasi serial.',
      tasks: [
        {
          id: 'T1.1',
          title: 'Tetapkan penanda dan daftar command yang ditahan',
          owner: 'claude',
          status: 'done',
          priority: 'tinggi',
          why: 'Kode yang ditahan harus mudah dicari dan dipulihkan nanti, bukan dihapus.',
          files: ['crates/caterm-app/src/lib.rs:349-378', 'crates/caterm-app/build.rs:154-178'],
          steps: [
            ['Pakai penanda komentar HOLD(serial-v1) di semua kode yang ditahan'],
            ['Tahan 17 command: pro_register, pro_resend_verification, pro_forgot_password, pro_login, pro_commit_pending, pro_sync_vault, pro_start_trial, pro_account, pro_revoke_device, pro_team, pro_team_invite, pro_team_cancel_invite, pro_team_remove_member, pro_team_accept, pro_team_decline, pro_team_leave, pro_ai_usage'],
            ['Tetap aktif: pro_status, pro_activate_license, pro_sync (perpanjang token serial), pro_logout (lepas device), pro_server_available (hanya di layar aktivasi)'],
            ['Catat daftar ini di komentar kepala blok pro_* di lib.rs']
          ],
          acceptance: ['Daftar ditahan dan daftar aktif tertulis di kode.'],
          verify: ['git grep -n "HOLD(serial-v1)"'],
          dependsOn: ['T0.3']
        },
        {
          id: 'T1.2',
          title: 'Backend: komentari registrasi 17 command',
          owner: 'claude',
          status: 'done',
          priority: 'tinggi',
          why: 'Selama command masih terdaftar, frontend yang dimodifikasi tetap bisa memanggil login akun atau Cloud Sync.',
          files: ['crates/caterm-app/src/lib.rs (generate_handler)', 'crates/caterm-app/build.rs (COMMANDS)', 'crates/caterm-app/capabilities/default.json', 'crates/caterm-app/src/commands.rs:880, :1022-1140'],
          steps: [
            ['Komentari 17 entri di generate_handler! (lib.rs)'],
            ['Komentari 17 entri yang sama di COMMANDS (build.rs)'],
            ['Hapus atau komentari izin allow-* yang sesuai di capabilities/default.json'],
            ['Komentari fungsi pembungkusnya di commands.rs dengan penanda HOLD(serial-v1)'],
            ['Fungsi akun di caterm-core/src/pro.rs dibiarkan (pub, tidak terjangkau dari IPC) supaya test lama tetap jalan'],
            ['Jalankan arch test: registry, build.rs, dan ACL harus sama']
          ],
          acceptance: ['17 command tidak bisa dipanggil dari frontend.', 'Arch test 5/5 lulus.', 'Clippy -D warnings hijau.'],
          verify: ['cargo test -p caterm-core --test arch', 'cargo clippy -p caterm-core -p caterm-app --all-targets -- -D warnings'],
          dependsOn: ['T1.1']
        },
        {
          id: 'T1.3',
          title: 'Core: putus jalur akun di pro::sync()',
          owner: 'claude',
          status: 'done',
          priority: 'sedang',
          why: 'pro::sync() memanggil /license/heartbeat akun bila refresh_token tersimpan. Pengguna lama yang dulu login akan terus menghubungi server akun.',
          files: ['crates/caterm-core/src/pro.rs:1201-1213', 'crates/caterm-core/src/pro.rs:1271 (refresh_license_key)'],
          steps: [
            ['Tunggu jawaban Q2 / T0.6 tentang pengguna lama'],
            ['Jadikan sync() hanya jalur serial; cabang akun diberi HOLD(serial-v1)'],
            ['Tentukan perilaku sisa sesi akun lama: hapus sesi lokal dan tampilkan ajakan memasukkan serial'],
            ['Tambah unit test: sesi akun lama tidak memicu request akun']
          ],
          acceptance: ['Tidak ada request ke /auth/* atau /license/heartbeat dari build v2.1.50.'],
          verify: ['cargo test -p caterm-core --lib pro'],
          dependsOn: ['T0.6', 'T1.2']
        },
        {
          id: 'T1.4',
          title: 'Frontend LockScreen: sembunyikan login Pro',
          owner: 'claude',
          status: 'done',
          priority: 'tinggi',
          why: 'Layar kunci menampilkan form login akun Pro (ProLoginForm) sebelum vault dibuka.',
          files: ['frontend/src/lib/components/LockScreen.svelte:17-20 (import)', 'frontend/src/lib/components/LockScreen.svelte:89-98 (proAccount, handleProSignedIn)', 'frontend/src/lib/components/LockScreen.svelte:104-107 (isProUser)'],
          steps: [
            ['Komentari import ProLoginForm dan tipe ProAccount'],
            ['Komentari state proAccount dan handleProSignedIn'],
            ['Ubah isProUser menjadi pro.isPro saja'],
            ['Komentari markup ProLoginForm di template'],
            ['Pastikan lencana Pro di avatar tetap muncul untuk serial aktif']
          ],
          acceptance: ['Layar kunci tidak menampilkan input email/password Pro.', 'Lencana Pro tetap benar.'],
          verify: ['cd frontend && npm run check'],
          dependsOn: ['T1.1']
        },
        {
          id: 'T1.5',
          title: 'Frontend Settings: sembunyikan akun, Team, langganan, trial',
          owner: 'claude',
          status: 'done',
          priority: 'tinggi',
          why: 'Halaman Settings memuat bagian Akun GCC Cloud Hub, panel Team, kartu langganan bulanan/tahunan, tombol trial, dan dialog login kedua.',
          files: ['frontend/src/routes/settings/+page.svelte:30-35 (import)', ':125 (syncPro)', ':171 (proAccount)', ':657-681 (Akun GCC Cloud Hub)', ':874 (ProTeamPanel)', '~:1054-1100 (kartu langganan)', '~:1100-1125 (tombol trial)', ':1458 (ProLoginForm dialog)'],
          steps: [
            ['Komentari bagian Akun GCC Cloud Hub (:657-681)'],
            ['Komentari ProTeamPanel (:874) beserta handler-nya'],
            ['Komentari kartu langganan bulanan/tahunan (~:1054-1100)'],
            ['Komentari tombol trial (~:1100-1125)'],
            ['Komentari dialog ProLoginForm kedua (:1458)'],
            ['Komentari import dan pemanggilan proStartTrial, proAccount, proRevokeDevice, proSyncVault'],
            ['Pertahankan bagian serial (~:1000-1050): input, Aktifkan, status, Lepas perangkat ini'],
            ['Ganti placeholder "e.g. CATM99-R64108-3" (:625, :1009) dengan contoh yang jelas palsu, mis. CATM99-XXXXXX-X']
          ],
          acceptance: ['Settings → Pro hanya berisi input serial, status lisensi, dan tombol lepas perangkat.'],
          verify: ['cd frontend && npm run check'],
          dependsOn: ['T1.1']
        },
        {
          id: 'T1.6',
          title: 'Frontend store dan API: lepas pemanggilan yang ditahan',
          owner: 'claude',
          status: 'done',
          priority: 'tinggi',
          why: 'Store memanggil proSyncVault saat vault dibuka dan tiap 6 jam; API wrapper untuk 17 command masih ada.',
          files: ['frontend/src/lib/stores/pro.svelte.ts:96-113', 'frontend/src/lib/api/pro.ts'],
          steps: [
            ['Komentari proSyncVault di onVaultUnlocked (:107) dan di timer (:111)'],
            ['Komentari cabang status.signedIn yang hanya relevan untuk akun'],
            ['Komentari wrapper 17 command di api/pro.ts dengan HOLD(serial-v1) supaya npm run check menangkap pemanggil yang tersisa'],
            ['Perbaiki pemanggil yang tersisa sampai npm run check 0 error']
          ],
          acceptance: ['Tidak ada pemanggilan command yang ditahan dari frontend.', 'npm run check: 0 error.'],
          verify: ['cd frontend && npm run check'],
          dependsOn: ['T1.4', 'T1.5']
        },
        {
          id: 'T1.7',
          title: 'Tandai komponen yang tidak dipakai',
          owner: 'claude',
          status: 'done',
          priority: 'rendah',
          why: 'ProLoginForm.svelte dan ProTeamPanel.svelte disimpan untuk nanti, tidak dihapus.',
          files: ['frontend/src/lib/components/ProLoginForm.svelte', 'frontend/src/lib/components/ProTeamPanel.svelte'],
          steps: [
            ['Tambah komentar kepala HOLD(serial-v1) di kedua komponen'],
            ['Pastikan keduanya tidak di-import di mana pun (tidak ikut bundle)']
          ],
          acceptance: ['Kedua komponen tidak muncul di build produksi.'],
          verify: ['git grep -n "ProLoginForm\\|ProTeamPanel" frontend/src'],
          dependsOn: ['T1.6']
        },
        {
          id: 'T1.8',
          title: 'Teks UI: hapus sebutan akun, Sync, Team di layar yang tetap tampil',
          owner: 'claude',
          status: 'done',
          priority: 'sedang',
          why: 'Kunci i18n dibiarkan, tetapi layar yang tetap tampil tidak boleh menjanjikan akun, sinkronisasi, tim, atau langganan.',
          files: ['frontend/src/lib/i18n/locales/en.ts', 'frontend/src/lib/i18n/locales/id.ts', 'frontend/src/lib/components/ProGate.svelte'],
          steps: [
            ['Daftar semua teks yang tampil di Settings → Pro, ProGate, dan layar kunci'],
            ['Ganti teks yang menyebut akun, Cloud Sync, Team, trial, atau langganan (en dan id)'],
            ['Biarkan kunci i18n lama yang tidak lagi dipakai, beri komentar HOLD(serial-v1)']
          ],
          acceptance: ['Tidak ada janji akun/Sync/Team/langganan di layar yang tampil.', 'Teks en dan id setara.'],
          verify: ['cd frontend && npm run check'],
          dependsOn: ['T1.5']
        },
        {
          id: 'T1.9',
          title: 'Verifikasi Fase 1',
          owner: 'claude',
          status: 'todo',
          priority: 'tinggi',
          why: 'Memastikan aplikasi tetap jalan tanpa jalur akun.',
          files: [],
          steps: [
            ['npm run check: 0 error', true],
            ['cargo clippy -D warnings: hijau', true],
            ['Arch test: 5/5', true],
            ['cargo test -p caterm-core --lib pro: lulus', true],
            ['Jalankan aplikasi: layar kunci tanpa login, Settings → Pro hanya serial'],
            ['Aktivasi serial uji baru tetap berhasil'],
            ['Cek splash (dari T0.3): langkah boot tampil di kartu splash dan jendela utama muncul begitu siap']
          ],
          acceptance: ['Semua pemeriksaan di atas lulus dan dilaporkan apa adanya.'],
          verify: ['cd frontend && npm run check', 'cargo clippy -p caterm-core -p caterm-app --all-targets -- -D warnings', 'cargo test -p caterm-core --test arch', 'cargo test -p caterm-core --lib pro'],
          dependsOn: ['T1.2', 'T1.6', 'T1.8']
        }
      ]
    },

    {
      id: 'P2',
      title: 'Cek lisensi 30 hari, hemat server',
      goal: 'Rata-rata satu request per device per bulan; pindah device mengikuti aturan D4.',
      tasks: [
        {
          id: 'T2.1',
          title: 'Core: jendela perpanjangan 7 hari di pro::sync()',
          owner: 'claude',
          status: 'done',
          priority: 'tinggi',
          why: 'Keputusan ditaruh di Rust supaya frontend yang dimodifikasi tidak bisa membanjiri server, dan bisa diuji tanpa jaringan.',
          files: ['crates/caterm-core/src/pro.rs:1201 (sync)', 'crates/caterm-core/src/pro.rs:1271 (refresh_license_key)'],
          steps: [
            ['Tambah konstanta RENEW_WINDOW_SECS = 7 x 24 x 3600'],
            ['Tambah fungsi murni needs_renewal(exp, now) -> bool'],
            ['Di sync(): jika token valid dan sisa > 7 hari, kembalikan status tanpa request'],
            ['Jika sisa <= 7 hari atau token habis: panggil /licenses/verify seperti sekarang'],
            ['Unit test: sisa > 7 hari (tanpa request), sisa <= 7 hari (request), habis (request), tanpa lisensi (tanpa request)'],
            ['Pastikan tetap jalan dengan token 14 hari yang sekarang (perpanjang mulai hari ke-7)']
          ],
          acceptance: ['Membuka aplikasi berkali-kali di luar jendela 7 hari tidak mengirim request.', 'Test baru lulus.'],
          verify: ['cargo test -p caterm-core --lib pro'],
          dependsOn: ['T1.2']
        },
        {
          id: 'T2.2',
          title: 'Frontend: hapus timer 6 jam dan cek server saat unlock',
          owner: 'claude',
          status: 'done',
          priority: 'tinggi',
          why: 'Sekarang aplikasi mengirim request tiap 6 jam (SYNC_INTERVAL_MS) dan memanggil checkProServer setiap vault dibuka.',
          files: ['frontend/src/lib/stores/pro.svelte.ts:17 (SYNC_INTERVAL_MS)', 'frontend/src/lib/stores/pro.svelte.ts:96-113 (onVaultUnlocked)', 'frontend/src/lib/stores/pro.svelte.ts:62-69 (checkProServer)'],
          steps: [
            ['Hapus setInterval dan konstanta SYNC_INTERVAL_MS'],
            ['Panggil syncPro() sekali saat vault dibuka; core yang memutuskan perlu request atau tidak'],
            ['Pindahkan checkProServer() ke saat pengguna membuka form aktivasi serial'],
            ['Perbarui onVaultLocked karena timer tidak ada lagi']
          ],
          acceptance: ['Tidak ada request berkala.', 'Tidak ada request ke server lisensi saat unlock bila token masih > 7 hari.'],
          verify: ['cd frontend && npm run check'],
          dependsOn: ['T2.1']
        },
        {
          id: 'T2.3',
          title: 'Pesan offline dan token habis',
          owner: 'claude',
          status: 'done',
          priority: 'sedang',
          why: 'Device yang offline lebih dari 30 hari turun ke Free. Pengguna harus tahu sebabnya dan cara memulihkannya.',
          files: ['frontend/src/lib/i18n/locales/en.ts', 'frontend/src/lib/i18n/locales/id.ts', 'frontend/src/routes/settings/+page.svelte', 'frontend/src/lib/components/ProGate.svelte'],
          steps: [
            ['Tambah teks: "Lisensi perlu diperpanjang. Sambungkan internet, lalu buka ulang CATerm." (en dan id)'],
            ['Tampilkan di Settings → Pro dan ProGate bila serial ada tetapi token habis'],
            ['Tampilkan tanggal token berikutnya habis di Settings → Pro']
          ],
          acceptance: ['Pesan muncul pada kondisi token habis, tidak muncul saat lisensi valid.'],
          verify: ['cd frontend && npm run check'],
          dependsOn: ['T2.2']
        },
        {
          id: 'T2.4',
          title: 'Lepas perangkat untuk pindah device',
          owner: 'claude',
          status: 'done',
          priority: 'sedang',
          why: 'Lepas dari aplikasi di device lama adalah cara pindah yang langsung berlaku (D4).',
          files: ['crates/caterm-core/src/pro.rs:1626-1650 (logout → /licenses/deactivate)', 'frontend/src/routes/settings/+page.svelte:202-222'],
          steps: [
            ['Pastikan tombol Lepas perangkat ini memanggil /licenses/deactivate untuk serial tanpa akun'],
            ['Perjelas dialog konfirmasi: setelah dilepas, serial bisa langsung diaktifkan di device baru'],
            ['Pastikan status lokal turun ke Free setelah berhasil dilepas']
          ],
          acceptance: ['Lepas di device A membuat aktivasi di device B langsung berhasil.'],
          verify: ['cargo test -p caterm-core --lib pro'],
          dependsOn: ['T1.5']
        },
        {
          id: 'T2.5',
          title: 'Perbarui dokumentasi modul pro.rs',
          owner: 'claude',
          status: 'done',
          priority: 'rendah',
          why: 'Komentar kepala pro.rs masih menjelaskan akun, team, dan token 14 hari.',
          files: ['crates/caterm-core/src/pro.rs:1-16'],
          steps: [
            ['Tulis ulang komentar kepala: serial saja, token 30 hari, jendela perpanjangan 7 hari, lepas device'],
            ['Tandai bagian akun/team sebagai HOLD(serial-v1)']
          ],
          acceptance: ['Komentar sesuai perilaku kode.'],
          verify: [],
          dependsOn: ['T2.1']
        },
        {
          id: 'T2.6',
          title: 'GCC: token serial CATerm berlaku 30 hari',
          owner: 'anda',
          status: 'todo',
          priority: 'tinggi',
          why: 'Masa berlaku token ditentukan server, bukan aplikasi. Bagian ini ada di luar repo.',
          files: ['GCC: POST /api/v1/licenses/activate', 'GCC: POST /api/v1/licenses/verify'],
          steps: [
            ['Ubah exp signed_token untuk SKU CATerm menjadi now + 30 hari'],
            ['Pastikan perubahan tidak memengaruhi produk lain (CASHell, CAMark)'],
            ['Uji: aktivasi serial uji, cek exp di token']
          ],
          acceptance: ['Token baru untuk CATerm berlaku 30 hari.'],
          verify: [],
          dependsOn: []
        },
        {
          id: 'T2.7',
          title: 'GCC dashboard: aturan pindah device',
          owner: 'anda',
          status: 'todo',
          priority: 'tinggi',
          why: 'D4: pindah dari dashboard baru berlaku setelah token device lama habis, supaya satu serial tidak aktif di dua device.',
          files: ['Dashboard lisensi GCC (sedang Anda selesaikan)'],
          steps: [
            ['Simpan exp token terakhir yang diterbitkan untuk tiap device'],
            ['Pindah dari dashboard: slot device lama bebas pada exp tersebut, bukan seketika'],
            ['Tampilkan tanggal slot bebas di dashboard'],
            ['Deactivate dari aplikasi tetap membebaskan slot seketika'],
            ['Cabut serial (refund): verify berikutnya mengembalikan valid = false']
          ],
          acceptance: ['Setelah pindah lewat dashboard, device baru ditolak sampai token lama habis.'],
          verify: [],
          dependsOn: ['T2.6']
        },
        {
          id: 'T2.8',
          title: 'GCC: batas 1 device untuk SKU CATerm',
          owner: 'anda',
          status: 'todo',
          priority: 'tinggi',
          why: 'D3: 1 serial = 1 device.',
          files: ['GCC: konfigurasi SKU CATerm'],
          steps: [
            ['Set max_devices = 1 untuk SKU CATerm'],
            ['Uji: aktivasi device kedua mengembalikan DEVICE_LIMIT_EXCEEDED']
          ],
          acceptance: ['Device kedua ditolak dengan kode yang bisa diterjemahkan aplikasi.'],
          verify: [],
          dependsOn: []
        },
        {
          id: 'T2.9',
          title: 'Uji end-to-end lisensi',
          owner: 'claude',
          status: 'blocked',
          priority: 'tinggi',
          why: 'Membuktikan aturan D3 dan D4 bekerja di server dan aplikasi sekaligus.',
          files: [],
          steps: [
            ['Siapkan serial uji baru'],
            ['Aktivasi di device A'],
            ['Buka ulang A: tidak ada request ke server lisensi (cek log jaringan)'],
            ['Aktivasi di device B ditolak (DEVICE_LIMIT_EXCEEDED)'],
            ['Lepas di A, lalu aktivasi di B berhasil'],
            ['Pindah lewat dashboard: A turun ke Free setelah token habis (pakai token pendek di staging bila ada)'],
            ['Simulasi token habis saat offline: Free + pesan perpanjang']
          ],
          acceptance: ['Semua skenario lulus dan hasilnya dicatat di log.'],
          verify: [],
          dependsOn: ['T2.1', 'T2.2', 'T2.6', 'T2.7', 'T2.8']
        }
      ]
    },

    {
      id: 'P3',
      title: 'Pisahkan kode Pro ke repo privat',
      goal: 'Repo publik hanya berisi Community (MIT); build Pro dibuat dari repo privat.',
      tasks: [
        {
          id: 'T3.1',
          title: 'Buat repo privat',
          owner: 'anda',
          status: 'waiting',
          priority: 'tinggi',
          why: 'Lihat Q3. Fase 3 tidak bisa dimulai tanpa repo privat.',
          files: ['GitHub: cecepazhar/caterm-pro (usulan)'],
          steps: [
            ['Putuskan nama repo (Q3)'],
            ['Buat repo privat di GitHub'],
            ['Siapkan secret CI: kunci minisign updater (nanti juga sertifikat OV)'],
            ['Beri tahu Claude bahwa repo siap']
          ],
          acceptance: ['Repo privat ada dan bisa di-clone dari mesin ini.'],
          verify: [],
          dependsOn: []
        },
        {
          id: 'T3.2',
          title: 'Desain titik ekstensi (Tauri plugin)',
          owner: 'claude',
          status: 'todo',
          priority: 'tinggi',
          why: 'Aplikasi publik tidak boleh bergantung pada crate privat. Pro mendaftarkan command-nya sendiri lewat plugin.',
          files: ['crates/caterm-app/src/lib.rs', 'docs/ (ADR baru)'],
          steps: [
            ['Tulis ADR singkat di docs/: plugin vs alternatif, dengan rekomendasi'],
            ['Ubah caterm-app supaya bisa dijalankan dengan plugin tambahan (mis. run_with(plugins))'],
            ['Tambah command app_edition() yang mengembalikan "community" atau "pro"'],
            ['Frontend: panggilan command Pro berubah ke plugin:caterm-pro|<command>'],
            ['Frontend Community: tampilkan ProGate "Tersedia di CATerm Pro" bila app_edition() = community']
          ],
          acceptance: ['ADR disetujui Anda.', 'Community build jalan tanpa plugin Pro.'],
          verify: ['cargo build -p caterm-app'],
          dependsOn: ['T0.4']
        },
        {
          id: 'T3.3',
          title: 'Pindahkan 9 fungsi jaringan Pro dari caterm-core',
          owner: 'claude',
          status: 'todo',
          priority: 'tinggi',
          why: 'Fitur jaringan Pro sekarang ada di caterm-core yang publik. Memindahkan crate caterm-pro saja tidak melindunginya.',
          files: ['crates/caterm-core/src/network_audit.rs:292 run_network_security_audit', ':705 run_server_benchmark', ':862 run_network_speed_test', ':937 run_qos_audit', ':1053 run_mesh_latency_matrix', ':1131 run_pmtud_probe', ':1209 run_subnet_sweep', ':1275 run_threat_watchdog', ':1373 run_tls_audit', 'crates/caterm-app/src/commands.rs:624-700'],
          steps: [
            ['Petakan helper bersama yang juga dipakai fitur Community'],
            ['Pindahkan 9 fungsi beserta tipe hasilnya ke crate Pro'],
            ['Pindahkan 9 command pembungkus dari commands.rs ke plugin'],
            ['Pastikan bagian Community di network_audit.rs tetap utuh'],
            ['Pindahkan atau tulis ulang test yang terkait']
          ],
          acceptance: ['git grep di repo publik tidak menemukan 9 fungsi tersebut.'],
          verify: ['git grep -n "run_server_benchmark\\|run_tls_audit" crates'],
          dependsOn: ['T3.2', 'T3.5']
        },
        {
          id: 'T3.4',
          title: 'Pindahkan 11 command keamanan Pro dan Directory Sync',
          owner: 'claude',
          status: 'todo',
          priority: 'tinggi',
          why: 'Command keamanan Pro ada di commands/pro_security.rs dan blok #[cfg(feature = "pro")] di lib.rs. Directory/Broadcast Sync juga fitur Pro di UI (ProGate di routes/sftp/+page.svelte:2432).',
          files: ['crates/caterm-app/src/commands/pro_security.rs', 'crates/caterm-app/src/lib.rs (#[cfg(feature = "pro")])', 'crates/caterm-app/src/commands.rs:960-990 (plan_sync, execute_sync, start_watch)', 'crates/caterm-pro/src/*'],
          steps: [
            ['Pindahkan 11 command (blast_shield, paste_sentinel, laptop_posture_scan, integrity_create_baseline, integrity_verify, ephemeral_key_create, ephemeral_keys_list, ephemeral_key_revoke, jump_proxy_probe, docker_probe_scan, session_audit_verify) ke plugin'],
            ['Pindahkan crate caterm-pro (11 modul) ke repo privat'],
            ['Putuskan bersama Anda: Directory/Broadcast Sync ikut pindah atau jadi fitur Community'],
            ['Perbarui frontend untuk nama command plugin']
          ],
          acceptance: ['Tidak ada kode Pro tersisa di repo publik.'],
          verify: ['git grep -n "caterm_pro" crates'],
          dependsOn: ['T3.2', 'T3.5']
        },
        {
          id: 'T3.5',
          title: 'Susun struktur repo privat',
          owner: 'claude',
          status: 'blocked',
          priority: 'tinggi',
          why: 'Repo privat memakai repo publik sebagai submodule supaya frontend dan crate publik tidak disalin.',
          files: ['repo privat: oss/ (submodule)', 'repo privat: crates/caterm-pro (plugin)', 'repo privat: crates/caterm-desktop-pro (binary)'],
          steps: [
            ['Tambah repo publik sebagai git submodule di oss/'],
            ['Workspace Cargo: oss/crates/* + crates/caterm-pro + crates/caterm-desktop-pro'],
            ['caterm-desktop-pro: tauri.conf.json sendiri yang menunjuk ke oss/frontend'],
            ['Pertahankan identifier aplikasi supaya data vault pengguna tetap terbaca'],
            ['Tambah LICENSE komersial (EULA dari T3.8)']
          ],
          acceptance: ['cargo build di repo privat menghasilkan aplikasi Pro yang jalan.'],
          verify: ['cargo build -p caterm-desktop-pro'],
          dependsOn: ['T3.1']
        },
        {
          id: 'T3.6',
          title: 'Bersihkan repo publik',
          owner: 'claude',
          status: 'todo',
          priority: 'tinggi',
          why: 'Setelah kode pindah, repo publik tidak boleh lagi menyebut crate atau feature pro.',
          files: ['Cargo.toml (workspace members)', 'crates/caterm-app/Cargo.toml:31-34 (default = ["pro"])', 'crates/caterm-app/src/lib.rs', 'README.md', 'docs/open-core-architecture.md'],
          steps: [
            ['Hapus crates/caterm-pro dari members workspace'],
            ['Hapus feature pro dan default = ["pro"] di caterm-app'],
            ['Hapus blok #[cfg(feature = "pro")] yang tersisa'],
            ['Tulis ulang README bagian build dan lisensi'],
            ['Tulis ulang docs/open-core-architecture.md'],
            ['Catat di README: versi lama tetap MIT di riwayat git dan tidak bisa ditarik']
          ],
          acceptance: ['Clone bersih repo publik bisa dibangun tanpa akses repo privat.'],
          verify: ['cargo build -p caterm-app --release'],
          dependsOn: ['T3.3', 'T3.4']
        },
        {
          id: 'T3.7',
          title: 'CI dan rilis untuk dua edisi',
          owner: 'claude',
          status: 'todo',
          priority: 'sedang',
          why: 'release.yml sekarang membangun default features (pro) dari repo publik.',
          files: ['.github/workflows/release.yml', '.github/workflows/build-macos.yml', 'scripts/release.sh', 'scripts/package-release.sh', 'repo privat: .github/workflows/release-pro.yml'],
          steps: [
            ['release.yml publik: hanya Community'],
            ['Workflow rilis Pro di repo privat (Windows, Linux; macOS dan Android menyusul)'],
            ['Manifest updater terpisah untuk Community dan Pro'],
            ['SHA256SUMS dibuat otomatis untuk kedua edisi'],
            ['Uji rilis kering (draft) di kedua repo']
          ],
          acceptance: ['Satu tag menghasilkan rilis Community (publik) dan Pro (privat).'],
          verify: [],
          dependsOn: ['T3.5', 'T3.6']
        },
        {
          id: 'T3.8',
          title: 'EULA CATerm Pro',
          owner: 'anda',
          status: 'todo',
          priority: 'sedang',
          why: 'Kode Pro tidak lagi MIT; pembeli perlu syarat yang jelas.',
          files: ['repo privat: LICENSE', 'website: halaman syarat'],
          steps: [
            ['Susun poin: 1 serial = 1 device, update 2.x seumur hidup, larangan redistribusi dan mengakali lisensi, refund'],
            ['Minta ahli hukum meninjau'],
            ['Pasang di repo privat, website, dan layar aktivasi']
          ],
          acceptance: ['EULA final dipublikasikan sebelum penjualan dibuka.'],
          verify: [],
          dependsOn: []
        },
        {
          id: 'T3.9',
          title: 'Verifikasi pemisahan',
          owner: 'claude',
          status: 'todo',
          priority: 'tinggi',
          why: 'Membuktikan Community bebas kode Pro dan Pro tetap lengkap.',
          files: [],
          steps: [
            ['Clone bersih repo publik tanpa akses privat: build sukses'],
            ['Binary Community tidak memuat simbol Pro (cari blast_shield, run_tls_audit)'],
            ['Build Pro dari repo privat: semua command Pro jalan dengan serial'],
            ['Arch test lulus di kedua repo']
          ],
          acceptance: ['Keempat pemeriksaan lulus.'],
          verify: [],
          dependsOn: ['T3.6', 'T3.7']
        }
      ]
    },

    {
      id: 'P4',
      title: 'Harga dan teks jualan',
      goal: 'Aplikasi, website, dan dokumen memakai satu harga dan satu cerita: sekali beli, 1 device, update 2.x, tanpa langganan/telemetri.',
      tasks: [
        {
          id: 'T4.1',
          title: 'Tulis ulang pricing.ts',
          owner: 'claude',
          status: 'done',
          priority: 'tinggi',
          why: 'pricing.ts v5.1 masih berisi langganan, License Key berwaktu, Founder All-Package, dan trial.',
          files: ['frontend/src/lib/pro/pricing.ts'],
          steps: [
            ['Satu harga lifetime sesuai keputusan T0.5 (devices: 1)'],
            ['Tahan subscription, trialDays, maxMembers, syncDevices dengan HOLD(serial-v1)'],
            ['Sesuaikan Founder All-Package dan mata uang sesuai T0.5'],
            ['Perbarui komentar kepala file']
          ],
          acceptance: ['Semua harga yang tampil di aplikasi berasal dari satu entri.'],
          verify: ['cd frontend && npm run check'],
          dependsOn: ['T0.5']
        },
        {
          id: 'T4.2',
          title: 'ProGate: harga sekali beli dan tombol Beli serial',
          owner: 'claude',
          status: 'done',
          priority: 'tinggi',
          why: 'ProGate menampilkan harga bulanan (monthlyPrice).',
          files: ['frontend/src/lib/components/ProGate.svelte:21-26'],
          steps: [
            ['Ganti monthlyPrice dengan harga lifetime'],
            ['Tombol utama: Beli serial → PRICING_URL'],
            ['Tombol kedua: Masukkan serial → Settings → Pro']
          ],
          acceptance: ['ProGate tidak lagi menyebut bulanan.'],
          verify: ['cd frontend && npm run check'],
          dependsOn: ['T4.1']
        },
        {
          id: 'T4.3',
          title: 'pricingUrl tanpa parameter akun',
          owner: 'claude',
          status: 'done',
          priority: 'sedang',
          why: 'pricingUrl() meneruskan id akun ke checkout Creem; tanpa akun, parameter ini tidak relevan.',
          files: ['frontend/src/lib/appInfo.ts:22-25', 'frontend/src/lib/components/ProGate.svelte:26', 'frontend/src/routes/settings/+page.svelte:1116, :1469'],
          steps: [
            ['pricingUrl() selalu mengembalikan PRICING_URL (versi lama diberi HOLD)'],
            ['Perbarui tiga pemanggil yang mengirim pro.status?.account?.id']
          ],
          acceptance: ['Tidak ada data akun yang dikirim ke website.'],
          verify: ['cd frontend && npm run check'],
          dependsOn: ['T1.5']
        },
        {
          id: 'T4.4',
          title: 'Settings: kartu Beli serial',
          owner: 'claude',
          status: 'done',
          priority: 'sedang',
          why: 'Menggantikan kartu langganan yang disembunyikan di T1.5.',
          files: ['frontend/src/routes/settings/+page.svelte'],
          steps: [
            ['Tampilkan harga lifetime'],
            ['Poin: sekali beli, 1 device, update 2.x seumur hidup, tanpa langganan, tanpa telemetri'],
            ['Tombol Beli serial → PRICING_URL']
          ],
          acceptance: ['Pengguna Free melihat jalan yang jelas untuk membeli dan mengaktifkan serial.'],
          verify: ['cd frontend && npm run check'],
          dependsOn: ['T4.1', 'T1.5']
        },
        {
          id: 'T4.5',
          title: 'Teks i18n jualan (en dan id)',
          owner: 'claude',
          status: 'done',
          priority: 'sedang',
          why: 'Teks harga dan manfaat harus sama di kedua bahasa.',
          files: ['frontend/src/lib/i18n/locales/en.ts', 'frontend/src/lib/i18n/locales/id.ts'],
          steps: [
            ['Tambah atau ubah kunci untuk kartu Beli serial dan ProGate'],
            ['Samakan makna en dan id']
          ],
          acceptance: ['Tidak ada teks campur bahasa.'],
          verify: ['cd frontend && npm run check'],
          dependsOn: ['T4.2', 'T4.4']
        },
        {
          id: 'T4.6',
          title: 'Perbarui dokumen',
          owner: 'claude',
          status: 'done',
          priority: 'sedang',
          why: 'Beberapa dokumen masih menjual langganan $10/bulan, Cloud Sync, dan Team.',
          files: ['README.md (License & Attribution)', 'STATUS.md', 'docs/open-core-architecture.md', 'plan-finishing-pro.md', 'docs/product-hunt-launch-kit.md', 'CHANGELOG.md'],
          steps: [
            ['README: model serial, harga, tanpa akun/telemetri'],
            ['STATUS.md: matriks Commercial Tier'],
            ['plan-finishing-pro.md: tandai digantikan oleh rencana ini'],
            ['product-hunt-launch-kit.md: sesuaikan pesan'],
            ['CHANGELOG: entri v2.1.50']
          ],
          acceptance: ['Tidak ada dokumen publik yang menjanjikan langganan, Sync, atau Team saat ini.'],
          verify: ['git grep -n "\\$10/bulan\\|Rp 99" -- "*.md"'],
          dependsOn: ['T0.5']
        },
        {
          id: 'T4.7',
          title: 'Website: halaman harga',
          owner: 'anda',
          status: 'blocked',
          priority: 'tinggi',
          why: 'Tombol Beli serial di aplikasi mengarah ke caterm.fathforce.com/#pricing.',
          files: ['caterm.fathforce.com/#pricing'],
          steps: [
            ['Harga baru dan tombol beli (Rupiah dan USD)'],
            ['FAQ: pindah device, offline 30 hari, update 2.x, refund'],
            ['Tautan panduan instal Windows dan SHA256']
          ],
          acceptance: ['Halaman harga sesuai keputusan T0.5.'],
          verify: [],
          dependsOn: ['T0.5']
        },
        {
          id: 'T4.8',
          title: 'Alur penjualan serial',
          owner: 'anda',
          status: 'todo',
          priority: 'tinggi',
          why: 'Serial dijual manual di luar aplikasi; prosesnya harus rapi dan bisa diulang.',
          files: ['Dashboard GCC', 'Template email'],
          steps: [
            ['Terbitkan serial dari dashboard GCC'],
            ['Template email: serial, link unduh, panduan SmartScreen, SHA256, cara lepas device'],
            ['Kebijakan refund: serial dicabut di dashboard, berlaku saat token habis (maks. 30 hari)'],
            ['Catatan penjualan sederhana (tanggal, kanal, serial)']
          ],
          acceptance: ['Satu pembelian uji berjalan dari bayar sampai serial terkirim.'],
          verify: [],
          dependsOn: ['T2.6', 'T2.8']
        }
      ]
    },

    {
      id: 'P5',
      title: 'Rilis tanpa code signing (sementara)',
      goal: 'Pembeli bisa memverifikasi installer meski belum ditandatangani; dana sertifikat OV dikumpulkan dari penjualan.',
      tasks: [
        {
          id: 'T5.1',
          title: 'SHA256SUMS otomatis tiap rilis',
          owner: 'claude',
          status: 'done',
          priority: 'tinggi',
          why: 'SHA256SUMS.txt masih untuk v2.1.18.',
          files: ['SHA256SUMS.txt', 'scripts/package-release.sh', '.github/workflows/release.yml'],
          steps: [
            ['Tambah langkah pembuatan SHA256SUMS di skrip atau workflow rilis'],
            ['Unggah SHA256SUMS ke GitHub Release'],
            ['Hapus atau perbarui SHA256SUMS.txt lama di root repo']
          ],
          acceptance: ['Setiap rilis punya SHA256SUMS yang cocok dengan semua installer.'],
          verify: [],
          dependsOn: []
        },
        {
          id: 'T5.2',
          title: 'Panduan instal Windows',
          owner: 'claude',
          status: 'done',
          priority: 'tinggi',
          why: 'Pembeli akan melihat peringatan SmartScreen; panduan yang jujur menjaga kepercayaan.',
          files: ['docs/install-windows.md (baru)', 'README.md'],
          steps: [
            ['Tulis langkah SmartScreen: More info → Run anyway'],
            ['Cara cek SHA256 dengan PowerShell Get-FileHash'],
            ['Jelaskan terus terang mengapa installer belum ditandatangani'],
            ['Tautkan dari README; Anda menautkannya dari website dan email']
          ],
          acceptance: ['Panduan bisa diikuti tanpa bantuan.'],
          verify: [],
          dependsOn: ['T5.1']
        },
        {
          id: 'T5.3',
          title: 'Cek SignPath Foundation untuk build Community',
          owner: 'claude',
          status: 'todo',
          priority: 'rendah',
          why: 'Program code signing gratis untuk proyek open source; hanya berlaku untuk build Community (MIT), bukan Pro.',
          files: [],
          steps: [
            ['Baca syarat terbaru SignPath Foundation', true],
            ['Laporkan apakah CATerm Community memenuhi syarat', true],
            ['Jika ya: Anda mendaftar']
          ],
          acceptance: ['Jawaban jelas: memenuhi syarat atau tidak, dengan sumbernya.'],
          verify: [],
          dependsOn: [],
          notes: '20 Des: belum memenuhi syarat sekarang. Syarat signpath.org/terms: lisensi OSI tanpa commercial dual-licensing, dan tidak boleh ada komponen proprietary, terutama dari maintainer sendiri. Repo publik masih membangun Pro secara default dan Pro dijual. Setelah Fase 3 build Community murni MIT mungkin layak, tetapi status open-core harus ditanyakan ke SignPath. Publisher di sertifikat = SignPath Foundation, dan installer Pro tetap tidak tercakup. Rekomendasi: tetap rencana sertifikat OV (D7).'
        },
        {
          id: 'T5.4',
          title: 'Dana dan pembelian sertifikat OV',
          owner: 'anda',
          status: 'todo',
          priority: 'sedang',
          why: 'D7: dibeli dari hasil penjualan awal.',
          files: [],
          steps: [
            ['Sisihkan hasil penjualan sampai sekitar Rp 3,5 juta (Sectigo sekitar $219) atau lebih sedikit untuk SSL.com (sekitar $65 + biaya penyimpanan kunci)'],
            ['Beli sertifikat OV atas nama Anda atau Fathforce Studio dan selesaikan validasi'],
            ['Claude menambahkan signing + timestamp di CI repo privat']
          ],
          acceptance: ['Installer Pro berikutnya ditandatangani.'],
          verify: [],
          dependsOn: ['T6.4']
        },
        {
          id: 'T5.5',
          title: 'Laporkan false positive ke Microsoft bila perlu',
          owner: 'anda',
          status: 'todo',
          priority: 'rendah',
          why: 'Installer tanpa tanda tangan kadang ditandai Windows Defender.',
          files: [],
          steps: [
            ['Bila ada laporan Defender: kirim file ke portal analisis Microsoft (gratis)'],
            ['Catat hasilnya di log']
          ],
          acceptance: ['Tidak ada deteksi Defender yang dibiarkan.'],
          verify: [],
          dependsOn: []
        },
        {
          id: 'T5.7',
          title: 'Pulihkan GitHub Actions (tagihan akun)',
          owner: 'anda',
          status: 'todo',
          priority: 'tinggi',
          why: 'Semua job CI dan rilis tidak dijalankan: "The job was not started because your account is locked due to a billing issue". Sudah terjadi sejak beberapa commit sebelum hari ini; job checksums dan rilis juga tidak akan jalan.',
          files: ['GitHub → Settings → Billing and plans'],
          steps: [
            ['Buka Billing and plans di akun GitHub dan selesaikan masalah pembayaran atau batas pengeluaran'],
            ['Jalankan ulang CI untuk commit e83c593 (gh run rerun 50568568081)']
          ],
          acceptance: ['Job CI benar-benar berjalan (lulus atau gagal karena kode, bukan karena tagihan).'],
          verify: ['gh run list --branch main --limit 3'],
          dependsOn: []
        },
        {
          id: 'T5.8',
          title: 'Hijaukan cargo-deny dan tsc yang sudah gagal sebelumnya',
          owner: 'claude',
          status: 'todo',
          priority: 'tinggi',
          why: 'Dicek lokal 20 Des karena CI tidak jalan. cargo deny: 24 error (mis. ssh-key/rsa Marvin attack, rustls lewat reqwest/ureq, zip), lisensi CDLA-Permissive-2.0 ditolak, wildcard dependency di caterm-app/cli/pro. npx tsc --noEmit: 8 error di frontend/src/lib/components/ui/index.ts. Semua sudah ada sebelum commit hari ini; produk berbayar sebaiknya tidak rilis dengan advisory terbuka.',
          files: ['Cargo.lock', 'deny.toml', 'crates/*/Cargo.toml', 'frontend/src/lib/components/ui/index.ts'],
          steps: [
            ['cargo update untuk crate dengan advisory; catat yang tidak bisa diperbarui'],
            ['Putuskan lisensi CDLA-Permissive-2.0 (izinkan di deny.toml bila wajar)'],
            ['Ganti wildcard dependency dengan versi eksplisit'],
            ['Perbaiki 8 error tsc di ui/index.ts'],
            ['cargo deny check dan npx tsc --noEmit lulus lokal']
          ],
          acceptance: ['cargo deny check lulus.', 'npx tsc --noEmit 0 error.'],
          verify: ['cargo deny check', 'cd frontend && npx tsc --noEmit'],
          dependsOn: []
        },
        {
          id: 'T5.6',
          title: 'Bump versi 2.1.50',
          owner: 'claude',
          status: 'todo',
          priority: 'sedang',
          why: 'Rilis pertama model serial.',
          files: ['Cargo.toml', 'crates/caterm-app/tauri.conf.json', 'frontend/package.json', 'frontend/package-lock.json', 'CHANGELOG.md'],
          steps: [
            ['Naikkan versi di empat file'],
            ['Jalankan scripts/check-version-sync.sh'],
            ['Tulis entri CHANGELOG v2.1.50']
          ],
          acceptance: ['check-version-sync.sh lulus.'],
          verify: ['bash scripts/check-version-sync.sh'],
          dependsOn: ['T1.9', 'T2.5']
        }
      ]
    },

    {
      id: 'P6',
      title: 'Verifikasi akhir dan peluncuran',
      goal: 'Semua pemeriksaan lulus, satu penjualan nyata berhasil, lalu diumumkan.',
      tasks: [
        {
          id: 'T6.1',
          title: 'Pemeriksaan otomatis',
          owner: 'claude',
          status: 'todo',
          priority: 'tinggi',
          why: 'Bukti sebelum rilis. Test dijalankan per crate karena beberapa test vault/SSH menggantung di Windows.',
          files: [],
          steps: [
            ['cargo clippy -D warnings'],
            ['npm run check'],
            ['cargo test -p caterm-core --lib pro'],
            ['cargo test -p caterm-core --test arch'],
            ['Test per modul lain yang tersentuh'],
            ['Laporkan test yang gagal atau dilewati apa adanya']
          ],
          acceptance: ['Semua hijau, atau kegagalan dijelaskan.'],
          verify: ['cargo clippy -p caterm-core -p caterm-app --all-targets -- -D warnings', 'cd frontend && npm run check', 'cargo test -p caterm-core --lib pro', 'cargo test -p caterm-core --test arch'],
          dependsOn: ['T3.9', 'T4.5', 'T5.6']
        },
        {
          id: 'T6.2',
          title: 'Uji GUI di Windows',
          owner: 'claude',
          status: 'todo',
          priority: 'tinggi',
          why: 'Alur pembeli yang sebenarnya.',
          files: [],
          steps: [
            ['Instal bersih Community: tidak ada jejak akun/Sync/Team'],
            ['Instal bersih Pro: aktivasi serial berhasil'],
            ['Lepas perangkat berhasil'],
            ['Device kedua ditolak'],
            ['Token habis saat offline: pesan perpanjang muncul']
          ],
          acceptance: ['Semua skenario lulus dengan bukti tangkapan layar.'],
          verify: [],
          dependsOn: ['T6.1']
        },
        {
          id: 'T6.3',
          title: 'Uji paket Linux',
          owner: 'claude',
          status: 'todo',
          priority: 'sedang',
          why: 'Linux adalah platform yang sudah Production Ready.',
          files: [],
          steps: [
            ['.deb, .rpm, AppImage untuk Community dan Pro'],
            ['Aktivasi serial di build Pro Linux']
          ],
          acceptance: ['Paket terpasang dan berjalan.'],
          verify: [],
          dependsOn: ['T6.1']
        },
        {
          id: 'T6.4',
          title: 'Penjualan nyata pertama',
          owner: 'anda',
          status: 'todo',
          priority: 'tinggi',
          why: 'Satu transaksi end-to-end membuktikan seluruh alur.',
          files: [],
          steps: [
            ['Pembeli membayar'],
            ['Serial diterbitkan dan dikirim'],
            ['Pembeli mengaktifkan serial'],
            ['Catat kendala yang muncul']
          ],
          acceptance: ['Pembeli pertama memakai Pro tanpa bantuan khusus.'],
          verify: [],
          dependsOn: ['T6.2', 'T4.7', 'T4.8', 'T3.8']
        },
        {
          id: 'T6.5',
          title: 'Pengumuman',
          owner: 'anda',
          status: 'todo',
          priority: 'sedang',
          why: 'Penjualan dibuka untuk umum.',
          files: [],
          steps: [
            ['Rilis GitHub v2.1.50 (Community)'],
            ['Website dan media sosial'],
            ['Pesan utama: sekali beli, 1 device, update 2.x seumur hidup, tanpa langganan, tanpa telemetri']
          ],
          acceptance: ['Pengumuman terbit.'],
          verify: [],
          dependsOn: ['T6.4']
        }
      ]
    }
  ],

  log: [
    { at: '2026-12-20T19:45:00+07:00', text: 'Commit e83c593 di-push ke main. CI tidak jalan karena akun GitHub terkunci soal tagihan (T5.7). Cek lokal: gitleaks bersih, repo-hygiene lulus; cargo-deny dan tsc gagal karena masalah lama (T5.8). T5.3: SignPath belum memenuhi syarat sekarang.' },
    { at: '2026-12-20T10:30:00+07:00', text: 'Q1 = $29 / Rp 299rb lifetime, Q2 = tidak ada pelanggan akun. Selesai: T0.7, T1.1-T1.8, T2.1-T2.5, T4.1-T4.6, T5.1-T5.2; T0.8 dan T1.9 sebagian (uji di aplikasi desktop belum). npm run check 0 error, clippy hijau, pro 45 lulus, arch 5/5.' },
    { at: '2026-12-20T07:10:00+07:00', text: 'Tujuh keputusan model jual diambil dan disimpan ke memori Claude.' },
    { at: '2026-12-20T07:40:00+07:00', text: 'Pemetaan kode: pricing.ts v5.1 bertabrakan dengan D6 (Q1); serial asli belum pernah masuk riwayat git; checkProServer dipanggil setiap vault dibuka (masuk T2.2).' },
    { at: '2026-12-20T07:50:00+07:00', text: 'Daftar task (7 fase, 53 task, 208 langkah) dan dashboard monitoring dibuat.' },
    { at: '2026-12-20T07:55:30+07:00', text: 'Dashboard diuji: dibuka sebagai file lokal di Edge dan lewat server lokal; refresh otomatis 60 detik, tema terang/gelap, dan tautan antar-task berjalan.' },
    { at: '2026-12-20T07:57:00+07:00', text: 'T0.1 selesai: serial asli disamarkan di STATUS.md:27 dan :45, juga di tasks.js. Ditemukan placeholder CATM99-R64108-3 di Settings (ditambahkan ke T0.2 dan T1.5).' },
    { at: '2026-12-20T08:00:00+07:00', text: 'T0.3 selesai: splash_ready dan splash_step didaftarkan di build.rs dan default.json. Arch test 5/5 (gagal tanpa perbaikan, lulus dengan perbaikan); clippy hijau.' },
    { at: '2026-12-20T08:01:30+07:00', text: 'Persiapan T0.4: cargo test -p caterm-core --lib pro 40 lulus. Commit menunggu izin Anda.' },
    { at: '2026-12-20T08:12:00+07:00', text: 'T0.4 selesai: commit 142716a (16 file, +311 / -25), belum di-push. Tinjauan diff menemukan dua celah lama: Directory Sync tanpa guard backend (T0.7) dan 11 command Security Suite tanpa izin ACL (T0.8). STATUS.md dikoreksi agar tidak menulis "semua command Pro".' }
  ]
};
