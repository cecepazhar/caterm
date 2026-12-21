# Handoff: Audit Kesiapan Jual CATerm Pro (v2.1.49)

Tanggal audit: 2026-12-18. Branch: `main`, working tree bersih saat audit. Commit terakhir: `9bc5669`.

## 1. PROMPT (tempel ini di sesi baru)

```
Baca HANDOFF-pro-readiness.md di root repo C:\Product\caterm, lalu lanjutkan dari sana.

Konteks singkat: audit sesi sebelumnya menyimpulkan CATerm v2.1.49 layak dirilis sebagai
Community/beta gratis, tetapi BELUM layak dijual sebagai langganan Pro. Penghalang utama:
(1) gerbang Pro hanya di UI (ProGate.svelte) sementara command backend run_* di
crates/caterm-app/src/commands.rs tidak memeriksa lisensi, dan repo berlisensi MIT, jadi mudah
di-bypass; (2) alur checkout/webhook belum ada; (3) Windows belum code-signed;
(4) Cloud Sync/Team belum dikirim; (5) dokumen status saling bertentangan.

Tugas pertama: kerjakan Blocker #1 (enforcement Pro di backend). Langkah:
a. Baca crates/caterm-core/src/pro.rs (is_pro, Entitlement) dan crates/caterm-app/src/commands.rs
   baris ~600-700 (command run_*), plus crates/caterm-pro.
b. Usulkan desain: guard di sisi Rust (mis. helper require_pro() yang dipanggil di tiap command
   Pro), dan evaluasi apakah fitur Pro sebaiknya dipindah ke crate caterm-pro (tidak ikut build
   community). Beri rekomendasi, jangan hanya daftar opsi.
c. Implementasikan, tambah tes (Free ditolak, Pro lolos, token expired/rollback ditolak),
   jalankan cargo clippy -D warnings dan tes yang relevan (jangan seluruh workspace sekaligus,
   beberapa tes vault/SSH menggantung di Windows).
d. Jangan commit/push sebelum saya setuju. Laporkan hasil apa adanya, termasuk tes yang gagal
   atau dilewati.

Setelah selesai, tanyakan blocker mana berikutnya (lihat daftar di handoff).
```

## 2. Ringkasan proyek

- CATerm v2: terminal SSH + SFTP + vault terenkripsi + AI copilot (BYOK). Tauri v2 (Rust, edition 2024) + SvelteKit + xterm.js.
- Workspace: `crates/caterm-core` (logika), `caterm-cli` (catermctl), `caterm-app` (Tauri IPC), `caterm-pro` (ekstensi komersial, ~2000 baris), `frontend/`.
- Ukuran: ~28 ribu baris Rust, ~36 ribu baris frontend, 169 tes (`#[test]`/`#[tokio::test]`).
- Model bisnis (docs/open-core-architecture.md, plan-finishing-pro.md): open-core. Community MIT gratis; Pro $10/bln (atau Rp 99rb/bln via Mayar), tahunan $108.
- Backend lisensi GCC (`gcc.fathforce.com`) ada di luar repo ini.
- Remote: https://github.com/cecepazhar/caterm.git (publik/tidaknya belum diverifikasi).

## 3. Temuan audit

### Sudah kuat
- Fitur inti (SSH PTY, SFTP dual-pane, vault SQLCipher+Argon2id, TOTP, tunnel, TOFU) lengkap menurut STATUS.md.
- Lisensi offline Ed25519 dengan tes regresi (HWID mismatch, SKU mismatch, clock rollback 300 dtk, grace 14 hari, revoke). Lihat `audit/e2e-license-v2-2026-11-24.md`.
- CI/rilis: `.github/workflows/{ci,release,build-macos}.yml`, `scripts/ci.sh`, `check-version-sync.sh`, `deny.toml`.
- `npm run check` (svelte-check): 0 error, 28 warning aksesibilitas (diverifikasi 2026-12-18).

