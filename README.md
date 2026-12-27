[README.md](https://github.com/user-attachments/files/36883374/README.md)
# V Treasure Management (VTM)

Aplikasi manajemen keuangan pribadi untuk **Android dan PC**. Logika dan UI ditulis dengan **Rust** (UI memakai Slint, tanpa WebView) sehingga ringan. Desain modern bergaya aplikasi fintech. Widget layar utama Android ditulis dengan Kotlin karena Android hanya mengizinkan widget lewat API Java/Kotlin.

## Struktur
- `core/` - logika inti (saldo, transaksi, pindah dana, riwayat, pengaturan, enkripsi, backup, bahasa). 28 unit test.
- `app/` - UI Slint (`app/ui/app.slint`) dan penghubung ke core. Satu kode untuk Android dan PC.
- `android/` - pembungkus Android: `MainActivity`, widget, dialog input cepat, manifest, Gradle.
- `tools/gen_i18n.py` - sumber tunggal teks Inggris/Indonesia. Ubah teks di sini lalu jalankan `python3 tools/gen_i18n.py`.

## Menjalankan di PC
- **Tanpa memasang apa pun:** jalankan workflow **Build Windows app** di GitHub Actions, unduh `VTM-windows` (`vtm.exe`), klik dua kali. Data tersimpan di `%APPDATA%\VTM`.
- **Dari kode sumber:** pasang Rust (di Windows juga "Build Tools for Visual Studio" dengan "Desktop development with C++"), lalu `cargo run --release -p vtm-app`.

## Membuat APK Android
- **Lewat GitHub:** jalankan workflow **Build APK**, unduh artifact `VTM-apk`.
- **Di komputer sendiri:** `./build-apk.sh` (butuh Android SDK + NDK, JDK 17, Gradle, cargo-ndk). Simpan file `vtm-release.jks`.

## Memindahkan data antara HP dan PC
Buka **Settings > Backup & transfer**. Isi kata sandi (minimal 6 karakter), tekan **Export backup**, lalu pindahkan berkas `VTM-backup.vtm` ke perangkat lain dan tekan **Import backup** dengan kata sandi yang sama. Impor **mengganti seluruh data** di perangkat itu (perlu ketuk dua kali). Di PC, berkas cadangan disimpan dan dibaca dari folder data aplikasi.

## Fitur
- Beranda: total saldo gabungan, logo + nominal tiap akun berbaris kecil di bawah total, tombol **Income / Expense / Transfer**, dan daftar aktivitas terbaru. Form pemasukan/pengeluaran muncul sebagai lembar di beranda sehingga perubahan saldo langsung terlihat.
- Tanggal otomatis terisi hari ini (bisa diubah), pilihan akun, nominal cepat (diatur di Settings), keterangan cepat: pengeluaran menawarkan Makanan/Minuman, Main, Belanja, TopUp, Game; pemasukan menawarkan **Gaji**.
- Halaman **Accounts**: detail pembagian uang (bar distribusi, persentase tiap akun), ubah saldo, hapus akun, tambah akun (tunai/e-wallet) dengan logo opsional.
- **Transfer** antar akun (tunai ke e-wallet dan sebaliknya, e-wallet ke e-wallet).
- **History** per tahun/bulan/tanggal: pemasukan hijau, pengeluaran merah.
- Settings > Personalize: terang/gelap, 18 warna siap pakai **dan pemilih warna kustom** (warna, intensitas, kecerahan), latar header polos/gradasi/impor gambar sendiri. Settings > Language: English (default) / Indonesia.
- Widget 4x2 (Android): total besar, hingga 4 akun, tombol mata (angka `Rp ......` sampai ditekan, tersembunyi lagi setelah 30 detik), tombol input pemasukan/pengeluaran tanpa membuka aplikasi.

## Keamanan
- **Tanpa passcode** agar aplikasi cepat dibuka. Data tetap terenkripsi (XChaCha20-Poly1305) dengan kunci acak yang disimpan di penyimpanan terproteksi Android Keystore. Konsekuensinya: siapa pun yang bisa membuka ponsel Anda bisa membuka aplikasi ini. Gunakan kunci layar ponsel.
- Di PC kunci disimpan di berkas `vtm.key` di samping data (hanya mencegah orang awam membaca). Gunakan password akun Windows dan enkripsi disk (BitLocker) untuk perlindungan nyata.
- Aplikasi **tidak punya izin INTERNET**, jadi data tidak bisa keluar dari ponsel. Backup cloud Android dimatikan. Screenshot diizinkan (tidak diblokir).
- Berkas backup dienkripsi dengan kata sandi (Argon2id + XChaCha20-Poly1305). Kata sandi yang lupa tidak bisa dipulihkan.
- Semua input divalidasi. Gambar logo/latar didekode dengan batas ukuran lalu di-encode ulang. Data dari widget divalidasi ulang sebelum dipakai.
- Pada sebagian HP, Android Keystore gagal membuat kunci. Dalam kasus itu aplikasi tetap berjalan dengan menyimpan kunci di penyimpanan privat aplikasi (terisolasi oleh Android, tetapi tanpa perlindungan perangkat keras Keystore). Jika aplikasi gagal membuka data, layar menampilkan alasan teknisnya.
- Jika data aplikasi Android dihapus (Clear data/copot pasang), kunci ikut hilang dan data tidak bisa dibuka. Buat backup secara berkala.


## Update: transisi, grafik, widget
- **Navigasi:** tombol bawah memakai transisi morph (pil bergeser dan halaman memudar/membesar). Pindah halaman lewat swipe sudah dihapus supaya scroll tidak terganggu.
- **Grafik Riwayat:** garis hijau = pemasukan, merah = pengeluaran. Hanya hari/bulan/tahun yang punya data yang muncul, jadi sumbu horizontal bertambah sendiri. Atur di Settings > Graph (tampil/sembunyi dan harian/bulanan/tahunan). Harian dan bulanan mengikuti tahun (dan bulan) yang dipilih di filter Riwayat; tahunan memakai semua data.
- **Keterangan:** chip "Other/Lainnya" ada di input pemasukan dan pengeluaran, juga di dialog widget.
- **Widget:** warnanya mengikuti warna aksen di Personalize (berubah saat aplikasi dibuka dan warna dipilih). Tombol mata sekarang membuka activity tak terlihat, bukan broadcast, karena HyperOS/MIUI membuang broadcast ke aplikasi yang tidak sedang berjalan.


## Update: akun, tabungan, default
- **Tombol Back HP:** menutup form/lembar yang terbuka, keluar dari submenu Settings, lalu kembali ke halaman sebelumnya. Aplikasi baru tertutup bila Back ditekan di Home.
- **Form:** kolom input hanya aktif (keyboard muncul) saat diketuk, bukan saat jari lewat sambil scroll. Tombol/chip memindahkan fokus dulu supaya teks yang sedang diketik (termasuk saran keyboard) ikut tersimpan sebelum dibaca.
- **Nominal cepat** ditampilkan 3 kolom ke bawah (tanpa geser). Lembar Income/Expense dan Edit account bisa ditarik ke bawah dari garis di atasnya untuk menutup.
- **Tombol bawah** memudar dari halaman asal ke halaman tujuan secara langsung (halaman di antaranya dilewati).
- **Accounts:** ikon pensil mengubah nama dan jenis (Cash/E-Wallet); tahan pegangan tiga garis lalu geser untuk mengurutkan. Urutan itu dipakai di Home dan widget.
- **Logo** dipotong menjadi lingkaran saat dipilih (logo lama ikut dibulatkan saat ditampilkan).
- **Settings > Default account:** akun awal untuk form pemasukan dan pengeluaran (juga di dialog widget).
- **Batalkan** (merah) di bawah Simpan pada form pemasukan/pengeluaran.
- **Tabungan:** ikon tiga emas batangan di sebelah ikon mata (halaman Accounts). Nominalnya terpisah: tidak masuk total di Home maupun widget.

## Update 4

- Settings > Layout of choices: accounts / notes / quick amounts can wrap downwards (default) or scroll sideways.
- Settings > Note options: add, rename, delete and reorder income and expense notes.
- Milestones (cart button on Home): title, optional http(s) link, optional picture.
- Transfer: money can go to / come from a savings pot; it shows in History (neutral colour).
- History > Recap: pick months or a whole year, download PDF or CSV (transfers are not counted).
  Android uses the system save dialog; the desktop build writes to the data folder and has no file chooser (use `VTM_DEV_IMAGE` for pictures).
