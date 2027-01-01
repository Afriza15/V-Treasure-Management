# V Treasure Management (VTM)

**Bahasa Indonesia** · [English](#english)

Aplikasi keuangan pribadi yang ringan, **offline**, dan aman. Ditulis dengan **Rust** dan **Slint**. Target utama: Android (minSdk 26). Versi PC juga tersedia.

## Fitur

- Saldo total dan saldo per akun (tunai, e-wallet). Saldo awal diisi manual.
- Transfer antar akun, serta ke/dari tabungan. Semuanya tampil di Riwayat.
- **Rekap**: pilih satu atau beberapa bulan, atau satu tahun, lalu unduh **PDF** atau **CSV**. Transfer tidak dihitung.
- **Milestone**: daftar barang/target dengan judul, link (opsional), dan gambar.
- Widget layar utama: saldo disembunyikan (titik) sampai tombol mata diketuk, plus input pemasukan/pengeluaran cepat.

## Privasi dan keamanan

- Semua data tersimpan di perangkat. Aplikasi **tidak meminta izin INTERNET**, tanpa iklan dan pelacakan.
- Backup portabel dilindungi kata sandi.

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


---

<a name="english"></a>
# V Treasure Management (VTM) — English

A lightweight, **offline**, private personal-finance app written in **Rust** with **Slint**. Main target: Android (minSdk 26). A desktop build is also available.

## Features

- Total balance plus per-account balances (cash, e-wallets); opening amounts entered manually.
- Transfers between accounts, and to/from savings, all shown in History.
- **Recap**: pick one or several months, or a whole year, and download a **PDF** or **CSV**. Transfers are not counted.
- **Milestones**: things you are saving for, with a title, optional link and picture.
- Home-screen widget: balances hidden as dots until you tap the eye button, plus quick income/expense entry.

## Privacy and security

- All data stays on the device. The app requests **no INTERNET permission**; no ads, no tracking.
- Portable backups are password-protected.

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

