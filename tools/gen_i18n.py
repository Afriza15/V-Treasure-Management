#!/usr/bin/env python3
"""Single source of truth for UI text. Run from the repo root: python3 tools/gen_i18n.py
Writes core/src/i18n.rs, app/ui/tr.slint and app/src/tr_gen.rs."""
S = [
 ("app_name","V Treasure Management","V Treasure Management"),
 ("total_balance","Total balance","Total saldo"),
 ("accounts","Accounts","Akun"),
 ("home","Home","Beranda"),
 ("transfer","Transfer","Pindah"),
 ("history","History","Riwayat"),
 ("settings","Settings","Pengaturan"),
 ("income","Income","Pemasukan"),
 ("expense","Expense","Pengeluaran"),
 ("amount","Amount","Nominal"),
 ("date","Date","Tanggal"),
 ("account","Account","Akun"),
 ("note","Note","Keterangan"),
 ("save","Save","Simpan"),
 ("from","From","Dari"),
 ("to","To","Ke"),
 ("swap","Swap","Tukar"),
 ("add_account","Add account","Tambah akun"),
 ("account_name","Name","Nama"),
 ("opening_balance","Starting balance","Saldo awal"),
 ("pick_logo","Choose logo (optional)","Pilih logo (opsional)"),
 ("logo_ready","Logo selected","Logo dipilih"),
 ("year","Year","Tahun"),
 ("month","Month","Bulan"),
 ("day","Day","Hari"),
 ("all","All","Semua"),
 ("personalize","Personalize","Personalisasi"),
 ("language","Language","Bahasa"),
 ("theme","Theme","Tema"),
 ("dark","Dark","Gelap"),
 ("light","Light","Terang"),
 ("accent_color","Accent color","Warna aksen"),
 ("custom_color","Custom color","Warna kustom"),
 ("c_hue","Color","Warna"),
 ("c_sat","Intensity","Intensitas"),
 ("c_val","Brightness","Kecerahan"),
 ("background","Background","Latar belakang"),
 ("bg_import","Import image","Impor gambar"),
 ("quick_amounts","Quick amounts","Nominal cepat"),
 ("quick_amounts_hint","Comma separated, e.g. 5000, 10000","Pisahkan dengan koma, mis. 5000, 10000"),
 ("backup","Backup & transfer","Cadangan & pindah data"),
 ("backup_hint","Move your data between phone and PC. The backup file is encrypted with the password below. Importing replaces all data on this device.","Pindahkan data antara HP dan PC. Berkas cadangan dienkripsi dengan kata sandi di bawah. Impor akan mengganti semua data di perangkat ini."),
 ("backup_password","Backup password (min. 6)","Kata sandi cadangan (min. 6)"),
 ("export_btn","Export backup","Ekspor cadangan"),
 ("import_btn","Import backup","Impor cadangan"),
 ("import_confirm","Tap again to replace all data","Ketuk lagi untuk mengganti semua data"),
 ("exported","Backup saved","Cadangan tersimpan"),
 ("imported","Backup restored","Cadangan dipulihkan"),
 ("err_backup","Wrong password or invalid backup","Kata sandi salah atau cadangan tidak valid"),
 ("welcome_setup","Add your cash and e-wallets to get started","Tambahkan tunai dan e-wallet untuk memulai"),
 ("activity","Activity","Aktivitas"),
 ("see_all","See all","Lihat semua"),
 ("no_data","Nothing here yet","Belum ada data"),
 ("distribution","Money distribution","Pembagian uang"),
 ("cash","Cash","Tunai"),
 ("ewallet","E-Wallet","E-Wallet"),
 ("cat_food","Food/Drink","Makanan/Minuman"),
 ("cat_play","Play","Main"),
 ("cat_shop","Shopping","Belanja"),
 ("cat_topup","TopUp","TopUp"),
 ("cat_game","Game","Game"),
 ("salary","Salary","Gaji"),
 ("cat_other","Other","Lainnya"),
 ("cancel","Cancel","Batalkan"),
 ("edit_account","Edit account","Ubah akun"),
 ("account_type","Type","Jenis"),
 ("drag_hint","Hold the handle and drag to reorder","Tahan pegangan lalu geser untuk mengurutkan"),
 ("default_account","Default account","Akun default"),
 ("default_income","Default for income","Default pemasukan"),
 ("default_expense","Default for expense","Default pengeluaran"),
 ("default_hint","This account is preselected when you add an entry.","Akun ini terpilih otomatis saat menambah catatan."),
 ("savings","Savings","Tabungan"),
 ("savings_total","Total savings","Total tabungan"),
 ("savings_hint","Kept apart: not part of your balance or widget.","Terpisah: tidak masuk ke saldo maupun widget."),
 ("new_pot","New savings","Tabungan baru"),
 ("pot_name","Savings name","Nama tabungan"),
 ("pot_add","Add","Tambah"),
 ("pot_take","Take out","Ambil"),
 ("graph","Graph","Grafik"),
 ("graph_show","Show graph on History","Tampilkan grafik di Riwayat"),
 ("graph_period","Graph period","Periode grafik"),
 ("g_daily","Daily","Harian"),
 ("g_monthly","Monthly","Bulanan"),
 ("g_yearly","Yearly","Tahunan"),
 ("on","On","Aktif"),
 ("off","Off","Mati"),
 ("transfer_label","Transfer","Pindah dana"),
 ("income_total","In","Masuk"),
 ("expense_total","Out","Keluar"),
 ("edit_balance","Edit balance","Ubah saldo"),
 ("remove","Remove","Hapus"),
 ("today","Today","Hari ini"),
 ("set_btn","Set","Atur"),
 ("back","Back","Kembali"),
 ("saved","Saved","Tersimpan"),
 ("deleted","Deleted","Dihapus"),
 ("transfer_done","Transfer saved","Pemindahan tersimpan"),
 ("err_amount","Enter a valid amount","Masukkan nominal yang valid"),
 ("err_date","Use date format YYYY-MM-DD","Gunakan format tanggal YYYY-MM-DD"),
 ("err_funds","Not enough balance","Saldo tidak cukup"),
 ("err_same","Choose two different accounts","Pilih dua akun yang berbeda"),
 ("err_name","Enter a name","Masukkan nama"),
 ("err_account","Choose an account","Pilih akun"),
 ("err_image","Image must be PNG or JPEG and small enough","Gambar harus PNG atau JPEG dan ukurannya kecil"),
 ("err_short","Password must be at least 6 characters","Kata sandi minimal 6 karakter"),
 ("err_generic","Something went wrong","Terjadi kesalahan"),
 ("err_inuse","Account has history and cannot be removed","Akun memiliki riwayat dan tidak bisa dihapus"),
 ("load_error","Your data could not be opened","Data tidak dapat dibuka"),
 ("edit","Edit","Ubah"),
 ("recap","Recap","Rekap"),
 ("recap_title","History recap","Rekap riwayat"),
 ("recap_hint","Pick one or more months, or a whole year. Transfers are not counted.","Pilih satu atau beberapa bulan, atau satu tahun penuh. Pemindahan dana tidak dihitung."),
 ("recap_months","Months","Bulan"),
 ("recap_year","Whole year","Satu tahun"),
 ("clear","Clear","Kosongkan"),
 ("net","Net","Selisih"),
 ("entries","entries","catatan"),
 ("recap_pdf","Download PDF","Unduh PDF"),
 ("recap_csv","Download CSV","Unduh CSV"),
 ("recap_saved","Recap saved","Rekap tersimpan"),
 ("recap_empty","Nothing to recap in this period","Tidak ada data pada periode ini"),
 ("by_month","By month","Per bulan"),
 ("income_by_note","Income by note","Pemasukan per keterangan"),
 ("expense_by_note","Expense by note","Pengeluaran per keterangan"),
 ("transactions","Transactions","Transaksi"),
 ("page","Page","Halaman"),
 ("generated","Generated","Dibuat"),
 ("total","Total","Total"),
 ("no_note","(no note)","(tanpa keterangan)"),
 ("kind","Type","Jenis"),
 ("recap_excluded","Transfers and savings moves are not counted.","Pemindahan dana dan tabungan tidak dihitung."),
 ("recap_more","more entries, see the CSV file","catatan lainnya, lihat berkas CSV"),
 ("milestone","Milestones","Milestone"),
 ("milestone_new","New milestone","Milestone baru"),
 ("milestone_edit","Edit milestone","Ubah milestone"),
 ("milestone_title","Title","Judul"),
 ("milestone_link","Link (optional)","Tautan (opsional)"),
 ("milestone_hint","Things you are saving up for. Not part of your balance.","Hal yang ingin kamu raih atau beli. Tidak masuk ke saldo."),
 ("image_choose","Choose image","Pilih gambar"),
 ("image_change","Change image","Ganti gambar"),
 ("image_remove","Remove image","Hapus gambar"),
 ("open_link","Open link","Buka tautan"),
 ("tap_delete","Tap again to delete","Ketuk lagi untuk menghapus"),
 ("err_link","Enter a valid web link (http or https)","Masukkan tautan web yang valid (http atau https)"),
 ("err_limit","Too many items","Terlalu banyak item"),
 ("to_savings","To savings","Ke tabungan"),
 ("from_savings","From savings","Dari tabungan"),
 ("layout","Layout of choices","Tata letak pilihan"),
 ("layout_hint","Choose how each list of choices is shown: all downwards, or in a row you swipe sideways.","Pilih tampilan tiap daftar pilihan: semua ke bawah, atau satu baris yang digeser ke samping."),
 ("layout_accounts","Cash / e-wallet","Cash / e-wallet"),
 ("layout_notes","Notes","Keterangan"),
 ("layout_amounts","Quick amounts","Nominal cepat"),
 ("layout_down","Down","Ke bawah"),
 ("layout_swipe","Swipe","Geser"),
 ("note_options","Note options","Pilihan keterangan"),
 ("note_hint","Add, rename, remove and reorder the choices under the note field.","Tambah, ubah nama, hapus dan atur urutan pilihan di bawah kolom keterangan."),
 ("note_new","New option","Opsi baru"),
 ("note_add","Add","Tambah"),
 ("err_dup","That option already exists","Opsi itu sudah ada"),
 ("months","Jan,Feb,Mar,Apr,May,Jun,Jul,Aug,Sep,Oct,Nov,Dec","Jan,Feb,Mar,Apr,Mei,Jun,Jul,Agu,Sep,Okt,Nov,Des"),
]
import re
assert len({k for k,_,_ in S}) == len(S)
def esc(x): return x.replace('\\','\\\\').replace('"','\\"')

