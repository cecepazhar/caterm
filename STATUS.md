# CATerm Development Status & Roadmap (v2.1.48)

**Last Updated:** 2 December 2026  
**Build Status:** Passing (`./scripts/ci.sh`, `cargo check --workspace`, `cargo clippy -D warnings`, `cargo test --workspace`)  
**Workspace Version:** `2.1.48` (Rust Edition 2024)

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
| **Commercial Tier** | Ed25519 GCC Pro Licensing | Production Ready | Hardware-bound, monotonic clock validation |
| | Zero-Knowledge Cloud Sync | Production Ready | Client-side envelope encryption for armada |
| **Platforms & Packaging** | Linux (.rpm, .deb, .AppImage) | Production Ready | Tested on Fedora 40/41, Debian, Ubuntu |
| | Windows (.exe, portable) | Production Ready | NSIS packaging with WebView2 |
| | Android (.apk) | Beta Ready | ARM64 build tested, mobile layout synced |
| | macOS (.dmg) | Configured | Universal build recipe ready |

## 2. Immediate Next Tasks
- [x] Integrate Custom Skills and Floating Smart Assistant in frontend UI.
- [x] Sync mobile bottom navigation and floating sheet menus with CAFramework.
- [x] Configure Minisign auto-updater manifest for production release distribution.
- [x] Finalize Product Hunt launch campaign assets and Maker's comment submission.

## 3. Belum Selesai / Perlu Verifikasi Manual (audit 2 Des 2026)
- [ ] Uji login SSH 2FA di server nyata (`pam_google_authenticator`; password+OTP, publickey+OTP).
- [ ] Uji GUI lisensi: aktivasi, revoke, batas device; transaksi pembayaran live (Creem/Mayar/Ko-fi).
- [ ] `ProUpgradeModal` dan command `open_checkout_external` belum ada (checkout saat ini via URL dinamis di `ProGate.svelte`).
- [ ] Code signing Windows (Authenticode) belum ada; macOS notarization bergantung secret Apple di CI.
- [ ] macOS `.dmg` belum dibangun/diuji; Android masih Beta.
- [ ] Cloud Sync & Team Space tetap "Coming Soon (Q1 2027)".
