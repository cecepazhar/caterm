# CATerm Development Status & Roadmap (v2.1.51)

**Last Updated:** 20 December 2026  
**Build Status:** `cargo clippy -p caterm-core -p caterm-app --all-targets -- -D warnings` hijau; `cargo test -p caterm-core --lib pro` 40 passed; arch test 5/5 passed (`splash_ready`/`splash_step` kini terdaftar di `build.rs` COMMANDS dan `capabilities/default.json`). `cargo test --workspace` BELUM diverifikasi (beberapa tes vault/SSH menggantung di Windows).  
**Workspace Version:** `2.1.51` (Rust Edition 2024)

## 1. Implementation Matrix

| Area | Feature | Implementation Status | Notes |
| :--- | :--- | :--- | :--- |
| **Core Terminal** | Raw PTY SSH Streaming | Production Ready | Tokio async, non-blocking byte flush |
| | Multi-Session Persistence | Production Ready | Active sessions survive tab/host switching |
| | Split Pane Layout | Production Ready | Grid view up to 4 terminal sessions |
| **Storage & Security** | SQLCipher Local Vault | Production Ready | Argon2id key derivation, AES-256-GCM |
| | Host Key TOFU Verification| Production Ready | Anti-MITM host fingerprint confirmation |
| | TOTP 2FA Authenticator | Production Ready | RFC 6238 generator in vault; auto-inject ke prompt SSH keyboard-interactive (REQ-37, v2.1.48). Uji server 2FA nyata: belum |
| | Audit & Command Logs | Production Ready | Local encrypted audit logging with secret filter |
| **File Management** | WinSCP-Parity Dual-Pane | Production Ready | Chunked stream upload/download, shortcuts |
| | Multi-Storage VFS Engine | Production Ready | Local, SFTP, SCP, FTP, WebDAV, S3 drivers |
| **AI DevOps Copilot** | Master AI Router | Production Ready | Multi-agent task matrix & fallback dispatch |
| | PII & Secret Scrubber | Production Ready | Redacts credentials before upstream LLM call |
| | Custom Skills & Presets | Production Ready | Extensible skills (`@k8s-triage`, prompts) |
| | FTS5 Persistent Habit Memory| Production Ready | Local fast semantic memory without telemetry |
| **Networking & Ops** | Port Forwarding & Tunnels | Production Ready | Local, Remote, and Dynamic SOCKS5 tunnels |
| | Agentless Server Monitoring | Production Ready | Real-time CPU, RAM, Disk, Load metrics |
| | Network Diagnostics & Mesh | Production Ready | Latency matrix, ICMP/TCP ping, port scanner |
| **Commercial Tier** | Ed25519 GCC Pro Licensing | Production Ready | Hardware-bound, monotonic clock validation. Serial-key (license key) activation via GCC core `/api/v1/licenses/*` diverifikasi end-to-end 18 Des 2026 (key `CATM99-XXXXXX-X`, tier `lifetime`, features `["pro"]`, expires ~20 Des 2026). Guard backend `require_pro()` ditegakkan di semua command Pro: diagnostics, AI hosted, Security Suite, dan Directory Sync. v2.1.50: serial saja, token diperpanjang hanya pada 7 hari terakhir (`RENEW_WINDOW_SECS`). |
| | Zero-Knowledge Cloud Sync | Held (`HOLD(serial-v1)`) | Kode ada; command `pro_sync_vault` tidak terdaftar di v2.1.50. |
| | Team Space & login akun | Held (`HOLD(serial-v1)`) | 17 command akun/Team/trial/AI usage tidak terdaftar; UI-nya dikomentari. |
| | Harga di aplikasi | v2.1.50 | Serial lifetime $29 / Rp 299.000, 1 perangkat, update 2.x (`frontend/src/lib/pro/pricing.ts`). |
| | Checkout di aplikasi | Tidak ada, sesuai keputusan K-11 (31 Des 2026) | Lisensi Pro dibeli di FathStore, Creem, Gumroad, atau Shopee. Tombol di aplikasi hanya membuka `caterm.fathforce.com/#pricing`. `ProUpgradeModal` dan `open_checkout_external` tidak akan dibuat. |
| | Code signing Windows (Authenticode) | Belum | SmartScreen akan memperingatkan. |
| **Platforms & Packaging** | Linux (.rpm, .deb, .AppImage) | Production Ready | Tested on Fedora 40/41, Debian, Ubuntu |
| | Windows (.exe, portable) | Beta | NSIS packaging dengan WebView2; belum code-signed. |
| | Android (.apk) | Beta | ARM64 build tested, mobile layout synced |
| | macOS (.dmg) | Configured | Universal build recipe ready; belum diuji penuh |

## 2. Immediate Next Tasks
- [x] Integrate Custom Skills and Floating Smart Assistant in frontend UI.
- [x] Sync mobile bottom navigation and floating sheet menus with CAFramework.
- [x] Configure Minisign auto-updater manifest for production release distribution.
- [x] Finalize Product Hunt launch campaign assets and Maker's comment submission.

## 3. Belum Selesai / Perlu Verifikasi Manual (audit 18 Des 2026)
- [x] Guard backend Pro (`require_pro()`) ditegakkan di 9 command `run_*` diagnostics, AI hosted, dan 11 command Security Suite (blocker #1) — diverifikasi `cargo test -p caterm-core --lib pro` (40 passed) dan smoke test serial key nyata.
- [x] Directory & Broadcast Sync (`plan_sync`, `execute_sync`, `start_watch`) kini memanggil `require_pro()`; arch test menjaganya (20 Des 2026).
- [x] 11 command Security Suite diberi izin ACL (`build.rs` COMMANDS + `capabilities/default.json`); arch test kini ikut membaca `commands_pro_security::` (20 Des 2026). Uji fitur di aplikasi Pro: belum.
- [x] Serial-key (license key) activation end-to-end terverifikasi terhadap GCC nyata (key `CATM99-XXXXXX-X`, tier `lifetime`).
- [ ] Uji login SSH 2FA di server nyata (`pam_google_authenticator`; password+OTP, publickey+OTP).
- [ ] Uji GUI lisensi (aktivasi, revoke, batas device) lewat UI desktop; satu pembelian nyata per kanal (Shopee, Creem, Gumroad, FathStore) sampai kunci aktif.
- [ ] Code signing Windows (Authenticode) belum ada; macOS notarization bergantung secret Apple di CI.
- [ ] macOS `.dmg` belum dibangun/diuji; Android masih Beta.
- [ ] Cloud Sync, Team Space, login akun, trial = ditahan (`HOLD(serial-v1)`), v2.1.50 menjual serial saja.
- [ ] Uji aplikasi desktop v2.1.50: layar kunci tanpa login, Settings → Pro & Lisensi, aktivasi serial uji baru, splash.
- [x] `SHA256SUMS.txt` kini dibuat otomatis oleh workflow rilis di repo privat dan diunggah ke GitHub Release; file lama (v2.1.18) di root dihapus (20 Des 2026).
- [x] Arch test `splash_ready`/`splash_step` (build.rs COMMANDS) gagal sejak commit `9bc5669` — diperbaiki 20 Des 2026 (COMMANDS + izin ACL); uji visual splash di aplikasi belum.
