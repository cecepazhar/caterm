# ADR-0002: Satu aplikasi CATerm untuk semua orang

- **Status:** Diputuskan pemilik (23 Desember 2026), berlaku mulai v2.1.50
- **Lingkup:** aplikasi mana yang dirilis, dan alamat update mana yang menyajikannya
- **Melengkapi:** [ADR-0001](adr-0001-pro-extension-point.md). Pemisahan repo dan plugin tidak berubah.

## Konteks

Setelah kode Pro pindah ke repo privat, ada dua aplikasi yang bisa dibangun: Community (repo ini) dan Pro (repo privat). Bila keduanya dirilis, setiap versi berlipat dua untuk setiap platform dan format. Pembeli juga harus memasang aplikasi lain sebelum serialnya berguna.

## Keputusan

1. **Yang dirilis hanya satu aplikasi, "CATerm"**, dibangun dari repo privat: kode repo ini ditambah plugin `caterm-pro`.
2. **Tanpa serial, aplikasi itu gratis tanpa batas waktu.** Memasukkan serial di Settings → Pro & Lisensi membuka fitur Pro di tempat, tanpa memasang ulang.
3. **Repo ini tetap MIT dan tetap bisa dibangun sendiri.** Hasilnya edisi Community, tanpa kode Pro. Edisi ini tidak dirilis sebagai unduhan.
4. **Satu versi untuk kedua repo.** Repo privat memeriksanya lewat test.
5. Status Pro tersimpan di vault, bukan di aplikasi. Update atau pasang ulang aplikasi tidak menghapusnya selama folder data masih ada.

## Alamat update

Aplikasi resmi hanya memakai `https://caterm.fathforce.com/api/releases/caterm-pro/latest.json`. Aturan di ADR-0001 tetap berlaku: config-nya tidak memuat alamat lama.

Pengguna v2.1.49 ke bawah hanya mengecek dua alamat lama:

- `https://caterm.fathforce.com/api/releases/caterm/latest.json`
- `https://github.com/cecepazhar/caterm/releases/latest/download/latest.json`

Karena itu, **mulai v2.1.50 kedua alamat lama harus menyajikan manifest aplikasi resmi yang sama**, ditandatangani dengan kunci updater yang sama. Cara termudah: kedua alamat di server mengalihkan (302) ke `latest.json` di GitHub Releases, sehingga isinya tidak bisa berbeda. Tanpa ini, pengguna lama tidak menerima update, atau mendapat aplikasi yang tidak bisa memakai serial. Build Community tidak boleh terbit di alamat mana pun.

## Konsekuensi

- Installer resmi memuat kode Pro yang tidak berlisensi MIT, termasuk bagi pengguna gratis. EULA dan halaman unduhan harus mengatakannya.
- Kode Pro ada di komputer semua orang. `require_pro()` bisa dibobol dengan mengubah binary. Risiko ini diterima; obfuscation atau anti-debug tidak ditambahkan tanpa keputusan pemilik.
- Rilis dibangun oleh workflow di repo privat. Hasilnya menjadi draf di GitHub Releases repo ini, dan baru terbit setelah pemilik menekan Publish. Repo ini tidak punya workflow rilis, jadi tag di sini tidak menerbitkan apa pun.
- Orang yang membangun sendiri dari repo ini memakai config dengan alamat lama, jadi tombol update akan menawarkan aplikasi resmi. Mereka perlu mengganti atau menghapus `plugins.updater.endpoints` bila tidak menginginkannya.
- Petunjuk "pasang aplikasi CATerm resmi" di Settings dan ProGate hanya tampil di build Community.

## Yang tidak boleh dilakukan

- Merilis build Community sebagai unduhan atau update.
- Mengganti identifier `com.fathforce.caterm`: vault pengguna tidak akan ditemukan.
- Membuat edisi terpisah per platform atau per toko. Perbedaan untuk toko aplikasi cukup berupa pengaturan build.
