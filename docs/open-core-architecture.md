# CATerm Open-Core vs Pro Extension Architecture

> Keputusan dan rincian teknis pemisahan (plugin Tauri, `run_with`): lihat [ADR-0001](adr-0001-pro-extension-point.md). Aplikasi yang dirilis hanya satu: lihat [ADR-0002](adr-0002-single-app-distribution.md).

## 1. Executive Summary

CATerm mengadopsi model pemisahan arsitektur **Open-Core**:
- **Community Edition (Open-Core / MIT):** Bebas dan terbuka untuk umum. Seluruh fitur lokal (SSH PTY, SFTP Dual-Pane, Zero-Knowledge Local Vault, Local Terminal Monitoring, Command Logs/Audit, Local Snippets, TOFU Anti-MITM, CLI `catermctl`, serta BYO AI API Key unlimited) berjalan tanpa batasan dan tanpa ketergantungan server.
- **Pro Extension (Commercial Tier / Closed/Proprietary Module):** Fitur yang mengonsumsi resource cloud, fleet synchronization, atau enkripsi online enterprise diisolasi dalam modul terpisah (`caterm-pro`).

Tujuan utama pemisahan ini adalah **mencegah bypass lisensi hanya dengan mengubah `isPro = true` di source code lokal**.

---

## 2. Dua repo

| Repo | Isi | Lisensi |
| :--- | :--- | :--- |
| `cecepazhar/caterm` (publik) | `caterm-core`, `caterm-cli`, `caterm-app`, frontend kedua edisi | MIT |
| Repo privat CATerm Pro | Plugin Tauri `caterm-pro` (Security Suite, diagnostik jaringan, Directory Sync) dan aplikasi Pro; repo publik dipakai sebagai submodule `oss/` | Komersial |

## 3. Isolasi binary

`cargo build -p caterm-app` menghasilkan edisi Community. Kode Pro tidak ada di repo ini, jadi tidak ikut di-compile. Memanggil `plugin:caterm-pro|<command>` dari Community ditolak ACL Tauri, juga bila frontend diubah.

Edisi Pro memanggil `caterm_app_lib::run_with` dengan plugin tambahan. Setiap command Pro tetap memeriksa lisensi lewat `caterm_core::pro::require_pro()`.

---

## 4. UI Pro Gate Guard (`frontend`)

Di frontend, perlindungan visual dan reaktif disediakan oleh komponen `ProGate.svelte` (`frontend/src/lib/components/ProGate.svelte`):
- Membungkus komponen konten yang sensitif Pro via slot/snippet.
- Jika `!pro.isPro`:
  - Menampilkan overlay gelap dengan backdrop blur (`backdrop-blur-md`).
  - Ikon gembok emas `🔒` dengan efek subtle pulse.
  - Judul "Fitur Pro Eksklusif", deskripsi fitur, tombol **Beli Pro** (harga sekali bayar dari `pricing.ts`), dan tombol **Masukkan serial** ke Settings → Pro & Lisensi.
  - ProGate hanya tampilan; penegakan ada di backend (`require_pro()`).
- Titik integrasi UI:
  1. `Network Diagnostics & Server Benchmark Pro` (Tab Benchmark di `NetworkAuditModal.svelte`).
  2. `Mesh Latency Matrix & Diagnostics Lab Pro` (Tab Mesh & Tools di `NetworkAuditModal.svelte`).
  3. `Directory & Broadcast Sync Pro` (`DirectorySync.svelte` di SFTP modal dan shortcut toggle Broadcast input di `+layout.svelte`).

---

## 5. Matriks Keamanan & Anti-Tampering

| Vektor Serangan | Mitigasi Arsitektur |
| :--- | :--- |
| Clone repo & set `isPro = true` di JS/TS | Modul backend Pro tidak ada di binary Community; request RPC akan gagal atau kode tidak ter-link. |
| Fake Token di local storage/SQLite | Token diverifikasi kriptografis Ed25519 menggunakan compiled-in public key; token tanpa signature valid ditolak. |
| Mundurkan jam sistem (Clock Rollback) | Monotonic clock ratchet menolak token jika `now` mundur melampaui toleransi jitter (300 detik). |
| MITM Proxy / Local GCC server palsu | Handshake ephemeral key dan public key pinning mencegah server palsu menerbitkan token tanpa private key resmi. |