rs = ['//! GENERATED by tools/gen_i18n.py - do not edit by hand.\n',
      'use crate::ledger::Lang;\n\n/// (key, English, Indonesian)\npub const STRINGS: &[(&str, &str, &str)] = &[\n']
for k,e,i in S: rs.append(f'    ("{k}", "{esc(e)}", "{esc(i)}"),\n')
rs.append('''];

pub fn t(lang: Lang, key: &str) -> &'static str {
    for (k, en, id) in STRINGS {
        if *k == key {
            return match lang {
                Lang::En => en,
                Lang::Id => id,
            };
        }
    }
    "?"
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn keys_unique_and_both_languages_filled() {
        let mut seen = HashSet::new();
        for (k, en, id) in STRINGS {
            assert!(seen.insert(*k), "duplicate key {k}");
            assert!(!en.is_empty() && !id.is_empty(), "empty text for {k}");
        }
    }

    #[test]
    fn lookup() {
        assert_eq!(t(Lang::En, "income"), "Income");
        assert_eq!(t(Lang::Id, "income"), "Pemasukan");
        assert_eq!(t(Lang::En, "nope"), "?");
    }
}
''')
open('core/src/i18n.rs','w').write(''.join(rs))

keys=[k for k,_,_ in S if k!='months']
sl=['// GENERATED by tools/gen_i18n.py - do not edit by hand.\nexport global Tr {\n']
for k in keys: sl.append(f'    in property <string> {k.replace("_","-")};\n')
sl.append('}\n')
open('app/ui/tr.slint','w').write(''.join(sl))

rr=['// GENERATED by tools/gen_i18n.py - do not edit by hand.\nuse crate::{MainWindow, Tr};\nuse slint::ComponentHandle;\nuse vtm_core::i18n::t;\nuse vtm_core::ledger::Lang;\n\npub fn apply_tr(ui: &MainWindow, lang: Lang) {\n    let tr = ui.global::<Tr>();\n']
for k in keys: rr.append(f'    tr.set_{k}(t(lang, "{k}").into());\n')
rr.append('}\n')
open('app/src/tr_gen.rs','w').write(''.join(rr))
print(len(S),"strings")