### Blocker penjualan (urut prioritas)
1. **Gerbang Pro lemah.** `ProGate.svelte` hanya menyembunyikan UI. Command backend `run_server_benchmark`, `run_mesh_latency_matrix`, `run_pmtud_probe`, `run_subnet_sweep`, `run_threat_watchdog`, `run_tls_audit`, `run_network_speed_test`, `run_qos_audit`, `run_network_security_audit` (`crates/caterm-app/src/commands.rs:624-682`) tidak memanggil pengecekan lisensi. Di luar `pro.rs`, satu-satunya pemakaian `is_pro()` ada di `backup.rs:61`. Karena MIT, fork + hapus gate itu mudah. Titik gate UI: `AiChatPanel.svelte:548`, `NetworkAuditModal.svelte:565,639`, `routes/devops/+page.svelte:289,350`.
2. **Nilai jual Pro tipis.** Fitur Pro yang ada bersifat niche (benchmark, mesh latency, directory sync). Cloud Sync dan Team Space berstatus "Coming Soon Q1 2027". Harga sama dengan Termius Pro.
3. **Checkout belum ada.** `ProUpgradeModal.svelte` dan command `open_checkout_external` belum dibuat; checkout sekarang hanya `openExternalUrl(pricingUrl(...))` di `ProGate.svelte`. Webhook Mayar/Ko-fi dan tabel `ai_usage` (di GCC, luar repo) belum diverifikasi. Transaksi live dan uji GUI lisensi belum pernah dilakukan.
4. **Windows belum code-signed.** `release.yml` tidak punya langkah signing Windows (hanya Apple secrets di `build-macos.yml`). SmartScreen akan memperingatkan pembeli.
5. **Platform belum terbukti.** macOS .dmg belum dibangun/diuji; Android beta; Windows beta di README.
6. **Dokumen tidak konsisten.** STATUS.md bilang Windows "Production Ready" dan "Last Updated 2 Des 2026", README bilang Beta; `SHA256SUMS.txt` masih v2.1.18; `plan-finishing-pro.md` bagian 4-5 masih banyak `[ ]`.
7. **Verifikasi tes belum tuntas.** `cargo test --workspace` saya jalankan di Windows dan kena timeout 560 dtk karena beberapa tes lama (`ssh::tests::key_id_auth_never_writes...`, `verify_host_key_fails_closed...`, `vault::tests::...`, `tunnels::tests::...`) berjalan >60 dtk. Tidak ada tes gagal sampai titik itu, tetapi klaim "Build Passing" di STATUS.md belum terkonfirmasi. Tes login SSH 2FA server nyata (`p1_1_real_server_totp_login`) berstatus `ignored` (butuh container sshd).

### Rekomendasi strategi
- Sekarang: rilis Community gratis + Ko-fi/Founder license sebagai dukungan.
- Sebelum jual Pro: (1) enforcement backend / pindah fitur Pro ke `caterm-pro` tertutup, (2) checkout + webhook + satu transaksi nyata end-to-end, (3) sertifikat code signing Windows, (4) kirim Cloud Sync, (5) rapikan STATUS.md/README/SHA256SUMS.

## 4. File kunci

| Keperluan | Path |
| :--- | :--- |
| Logika lisensi | `crates/caterm-core/src/pro.rs` |
| Ekstensi komersial | `crates/caterm-pro/` |
| Command Pro/AI/audit | `crates/caterm-app/src/commands.rs`, `commands/pro_security.rs` |
| Gate UI | `frontend/src/lib/components/ProGate.svelte` |
| Store Pro | `frontend/src/lib/stores/pro.svelte.ts`, `frontend/src/lib/pro/pricing` |
| Arsitektur open-core | `docs/open-core-architecture.md` |
| Rencana monetisasi | `plan-finishing-pro.md` |
| Status | `STATUS.md`, `README.md`, `CHANGELOG.md` |
| Audit lisensi | `audit/e2e-license-v2-2026-11-24.md` |
| CI/rilis | `.github/workflows/`, `scripts/` |

## 5. Catatan lingkungan
- Windows 10, PowerShell + Git Bash, Rust edition 2024, Node 20+.
- Jalankan tes per-crate/per-modul (mis. `cargo test -p caterm-core --lib pro`), bukan seluruh workspace sekaligus.
- Jangan commit/push tanpa persetujuan eksplisit.
