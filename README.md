# V Treasure Management (VTM)

**Bahasa Indonesia** · [English](#english)

Aplikasi keuangan pribadi yang ringan, **offline**, dan aman. Ditulis dengan **Rust** dan **Slint**. Target utama: Android (minSdk 26). Versi PC juga tersedia.

## Fitur

- Saldo total dan saldo per akun (tunai, e-wallet). Saldo awal diisi manual.
- Pemasukan dan pengeluaran dengan tanggal otomatis (bisa diubah) dan pilihan akun.
- Transfer antar akun, serta ke/dari tabungan. Semuanya tampil di Riwayat.
- Riwayat berwarna (hijau masuk, merah keluar) dan grafik harian/bulanan/tahunan.
- **Rekap**: pilih satu atau beberapa bulan, atau satu tahun, lalu unduh **PDF** atau **CSV**. Transfer tidak dihitung.
- **Milestone**: daftar barang/target dengan judul, link (opsional), dan gambar.
- Widget layar utama: saldo disembunyikan (titik) sampai tombol mata diketuk, plus input pemasukan/pengeluaran cepat.
- Nominal cepat dan pilihan catatan yang bisa diatur (tambah, ubah, hapus, urutkan).
- Tata letak pilihan akun/catatan/nominal: turun (default) atau geser horizontal.
- Tema gelap/terang, warna aksen, latar gradien atau gambar sendiri.
- Bahasa Indonesia dan Inggris. Logo e-wallet opsional.

## Privasi dan keamanan

- Semua data tersimpan di perangkat. Aplikasi **tidak meminta izin INTERNET**, tanpa iklan dan pelacakan.
- Data dienkripsi dengan XChaCha20-Poly1305 memakai kunci acak per perangkat.
- Backup portabel dilindungi kata sandi.
- `allowBackup=false`: data tidak ikut backup cloud Android.
- Link milestone hanya dibuka jika berupa http/https yang valid.
- **Tidak ada passcode** (pilihan desain agar cepat dibuka). Keamanan bergantung pada kunci layar perangkatmu.

## Pasang di Android

1. Buka tab **Actions** > build **Build APK** terbaru > unduh artifact **VTM-apk** dan ekstrak.
2. Izinkan pemasangan dari sumber tidak dikenal, lalu pasang file `.apk`.
3. Tanpa secret tanda tangan, CI memakai kunci sementara, sehingga **aplikasi lama harus dihapus** sebelum memasang build baru (data ikut terhapus, buat backup dulu).
4. Agar bisa update tanpa hapus, isi secret `VTM_KEYSTORE_B64` (keystore base64) dan `VTM_KEYSTORE_PASSWORD` di Settings > Secrets and variables > Actions.

## Jalankan di PC

```
cargo run -p vtm-app --release
```

Di Windows butuh Rust (rustup) dan Visual C++ Build Tools. Versi PC tidak punya pemilih file asli: ekspor rekap disimpan di folder data aplikasi.

## Membangun dari sumber

```
cargo test --workspace     # tes logika (core) dan aplikasi
cargo build -p vtm-app     # build debug PC
```

APK dibangun oleh workflow `.github/workflows/build-apk.yml` (butuh Android SDK/NDK dan JDK, sudah diatur di CI). Workflow `build-windows.yml` membuat versi Windows.

## Struktur proyek

| Folder | Isi |
|---|---|
| `core/` | Logika murni: buku kas, enkripsi, rekap, ekspor PDF/CSV, beserta tes |
| `app/` | Antarmuka Slint dan kode Rust penghubung |
| `android/` | Kotlin: Bridge, widget, input cepat, activity |
| `tools/gen_i18n.py` | Sumber tunggal terjemahan |

## Menambah atau mengubah teks

Ubah daftar di `tools/gen_i18n.py` (format `("kunci", "English", "Indonesia")`), lalu jalankan `python3 tools/gen_i18n.py`. Ini membuat ulang `core/src/i18n.rs`, `app/ui/tr.slint`, dan `app/src/tr_gen.rs`.

## Batasan yang diketahui

- Bagian khusus Android (widget, tombol Back, JNI, dialog simpan file) diuji lewat CI dan beberapa perangkat saja. Laporkan jika ada masalah lewat Issues.
- Notifikasi pulau (Hyper Island) Xiaomi belum didukung.
- Rekap PDF memakai font Latin-1; karakter di luar itu tampil sebagai `?` (CSV tetap UTF-8 penuh).

## Riwayat perubahan

- **Update 4**: pilihan tata letak, edit pilihan catatan, Milestone, transfer ke tabungan, Rekap PDF/CSV.
- **Update 3**: tombol Back Android, fokus input yang lebih aman, sheet bisa ditarik turun.
- **Update 2**: edit dan urut akun, logo bulat, akun default, halaman Tabungan tersembunyi.
- **Update 1**: transisi navigasi, grafik riwayat, catatan "Other", perbaikan widget.
- **Awal**: desain modern, tanpa passcode, dukungan PC, halaman Akun.

## Lisensi

MIT. Lihat berkas `LICENSE`.

---

<a name="english"></a>
# V Treasure Management (VTM) — English

A lightweight, **offline**, private personal-finance app written in **Rust** with **Slint**. Main target: Android (minSdk 26). A desktop build is also available.

## Features

- Total balance plus per-account balances (cash, e-wallets); opening amounts entered manually.
- Income and expenses with an automatic (editable) date and an account choice.
- Transfers between accounts, and to/from savings, all shown in History.
- Colour-coded history (green income, red expense) and daily/monthly/yearly charts.
- **Recap**: pick one or several months, or a whole year, and download a **PDF** or **CSV**. Transfers are not counted.
- **Milestones**: things you are saving for, with a title, optional link and picture.
- Home-screen widget: balances hidden as dots until you tap the eye button, plus quick income/expense entry.
- Configurable quick amounts and note options (add, rename, delete, reorder).
- Choice lists for accounts/notes/amounts can wrap downwards (default) or scroll sideways.
- Dark/light theme, accent colours, gradient or custom backgrounds.
- English and Indonesian. Optional e-wallet logos.

## Privacy and security

- All data stays on the device. The app requests **no INTERNET permission**; no ads, no tracking.
- Data is encrypted with XChaCha20-Poly1305 using a random per-device key.
- Portable backups are password-protected.
- `allowBackup=false`: data is excluded from Android cloud backup.
- Milestone links open only if they are valid http/https URLs.
- **No passcode** (a design choice for fast opening). Protection relies on your device's screen lock.

## Install on Android

1. Open **Actions** > the latest **Build APK** run > download the **VTM-apk** artifact and unzip it.
2. Allow installs from unknown sources and install the `.apk`.
3. Without signing secrets, CI uses a temporary key, so you must **uninstall the old app** before installing a new build (this erases its data; make a backup first).
4. For in-place updates, set the secrets `VTM_KEYSTORE_B64` (base64 keystore) and `VTM_KEYSTORE_PASSWORD` under Settings > Secrets and variables > Actions.

## Run on PC

```
cargo run -p vtm-app --release
```

Windows needs Rust (rustup) and the Visual C++ Build Tools. The desktop build has no native file chooser: recap exports are written to the app's data folder.

## Build from source

```
cargo test --workspace     # core logic and app tests
cargo build -p vtm-app     # desktop debug build
```

The APK is built by `.github/workflows/build-apk.yml` (needs Android SDK/NDK and a JDK, set up in CI). `build-windows.yml` builds the Windows version.

## Project layout

| Folder | Contents |
|---|---|
| `core/` | Pure logic: ledger, encryption, recap, PDF/CSV export, with tests |
| `app/` | Slint UI and the Rust glue |
| `android/` | Kotlin: Bridge, widget, quick entry, activities |
| `tools/gen_i18n.py` | Single source of translations |

## Changing text

Edit the list in `tools/gen_i18n.py` (`("key", "English", "Indonesian")`), then run `python3 tools/gen_i18n.py`. It regenerates `core/src/i18n.rs`, `app/ui/tr.slint` and `app/src/tr_gen.rs`.

## Known limitations

- Android-specific parts (widget, Back button, JNI, save dialog) are tested through CI and a few devices only. Please report problems via Issues.
- Xiaomi Hyper Island notifications are not supported.
- The recap PDF uses a Latin-1 font; other characters show as `?` (CSV stays full UTF-8).

## Changelog

- **Update 4**: layout options, editable note options, Milestones, transfers to savings, PDF/CSV Recap.
- **Update 3**: Android Back button, safer input focus, draggable sheets.
- **Update 2**: account edit and reorder, round logos, default accounts, hidden Savings page.
- **Update 1**: navigation transitions, history charts, "Other" note, widget fixes.
- **Initial**: modern design, no passcode, PC support, Accounts page.

## License

MIT. See the `LICENSE` file.
