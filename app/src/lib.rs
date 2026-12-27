//! VTM application: wires the Slint UI to the vtm-core ledger and encrypted storage.
//! There is no passcode: the database is sealed with a key the platform keeps for the app.

use slint::{ComponentHandle, Image, ModelRc, Rgba8Pixel, SharedPixelBuffer, SharedString, VecModel};
use std::cell::{Cell, RefCell};
use std::collections::{BTreeSet, HashMap};
use std::io::Cursor;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::Duration;
use vtm_core::i18n::t;
use vtm_core::ledger::{note_label, Background, ImageEdit, Lang, Theme as ThemeSetting};
use vtm_core::export;
use vtm_core::recap::Scope;
use vtm_core::vault::{self, VaultError};
use vtm_core::{bridge, money, AccountKind, Date, Ledger, LedgerError, TxKind, Vault};

mod platform;
mod tr_gen;

slint::include_modules!();

/// Colours cycled through to tell accounts apart in the distribution bar.
const DIST_COLORS: [(u8, u8, u8); 8] = [
    (0x7C, 0x6C, 0xF2),
    (0x19, 0xC3, 0x7D),
    (0xFF, 0x7A, 0x59),
    (0x2D, 0x9C, 0xDB),
    (0xF2, 0xC9, 0x4C),
    (0xEB, 0x57, 0x57),
    (0x9B, 0x51, 0xE0),
    (0x56, 0xCC, 0xF2),
];

// ------------------------------------------------------------------ cross-thread entry points

type FileHandler = Box<dyn Fn(i32, Vec<u8>)>;
thread_local! {
    static FILE_HANDLER: RefCell<Option<FileHandler>> = const { RefCell::new(None) };
    static RESUME_HANDLER: RefCell<Option<Box<dyn Fn()>>> = const { RefCell::new(None) };
    /// Returns true when Back was consumed by the app's own navigation.
    static BACK_HANDLER: RefCell<Option<Box<dyn Fn() -> bool>>> = const { RefCell::new(None) };
}

/// Called (possibly from a Java thread) when the user picked a file (0 logo, 1 background, 2 backup).
pub(crate) fn deliver_file(kind: i32, data: Vec<u8>) {
    let _ = slint::invoke_from_event_loop(move || {
        FILE_HANDLER.with(|h| {
            if let Some(f) = h.borrow().as_ref() {
                f(kind, data);
            }
        });
    });
}

/// Called when the app comes back to the foreground (pick up entries typed in the widget).
#[allow(dead_code)]
pub(crate) fn deliver_resume() {
    let _ = slint::invoke_from_event_loop(|| {
        RESUME_HANDLER.with(|h| {
            if let Some(f) = h.borrow().as_ref() {
                f();
            }
        });
    });
}

/// Back pressed on the phone: step back inside the app; only when already on Home, close it.
#[allow(dead_code)]
pub(crate) fn deliver_back() {
    let _ = slint::invoke_from_event_loop(|| {
        let handled = BACK_HANDLER.with(|h| h.borrow().as_ref().map(|f| f()).unwrap_or(false));
        if !handled {
            platform::exit_app();
        }
    });
}

/// Savings pots appear next to the accounts in the transfer form; their ids start here.
const POT_BASE: i32 = 1_000_000;

thread_local! {
    /// Decoded milestone pictures, so a refresh does not decode every JPEG again.
    static MS_CACHE: RefCell<HashMap<u32, (u64, Image)>> = RefCell::new(HashMap::new());
}

fn fnv(bytes: &[u8]) -> u64 {
    let mut h = 0xcbf29ce484222325u64;
    for b in bytes {
        h ^= *b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    h ^ bytes.len() as u64
}

// ------------------------------------------------------------------ helpers

struct State {
    dir: PathBuf,
    ledger: Option<Ledger>,
    vault: Option<Vault>,
    pending_logo: Option<Vec<u8>>,
    /// Milestone being edited: a newly picked picture, or the wish to drop the current one.
    ms_image: Option<Vec<u8>>,
    ms_remove_image: bool,
    /// Months ticked in the recap sheet (can span several years).
    recap_sel: BTreeSet<(i32, u8)>,
}

impl State {
    fn vault_path(&self) -> PathBuf {
        self.dir.join("vtm.vault")
    }
    fn prefs_path(&self) -> PathBuf {
        self.dir.join("vtm.prefs")
    }
}

type Shared = Rc<RefCell<State>>;

fn today() -> Date {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    Date::from_unix(secs, platform::utc_offset_secs())
}

fn lang_of(ui: &MainWindow) -> Lang {
    if ui.get_lang() == 1 {
        Lang::Id
    } else {
        Lang::En
    }
}

fn err_key(e: &LedgerError) -> &'static str {
    match e {
        LedgerError::InvalidAmount => "err_amount",
        LedgerError::InvalidName => "err_name",
        LedgerError::InvalidDate => "err_date",
        LedgerError::NoSuchAccount => "err_account",
        LedgerError::SameAccount => "err_same",
        LedgerError::InsufficientFunds => "err_funds",
        LedgerError::InvalidImage => "err_image",
        LedgerError::DuplicateNote => "err_dup",
        LedgerError::TooManyNotes | LedgerError::TooManyMilestones | LedgerError::TooManyPots => "err_limit",
        LedgerError::InvalidLink => "err_link",
        LedgerError::NoSuchPot => "err_account",
        _ => "err_generic",
    }
}

fn toast(ui: &MainWindow, key: &str, ok: bool) {
    ui.set_toast(t(lang_of(ui), key).into());
    ui.set_toast_ok(ok);
    let weak = ui.as_weak();
    slint::Timer::single_shot(Duration::from_millis(2500), move || {
        if let Some(ui) = weak.upgrade() {
            ui.set_toast(SharedString::new());
        }
    });
}

/// Decode an untrusted image with size limits.
fn decode_limited(bytes: &[u8]) -> Option<image::DynamicImage> {
    let mut reader = image::ImageReader::new(Cursor::new(bytes)).with_guessed_format().ok()?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(6000);
    limits.max_image_height = Some(6000);
    limits.max_alloc = Some(128 * 1024 * 1024);
    reader.limits(limits);
    reader.decode().ok()
}

/// Centre-crop to a square, shrink to `size` px and cut a circle with a soft edge, so a logo
/// always fills the round badge (no empty corners, whatever shape the picture was).
fn circle_logo(img: image::DynamicImage, size: u32) -> image::RgbaImage {
    let (w, h) = (img.width(), img.height());
    let side = w.min(h).max(1);
    let square = img.crop_imm((w - side) / 2, (h - side) / 2, side, side);
    let mut out = square.resize_exact(size, size, image::imageops::FilterType::Lanczos3).to_rgba8();
    let r = size as f32 / 2.0;
    for (x, y, p) in out.enumerate_pixels_mut() {
        let d = ((x as f32 + 0.5 - r).powi(2) + (y as f32 + 0.5 - r).powi(2)).sqrt();
        let a = (r - d + 0.5).clamp(0.0, 1.0);
        p.0[3] = (p.0[3] as f32 * a) as u8;
    }
    out
}

/// A picked account logo, stored as a 128 px round PNG.
fn normalize_logo(bytes: &[u8]) -> Option<Vec<u8>> {
    let img = decode_limited(bytes)?;
    let mut out = Vec::new();
    circle_logo(img, 128).write_to(&mut Cursor::new(&mut out), image::ImageFormat::Png).ok()?;
    Some(out)
}

/// Logo for display. Older square logos that are already saved get rounded here too.
fn to_slint_logo(bytes: &[u8]) -> Option<Image> {
    let img = image::load_from_memory(bytes).ok()?;
    let rgba = circle_logo(img, 128);
    let (w, h) = rgba.dimensions();
    Some(Image::from_rgba8(SharedPixelBuffer::<Rgba8Pixel>::clone_from_slice(rgba.as_raw(), w, h)))
}

/// Decode an untrusted image with size limits, shrink it and re-encode it.
/// Re-encoding strips metadata and any bytes appended after the image data.
fn normalize_image(bytes: &[u8], max_dim: u32, as_jpeg: bool) -> Option<Vec<u8>> {
    let mut reader = image::ImageReader::new(Cursor::new(bytes)).with_guessed_format().ok()?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(6000);
    limits.max_image_height = Some(6000);
    limits.max_alloc = Some(128 * 1024 * 1024);
    reader.limits(limits);
    let img = reader.decode().ok()?.thumbnail(max_dim, max_dim);
    let mut out = Vec::new();
    if as_jpeg {
        let enc = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 85);
        img.to_rgb8().write_with_encoder(enc).ok()?;
    } else {
        img.to_rgba8().write_to(&mut Cursor::new(&mut out), image::ImageFormat::Png).ok()?;
    }
    Some(out)
}

fn to_slint_image(bytes: &[u8]) -> Option<Image> {
    let img = image::load_from_memory(bytes).ok()?.to_rgba8();
    let (w, h) = img.dimensions();
    let buf = SharedPixelBuffer::<Rgba8Pixel>::clone_from_slice(img.as_raw(), w, h);
    Some(Image::from_rgba8(buf))
}

fn model<T: Clone + 'static>(v: Vec<T>) -> ModelRc<T> {
    ModelRc::new(VecModel::from(v))
}

fn rgb_color(rgb: u32) -> slint::Color {
    slint::Color::from_rgb_u8((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8)
}

fn rgb_to_hsv(rgb: u32) -> (f32, f32, f32) {
    let (r, g, b) = (((rgb >> 16) & 255) as f32 / 255.0, ((rgb >> 8) & 255) as f32 / 255.0, (rgb & 255) as f32 / 255.0);
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let d = max - min;
    let h = if d == 0.0 {
        0.0
    } else if max == r {
        ((g - b) / d).rem_euclid(6.0)
    } else if max == g {
        (b - r) / d + 2.0
    } else {
        (r - g) / d + 4.0
    } / 6.0;
    (h, if max == 0.0 { 0.0 } else { d / max }, max)
}

fn apply_lang(ui: &MainWindow, lang: Lang) {
    ui.set_lang(if lang == Lang::Id { 1 } else { 0 });
    tr_gen::apply_tr(ui, lang);
    let months: Vec<SharedString> = t(lang, "months").split(',').map(SharedString::from).collect();
    ui.set_months(model(months));
}

/// `sync_picker` moves the colour-picker sliders to the saved colour (not while dragging them).
fn apply_settings(ui: &MainWindow, l: &Ledger, sync_picker: bool) {
    let s = &l.settings;
    let th = ui.global::<Theme>();
    th.set_dark(s.theme == ThemeSetting::Dark);
    th.set_accent(rgb_color(s.accent_rgb));
    if sync_picker {
        let (h, sat, v) = rgb_to_hsv(s.accent_rgb);
        ui.set_pick_h(h);
        ui.set_pick_s(sat);
        ui.set_pick_v(v);
    }
    match s.background {
        Background::Solid => th.set_bg_kind(0),
        Background::Gradient(n) => th.set_bg_kind(1 + (n as i32 % 4)),
        Background::Custom => match s.background_image.as_deref().and_then(to_slint_image) {
            Some(img) => {
                th.set_bg_image(img);
                th.set_bg_kind(99);
            }
            None => th.set_bg_kind(0),
        },
    }
    apply_lang(ui, s.lang);
    ui.set_graph_show(s.graph_show);
    ui.set_graph_mode(s.graph_mode.min(2) as i32);
    ui.set_wrap_accounts(s.wrap_accounts);
    ui.set_wrap_notes(s.wrap_notes);
    ui.set_wrap_amounts(s.wrap_amounts);
    ui.set_presets_text(s.presets.iter().map(|p| p.to_string()).collect::<Vec<_>>().join(", ").into());
}

/// Non-sensitive display prefs kept outside the database so the very first frame already follows them.
fn save_prefs(st: &State, l: &Ledger) {
    let lang = if l.settings.lang == Lang::Id { "id" } else { "en" };
    let theme = if l.settings.theme == ThemeSetting::Dark { "dark" } else { "light" };
    let _ = std::fs::write(st.prefs_path(), format!("{lang},{theme},{}", l.settings.accent_rgb));
}

fn load_prefs(ui: &MainWindow, st: &State) {
    let Ok(text) = std::fs::read_to_string(st.prefs_path()) else { return };
    let parts: Vec<&str> = text.trim().split(',').collect();
    if parts.len() == 3 {
        apply_lang(ui, if parts[0] == "id" { Lang::Id } else { Lang::En });
        let th = ui.global::<Theme>();
        th.set_dark(parts[1] == "dark");
        if let Ok(rgb) = parts[2].parse::<u32>() {
            th.set_accent(rgb_color(rgb & 0xFFFFFF));
        }
    }
}

fn account_vms(ui: &MainWindow, l: &Ledger) -> Vec<AccountVM> {
    let lang = lang_of(ui);
    let total = l.total().max(1) as f64;
    let mut start = 0.0f64;
    l.accounts
        .iter()
        .enumerate()
        .map(|(_i, a)| {
            let logo = a.logo.as_deref().and_then(to_slint_logo);
            let share = if l.total() > 0 { a.balance as f64 / total } else { 0.0 };
            let (r, g, b) = DIST_COLORS[(a.id as usize).saturating_sub(1) % DIST_COLORS.len()];
            let vm = AccountVM {
                id: a.id as i32,
                name: a.name.as_str().into(),
                kind: t(lang, if a.kind == AccountKind::Cash { "cash" } else { "ewallet" }).into(),
                kind_id: if a.kind == AccountKind::Cash { 0 } else { 1 },
                balance: money::format_rp(a.balance).into(),
                short: money::format_plain(a.balance).into(),
                has_logo: logo.is_some(),
                logo: logo.unwrap_or_default(),
                initial: a.name.chars().next().map(|c| c.to_uppercase().to_string()).unwrap_or_default().into(),
                share: share as f32,
                start: start as f32,
                pct: format!("{:.0}%", share * 100.0).into(),
                color: slint::Color::from_rgb_u8(r, g, b),
            };
            start += share;
            vm
        })
        .collect()
}

fn tx_vms(ui: &MainWindow, l: &Ledger, txs: &[&vtm_core::Tx]) -> Vec<TxVM> {
    let lang = lang_of(ui);
    let name = |id: u32| l.account(id).map(|a| a.name.clone()).unwrap_or_else(|| "?".into());
    let transfer_label = t(lang, "transfer_label");
    txs.iter()
        .map(|tx| {
            let note_or = |key: &str| if tx.note.is_empty() { t(lang, key).to_string() } else { tx.note.clone() };
            let (title, amount, kind) = match tx.kind {
                TxKind::Income => (note_or("income"), format!("+{}", money::format_rp(tx.amount)), 0),
                TxKind::Expense => (note_or("expense"), format!("-{}", money::format_rp(tx.amount)), 1),
                TxKind::TransferOut => (
                    format!("{transfer_label} > {}", tx.peer.map(name).unwrap_or_default()),
                    format!("-{}", money::format_rp(tx.amount)),
                    2,
                ),
                TxKind::TransferIn => (
                    format!("{transfer_label} < {}", tx.peer.map(name).unwrap_or_default()),
                    format!("+{}", money::format_rp(tx.amount)),
                    2,
                ),
                TxKind::ToSavings => (format!("{}: {}", t(lang, "to_savings"), tx.note), format!("-{}", money::format_rp(tx.amount)), 2),
                TxKind::FromSavings => (format!("{}: {}", t(lang, "from_savings"), tx.note), format!("+{}", money::format_rp(tx.amount)), 2),
            };
            TxVM {
                id: tx.id as i32,
                title: title.into(),
                sub: format!("{}  -  {}", name(tx.account), tx.date).into(),
                amount: amount.into(),
                kind,
                deletable: matches!(tx.kind, TxKind::Income | TxKind::Expense),
            }
        })
        .collect()
}

/// "1.2k" style axis labels so they fit next to the graph.
fn compact_amount(v: i64, id: bool) -> String {
    let (k, m, b) = if id { ("rb", "jt", "M") } else { ("K", "M", "B") };
    let f = |x: f64, suffix: &str| {
        let t = format!("{:.1}", x);
        format!("{}{}", t.trim_end_matches('0').trim_end_matches('.'), suffix)
    };
    match v {
        v if v >= 1_000_000_000 => f(v as f64 / 1e9, b),
        v if v >= 1_000_000 => f(v as f64 / 1e6, m),
        v if v >= 1_000 => f(v as f64 / 1e3, k),
        v => v.to_string(),
    }
}

/// Fill the history graph: only days/months/years that have entries are plotted, so the horizontal
/// axis grows by itself. Green = income, red = expense.
fn refresh_chart(ui: &MainWindow, l: &Ledger) {
    let month = match ui.get_h_month() {
        m @ 1..=12 => Some(m as u8),
        _ => None,
    };
    let mode = l.settings.graph_mode.min(2);
    let pts = l.chart(mode, ui.get_h_year(), month);
    let id = l.settings.lang == Lang::Id;
    let max = pts.iter().map(|p| p.income.max(p.expense)).max().unwrap_or(0).max(1);
    let n = pts.len();
    let xs: Vec<f32> = (0..n).map(|i| if n == 1 { 0.5 } else { 0.03 + 0.94 * i as f32 / (n - 1) as f32 }).collect();
    let y = |v: i64| v as f32 / max as f32;

    let path = |sel: &dyn Fn(&vtm_core::ledger::ChartPoint) -> i64| -> String {
        if n < 2 {
            return String::new();
        }
        let mut c = String::new();
        for (i, p) in pts.iter().enumerate() {
            c.push_str(&format!("{} {:.1} {:.1} ", if i == 0 { "M" } else { "L" }, xs[i] * 1000.0, (1.0 - y(sel(p))) * 360.0));
        }
        c
    };
    ui.set_chart_income_path(path(&|p| p.income).into());
    ui.set_chart_expense_path(path(&|p| p.expense).into());
    ui.set_chart_pts(model(
        pts.iter().enumerate().map(|(i, p)| ChartPt { x: xs[i], yi: y(p.income), ye: y(p.expense) }).collect(),
    ));

    let months: Vec<&str> = vtm_core::i18n::t(l.settings.lang, "months").split(',').collect();
    let label = |p: &vtm_core::ledger::ChartPoint| -> String {
        match mode {
            2 => p.y.to_string(),
            1 => months.get(p.m as usize - 1).copied().unwrap_or("?").to_string(),
            _ => format!("{}/{}", p.d, p.m),
        }
    };
    let idxs: Vec<usize> = if n <= 6 { (0..n).collect() } else { (0..6).map(|i| i * (n - 1) / 5).collect() };
    ui.set_chart_lbls(model(idxs.iter().map(|&i| ChartLbl { x: xs[i], text: label(&pts[i]).into() }).collect()));
    ui.set_chart_ymax(compact_amount(max, id).into());
    ui.set_chart_ymid(compact_amount(max / 2, id).into());
}

fn refresh_history(ui: &MainWindow, l: &Ledger) {
    let year = ui.get_h_year();
    let month = match ui.get_h_month() {
        m @ 1..=12 => Some(m as u8),
        _ => None,
    };
    let day = ui.get_h_day().trim().parse::<u8>().ok().filter(|d| (1..=31).contains(d));
    let txs = l.history(year, month, day);
    let (inc, exp) = Ledger::totals(&txs);
    ui.set_history(model(tx_vms(ui, l, &txs)));
    ui.set_hist_income(money::format_rp(inc).into());
    ui.set_hist_expense(money::format_rp(exp).into());
    refresh_chart(ui, l);
}

/// Recompute everything the UI shows from the ledger.
fn refresh(ui: &MainWindow, l: &Ledger) {
    ui.set_total_text(money::format_rp(l.total()).into());
    ui.set_accounts(model(account_vms(ui, l)));
    ui.set_presets(model(
        l.settings
            .presets
            .iter()
            .map(|p| PresetVM { label: money::format_plain(*p).into(), value: p.to_string().into() })
            .collect(),
    ));
    ui.set_recent(model(tx_vms(ui, l, &l.recent(8))));
    ui.set_default_income(l.default_account(true).map_or(-1, |i| i as i32));
    ui.set_default_expense(l.default_account(false).map_or(-1, |i| i as i32));
    ui.set_pots(model(
        l.savings
            .iter()
            .map(|p| PotVM { id: p.id as i32, name: p.name.as_str().into(), amount: money::format_rp(p.amount).into() })
            .collect(),
    ));
    ui.set_savings_total_text(money::format_rp(l.savings_total()).into());
    let lang = l.settings.lang;
    let labels = |income: bool| -> Vec<SharedString> { l.notes(income).iter().map(|n| SharedString::from(note_label(lang, n))).collect() };
    ui.set_notes_income(model(labels(true)));
    ui.set_notes_expense(model(labels(false)));
    refresh_milestones(ui, l);
    refresh_history(ui, l);

    // accounts followed by savings pots (gold), for the transfer form
    let mut targets = account_vms(ui, l);
    for p in &l.savings {
        targets.push(AccountVM {
            id: POT_BASE + p.id as i32,
            name: p.name.as_str().into(),
            kind: t(lang, "savings").into(),
            kind_id: 2,
            balance: money::format_rp(p.amount).into(),
            short: money::format_plain(p.amount).into(),
            has_logo: false,
            logo: Image::default(),
            initial: p.name.chars().next().map(|c| c.to_uppercase().to_string()).unwrap_or_default().into(),
            share: 0.0,
            start: 0.0,
            pct: SharedString::new(),
            color: slint::Color::from_rgb_u8(0xF5, 0xB3, 0x01),
        });
    }
    ui.set_tr_list(model(targets));

    // keep selections valid
    let ids: Vec<i32> = l.accounts.iter().map(|a| a.id as i32).collect();
    let first = ids.first().copied().unwrap_or(-1);
    let tr_ids: Vec<i32> = ids.iter().copied().chain(l.savings.iter().map(|p| POT_BASE + p.id as i32)).collect();
    if !ids.contains(&ui.get_entry_account()) {
        ui.set_entry_account(first);
    }
    if !tr_ids.contains(&ui.get_tr_from()) {
        ui.set_tr_from(first);
    }
    if !tr_ids.contains(&ui.get_tr_to()) || ui.get_tr_to() == ui.get_tr_from() {
        ui.set_tr_to(tr_ids.iter().copied().find(|i| *i != ui.get_tr_from()).unwrap_or(-1));
    }
}

fn refresh_milestones(ui: &MainWindow, l: &Ledger) {
    let vms: Vec<MilestoneVM> = l
        .milestones
        .iter()
        .map(|m| {
            let image = m.image.as_deref().and_then(|b| {
                let key = fnv(b);
                MS_CACHE.with(|c| {
                    if let Some((k, img)) = c.borrow().get(&m.id) {
                        if *k == key {
                            return Some(img.clone());
                        }
                    }
                    let img = to_slint_image(b)?;
                    c.borrow_mut().insert(m.id, (key, img.clone()));
                    Some(img)
                })
            });
            MilestoneVM {
                id: m.id as i32,
                title: m.title.as_str().into(),
                link: m.link.as_str().into(),
                has_link: !m.link.is_empty(),
                has_image: image.is_some(),
                image: image.unwrap_or_default(),
            }
        })
        .collect();
    MS_CACHE.with(|c| c.borrow_mut().retain(|id, _| l.milestones.iter().any(|m| m.id == *id)));
    ui.set_milestones(model(vms));
}

/// Fill the recap sheet (selected months, totals) from the current choices.
fn refresh_recap(ui: &MainWindow, l: &Ledger, sel: &BTreeSet<(i32, u8)>) {
    let lang = l.settings.lang;
    let year = ui.get_recap_year();
    ui.set_recap_sel(model((1..=12u8).map(|m| sel.contains(&(year, m))).collect()));
    let scope = if ui.get_recap_mode() == 1 { Scope::Year(year) } else { Scope::Months(sel.iter().copied().collect()) };
    let r = l.recap(&scope);
    let signed = |v: i64| if v < 0 { format!("-{}", money::format_rp(-v)) } else { money::format_rp(v) };
    ui.set_recap_period(r.period_label(lang).into());
    ui.set_recap_income(money::format_rp(r.income).into());
    ui.set_recap_expense(money::format_rp(r.expense).into());
    ui.set_recap_net(signed(r.net()).into());
    ui.set_recap_net_neg(r.net() < 0);
    ui.set_recap_count(format!("{} {}", r.count(), t(lang, "entries")).into());
}

/// Persist, refresh the screen and push the new snapshot to the widget.
fn commit(ui: &MainWindow, st: &mut State) -> bool {
    let (Some(l), Some(v)) = (st.ledger.as_ref(), st.vault.as_ref()) else { return false };
    if v.save(l).is_err() {
        toast(ui, "err_generic", false);
        return false;
    }
    save_prefs(st, st.ledger.as_ref().unwrap());
    let l = st.ledger.as_ref().unwrap();
    refresh(ui, l);
    platform::widget_update(&bridge::snapshot_json(l));
    true
}

/// Import entries typed into the home-screen widget. Returns true if anything was applied.
fn import_pending(l: &mut Ledger) -> bool {
    let pending = platform::widget_take_pending();
    if pending.is_empty() || pending.trim() == "[]" {
        return false;
    }
    bridge::apply_pending(l, &pending).applied > 0
}

/// Opens (or creates) the database. The error text says what went wrong so it can be shown on screen.
fn open_database(st: &mut State) -> Result<Ledger, String> {
    let key = platform::device_key().map_err(|e| format!("key: {e}"))?;
    let path = st.vault_path();
    let (vault, ledger) = if Vault::exists(&path) {
        Vault::open_with_key(&path, &key).map_err(|e| format!("open {}: {e}", path.display()))?
    } else {
        let l = Ledger::new();
        let v = Vault::create_with_key(&path, &key, &l).map_err(|e| format!("create {}: {e}", path.display()))?;
        (v, l)
    };
    st.vault = Some(vault);
    Ok(ledger)
}

// ------------------------------------------------------------------ entry point

pub fn run(dir: PathBuf) -> Result<(), slint::PlatformError> {
    let _ = std::fs::create_dir_all(&dir);
    platform::set_dir(dir.clone());
    platform::init();
    let ui = MainWindow::new()?;
    let state: Shared = Rc::new(RefCell::new(State { dir, ledger: None, vault: None, pending_logo: None, ms_image: None, ms_remove_image: false, recap_sel: BTreeSet::new() }));

    apply_lang(&ui, Lang::En);
    load_prefs(&ui, &state.borrow());
    ui.set_backup_location(platform::backup_location().into());

    // ---- open the database straight away (no passcode)
    {
        let mut s = state.borrow_mut();
        match open_database(&mut s) {
            Ok(mut ledger) => {
                import_pending(&mut ledger);
                let now = today();
                ui.set_h_year(now.y);
                ui.set_h_month(now.m as i32);
                ui.set_entry_date(now.to_string().into());
                ui.set_tr_date(now.to_string().into());
                apply_settings(&ui, &ledger, true);
                s.ledger = Some(ledger);
                if !commit(&ui, &mut s) {
                    s.ledger = None;
                    s.vault = None;
                    ui.set_load_error(t(lang_of(&ui), "load_error").into());
                }
            }
            Err(detail) => ui.set_load_error(format!("{}\n\n{}", t(lang_of(&ui), "load_error"), detail).into()),
        }
    }

    // ---- foreground resume + file picking
    {
        let (weak, st) = (ui.as_weak(), state.clone());
        RESUME_HANDLER.with(|h| {
            *h.borrow_mut() = Some(Box::new(move || {
                let Some(ui) = weak.upgrade() else { return };
                let mut s = st.borrow_mut();
                let Some(l) = s.ledger.as_mut() else { return };
                if import_pending(l) {
                    commit(&ui, &mut s);
                }
                if !ui.get_entry_open() {
                    ui.set_entry_date(today().to_string().into());
                }
            }));
        });
        let (weak, st) = (ui.as_weak(), state.clone());
        FILE_HANDLER.with(|h| {
            *h.borrow_mut() = Some(Box::new(move |kind, data| {
                let Some(ui) = weak.upgrade() else { return };
                let mut s = st.borrow_mut();
                if s.ledger.is_none() {
                    return;
                }
                match kind {
                    0 => match normalize_logo(&data) {
                        Some(png) => {
                            s.pending_logo = Some(png);
                            ui.set_new_logo_ready(true);
                        }
                        None => toast(&ui, "err_image", false),
                    },
                    1 => {
                        let res = normalize_image(&data, 1280, true)
                            .ok_or(LedgerError::InvalidImage)
                            .and_then(|jpg| s.ledger.as_mut().unwrap().set_background_image(jpg));
                        match res {
                            Ok(()) => {
                                apply_settings(&ui, s.ledger.as_ref().unwrap(), false);
                                commit(&ui, &mut s);
                            }
                            Err(e) => toast(&ui, err_key(&e), false),
                        }
                    }
                    3 => {
                        // shrink first; if the picture is still big, try smaller
                        let small = normalize_image(&data, 800, true)
                            .filter(|b| b.len() <= vtm_core::ledger::MAX_MILESTONE_IMAGE)
                            .or_else(|| normalize_image(&data, 500, true).filter(|b| b.len() <= vtm_core::ledger::MAX_MILESTONE_IMAGE));
                        match small {
                            Some(jpg) => {
                                ui.set_ms_preview(to_slint_image(&jpg).unwrap_or_default());
                                ui.set_ms_has_image(true);
                                s.ms_image = Some(jpg);
                                s.ms_remove_image = false;
                            }
                            None => toast(&ui, "err_image", false),
                        }
                    }
                    _ => match vault::restore_bytes(&data, &ui.get_backup_password()) {
                        Ok(restored) => {
                            apply_settings(&ui, &restored, true);
                            s.ledger = Some(restored);
                            ui.set_backup_password(SharedString::new());
                            if commit(&ui, &mut s) {
                                toast(&ui, "imported", true);
                            }
                        }
                        Err(_) => toast(&ui, "err_backup", false),
                    },
                }
            }));
        });
    }

    // ---- small page helpers
    {
        let weak = ui.as_weak();
        ui.on_fill_today(move || {
            let ui = weak.upgrade().unwrap();
            ui.set_entry_date(today().to_string().into());
        });
        let weak = ui.as_weak();
        ui.on_open_entry(move || {
            let ui = weak.upgrade().unwrap();
            // the date field is pre-filled with today's date each time the form opens
            ui.set_entry_date(today().to_string().into());
            // ... and the account starts on the default chosen in Settings (income / expense)
            let d = if ui.get_entry_income() { ui.get_default_income() } else { ui.get_default_expense() };
            if d >= 0 {
                ui.set_entry_account(d);
            }
        });
        // pages visited so far, so Back returns to the previous one
        let history: Rc<RefCell<Vec<i32>>> = Rc::new(RefCell::new(Vec::new()));
        let going_back = Rc::new(Cell::new(false));
        let (weak, hist, gb) = (ui.as_weak(), history.clone(), going_back.clone());
        ui.on_page_opened(move |page| {
            let ui = weak.upgrade().unwrap();
            if page == 2 {
                ui.set_tr_date(today().to_string().into());
            }
            if !gb.get() {
                let prev = ui.get_prev_page();
                if prev != page {
                    let mut h = hist.borrow_mut();
                    h.retain(|p| *p != page);
                    h.push(prev);
                    if h.len() > 12 {
                        h.remove(0);
                    }
                }
            }
        });
        let weak = ui.as_weak();
        BACK_HANDLER.with(|h| {
            *h.borrow_mut() = Some(Box::new(move || {
                let Some(ui) = weak.upgrade() else { return false };
                if ui.get_entry_open() {
                    ui.set_entry_open(false);
                } else if ui.get_recap_open() {
                    ui.set_recap_open(false);
                } else if ui.get_ms_edit_open() {
                    ui.set_ms_edit_open(false);
                } else if ui.get_ms_open() {
                    ui.set_ms_open(false);
                } else if ui.get_edit_open() {
                    ui.set_edit_open(false);
                } else if ui.get_savings_open() {
                    ui.set_savings_open(false);
                } else if ui.get_page() == 4 && ui.get_settings_page() != 0 {
                    ui.set_settings_page(0);
                } else if ui.get_page() != 0 {
                    let target = history.borrow_mut().pop().unwrap_or(0);
                    going_back.set(true);
                    ui.invoke_goto(if target == ui.get_page() { 0 } else { target });
                    going_back.set(false);
                } else {
                    return false;
                }
                true
            }));
        });
        let (weak, st) = (ui.as_weak(), state.clone());
        ui.on_refresh_history(move || {
            let ui = weak.upgrade().unwrap();
            if let Some(l) = st.borrow().ledger.as_ref() {
                refresh_history(&ui, l);
            }
        });
    }

    // ---- income / expense (entry sheet on the home page)
    {
        let (weak, st) = (ui.as_weak(), state.clone());
        ui.on_save_entry(move || {
            let ui = weak.upgrade().unwrap();
            let mut s = st.borrow_mut();
            let Some(ledger) = s.ledger.as_mut() else { return };
            let acc = ui.get_entry_account();
            if acc < 0 {
                return toast(&ui, "err_account", false);
            }
            let Some(amount) = money::parse_amount(&ui.get_entry_amount()) else {
                return toast(&ui, "err_amount", false);
            };
            let date_text = ui.get_entry_date();
            let date = if date_text.trim().is_empty() { Some(today()) } else { Date::parse(&date_text) };
            let Some(date) = date else { return toast(&ui, "err_date", false) };
            let note = ui.get_entry_note();
            let res = if ui.get_entry_income() {
                ledger.add_income(acc as u32, amount, date, &note)
            } else {
                ledger.add_expense(acc as u32, amount, date, &note)
            };
            match res {
                Ok(_) => {
                    ui.set_entry_amount(SharedString::new());
                    ui.set_entry_note(SharedString::new());
                    ui.set_entry_open(false);
                    if commit(&ui, &mut s) {
                        toast(&ui, "saved", true);
                    }
                }
                Err(e) => toast(&ui, err_key(&e), false),
            }
        });
    }

    // ---- transfer + delete
    {
        let (weak, st) = (ui.as_weak(), state.clone());
        ui.on_save_transfer(move || {
            let ui = weak.upgrade().unwrap();
            let mut s = st.borrow_mut();
            let Some(ledger) = s.ledger.as_mut() else { return };
            let (from, to) = (ui.get_tr_from(), ui.get_tr_to());
            if from < 0 || to < 0 {
                return toast(&ui, "err_account", false);
            }
            let Some(amount) = money::parse_amount(&ui.get_tr_amount()) else {
                return toast(&ui, "err_amount", false);
            };
            let date_text = ui.get_tr_date();
            let date = if date_text.trim().is_empty() { Some(today()) } else { Date::parse(&date_text) };
            let Some(date) = date else { return toast(&ui, "err_date", false) };
            let res = match (from >= POT_BASE, to >= POT_BASE) {
                (false, false) => ledger.transfer(from as u32, to as u32, amount, date),
                (false, true) => ledger.transfer_savings(from as u32, (to - POT_BASE) as u32, amount, date, true),
                (true, false) => ledger.transfer_savings(to as u32, (from - POT_BASE) as u32, amount, date, false),
                (true, true) => Err(LedgerError::NoSuchAccount), // savings to savings is not a transfer
            };
            match res {
                Ok(()) => {
                    ui.set_tr_amount(SharedString::new());
                    if commit(&ui, &mut s) {
                        toast(&ui, "transfer_done", true);
                    }
                }
                Err(e) => toast(&ui, err_key(&e), false),
            }
        });
        let (weak, st) = (ui.as_weak(), state.clone());
        ui.on_delete_tx(move |id| {
            let ui = weak.upgrade().unwrap();
            let mut s = st.borrow_mut();
            let Some(ledger) = s.ledger.as_mut() else { return };
            match ledger.delete_tx(id as u64) {
                Ok(()) => {
                    if commit(&ui, &mut s) {
                        toast(&ui, "deleted", true);
                    }
                }
                Err(e) => toast(&ui, err_key(&e), false),
            }
        });
    }

    // ---- personalize / language / quick amounts
    {
        let (weak, st) = (ui.as_weak(), state.clone());
        ui.on_set_theme(move |dark| {
            let ui = weak.upgrade().unwrap();
            let mut s = st.borrow_mut();
            if let Some(l) = s.ledger.as_mut() {
                l.settings.theme = if dark { ThemeSetting::Dark } else { ThemeSetting::Light };
                apply_settings(&ui, l, false);
                commit(&ui, &mut s);
            }
        });
        let (weak, st) = (ui.as_weak(), state.clone());
        ui.on_accent_picked(move |c| {
            let ui = weak.upgrade().unwrap();
            let mut s = st.borrow_mut();
            if let Some(l) = s.ledger.as_mut() {
                l.settings.accent_rgb = ((c.red() as u32) << 16) | ((c.green() as u32) << 8) | c.blue() as u32;
                apply_settings(&ui, l, false);
                commit(&ui, &mut s);
            }
        });
        let (weak, st) = (ui.as_weak(), state.clone());
        ui.on_set_background(move |i| {
            let ui = weak.upgrade().unwrap();
            let mut s = st.borrow_mut();
            if let Some(l) = s.ledger.as_mut() {
                l.settings.background = if i <= 0 { Background::Solid } else { Background::Gradient((i - 1).clamp(0, 3) as u8) };
                apply_settings(&ui, l, false);
                commit(&ui, &mut s);
            }
        });
        let weak = ui.as_weak();
        ui.on_import_background(move || {
            let ui = weak.upgrade().unwrap();
            if !platform::pick_file(1) {
                toast(&ui, "err_image", false);
            }
        });
        let (weak, st) = (ui.as_weak(), state.clone());
        ui.on_set_graph_show(move |on| {
            let ui = weak.upgrade().unwrap();
            let mut s = st.borrow_mut();
            if let Some(l) = s.ledger.as_mut() {
                l.settings.graph_show = on;
                apply_settings(&ui, l, false);
                commit(&ui, &mut s);
            }
        });
        let (weak, st) = (ui.as_weak(), state.clone());
        ui.on_set_graph_mode(move |m| {
            let ui = weak.upgrade().unwrap();
            let mut s = st.borrow_mut();
            if let Some(l) = s.ledger.as_mut() {
                l.settings.graph_mode = m.clamp(0, 2) as u8;
                apply_settings(&ui, l, false);
                commit(&ui, &mut s);
            }
        });
        let (weak, st) = (ui.as_weak(), state.clone());
        ui.on_set_lang(move |n| {
            let ui = weak.upgrade().unwrap();
            let mut s = st.borrow_mut();
            if let Some(l) = s.ledger.as_mut() {
                l.settings.lang = if n == 1 { Lang::Id } else { Lang::En };
                apply_settings(&ui, l, false);
                commit(&ui, &mut s);
            }
        });
        let (weak, st) = (ui.as_weak(), state.clone());
        ui.on_save_presets(move || {
            let ui = weak.upgrade().unwrap();
            let mut s = st.borrow_mut();
            let Some(l) = s.ledger.as_mut() else { return };
            let list: Vec<i64> = ui.get_presets_text().split(',').filter_map(money::parse_amount).collect();
            if list.is_empty() {
                return toast(&ui, "err_amount", false);
            }
            match l.set_presets(list) {
                Ok(()) => {
                    apply_settings(&ui, l, false);
                    if commit(&ui, &mut s) {
                        toast(&ui, "saved", true);
                    }
                }
                Err(e) => toast(&ui, err_key(&e), false),
            }
        });
    }

    // ---- layout of the choice lists + note options
    {
        let (weak, st) = (ui.as_weak(), state.clone());
        ui.on_set_layout(move |which, wrap| {
            let ui = weak.upgrade().unwrap();
            let mut s = st.borrow_mut();
            if let Some(l) = s.ledger.as_mut() {
                match which {
                    0 => l.settings.wrap_accounts = wrap,
                    1 => l.settings.wrap_notes = wrap,
                    _ => l.settings.wrap_amounts = wrap,
                }
                apply_settings(&ui, l, false);
                commit(&ui, &mut s);
            }
        });
        let (weak, st) = (ui.as_weak(), state.clone());
        ui.on_note_add(move |income| {
            let ui = weak.upgrade().unwrap();
            let mut s = st.borrow_mut();
            let Some(l) = s.ledger.as_mut() else { return };
            match l.add_note(income, &ui.get_note_new()) {
                Ok(()) => {
                    ui.set_note_new(SharedString::new());
                    if commit(&ui, &mut s) {
                        toast(&ui, "saved", true);
                    }
                }
                Err(e) => toast(&ui, err_key(&e), false),
            }
        });
        let (weak, st) = (ui.as_weak(), state.clone());
        ui.on_note_save(move |income, idx| {
            let ui = weak.upgrade().unwrap();
            let mut s = st.borrow_mut();
            let Some(l) = s.ledger.as_mut() else { return };
            match l.rename_note(income, idx.max(0) as usize, &ui.get_note_edit_text()) {
                Ok(()) => {
                    ui.set_note_edit_idx(-1);
                    if commit(&ui, &mut s) {
                        toast(&ui, "saved", true);
                    }
                }
                Err(e) => toast(&ui, err_key(&e), false),
            }
        });
        let (weak, st) = (ui.as_weak(), state.clone());
        ui.on_note_delete(move |income, idx| {
            let ui = weak.upgrade().unwrap();
            let mut s = st.borrow_mut();
            let Some(l) = s.ledger.as_mut() else { return };
            if l.remove_note(income, idx.max(0) as usize).is_ok() {
                ui.set_note_edit_idx(-1);
                commit(&ui, &mut s);
            }
        });
        let (weak, st) = (ui.as_weak(), state.clone());
        ui.on_note_move(move |income, from, to| {
            let ui = weak.upgrade().unwrap();
            let mut s = st.borrow_mut();
            let Some(l) = s.ledger.as_mut() else { return };
            if l.move_note(income, from.max(0) as usize, to.max(0) as usize).is_ok() {
                ui.set_note_edit_idx(-1);
                commit(&ui, &mut s);
            }
        });
    }

    // ---- milestones
    {
        let (weak, st) = (ui.as_weak(), state.clone());
        ui.on_ms_new(move || {
            let ui = weak.upgrade().unwrap();
            let mut s = st.borrow_mut();
            s.ms_image = None;
            s.ms_remove_image = false;
            ui.set_ms_edit_id(-1);
            ui.set_ms_title(SharedString::new());
            ui.set_ms_link(SharedString::new());
            ui.set_ms_has_image(false);
            ui.set_ms_preview(Image::default());
            ui.set_ms_edit_open(true);
        });
        let (weak, st) = (ui.as_weak(), state.clone());
        ui.on_ms_edit(move |id| {
            let ui = weak.upgrade().unwrap();
            let mut s = st.borrow_mut();
            s.ms_image = None;
            s.ms_remove_image = false;
            let Some(m) = s.ledger.as_ref().and_then(|l| l.milestones.iter().find(|m| m.id == id as u32)) else { return };
            let preview = m.image.as_deref().and_then(to_slint_image);
            ui.set_ms_edit_id(id);
            ui.set_ms_title(m.title.as_str().into());
            ui.set_ms_link(m.link.as_str().into());
            ui.set_ms_has_image(preview.is_some());
            ui.set_ms_preview(preview.unwrap_or_default());
            ui.set_ms_edit_open(true);
        });
        let weak = ui.as_weak();
        ui.on_ms_pick_image(move || {
            let ui = weak.upgrade().unwrap();
            if !platform::pick_file(3) {
                toast(&ui, "err_image", false);
            }
        });
        let (weak, st) = (ui.as_weak(), state.clone());
        ui.on_ms_remove_image(move || {
            let ui = weak.upgrade().unwrap();
            let mut s = st.borrow_mut();
            s.ms_image = None;
            s.ms_remove_image = true;
            ui.set_ms_has_image(false);
            ui.set_ms_preview(Image::default());
        });
        let (weak, st) = (ui.as_weak(), state.clone());
        ui.on_ms_save(move || {
            let ui = weak.upgrade().unwrap();
            let mut s = st.borrow_mut();
            let (title, link, id) = (ui.get_ms_title(), ui.get_ms_link(), ui.get_ms_edit_id());
            let new_image = s.ms_image.clone();
            let remove = s.ms_remove_image;
            let Some(l) = s.ledger.as_mut() else { return };
            let res = if id < 0 {
                l.add_milestone(&title, &link, new_image).map(|_| ())
            } else {
                let edit = match new_image {
                    Some(b) => ImageEdit::Set(b),
                    None if remove => ImageEdit::Remove,
                    None => ImageEdit::Keep,
                };
                l.edit_milestone(id as u32, &title, &link, edit)
            };
            match res {
                Ok(()) => {
                    s.ms_image = None;
                    s.ms_remove_image = false;
                    ui.set_ms_edit_open(false);
                    if commit(&ui, &mut s) {
                        toast(&ui, "saved", true);
                    }
                }
                Err(e) => toast(&ui, err_key(&e), false),
            }
        });
        let (weak, st) = (ui.as_weak(), state.clone());
        ui.on_ms_delete(move |id| {
            let ui = weak.upgrade().unwrap();
            let mut s = st.borrow_mut();
            let Some(l) = s.ledger.as_mut() else { return };
            if l.remove_milestone(id as u32) && commit(&ui, &mut s) {
                toast(&ui, "deleted", true);
            }
        });
        let weak = ui.as_weak();
        ui.on_ms_open_link(move |url| {
            let ui = weak.upgrade().unwrap();
            // only validated http(s) links ever reach the system
            match vtm_core::ledger::normalize_link(&url) {
                Ok(safe) if !safe.is_empty() => {
                    if !platform::open_url(&safe) {
                        toast(&ui, "err_generic", false);
                    }
                }
                _ => toast(&ui, "err_link", false),
            }
        });
    }

    // ---- history recap (PDF / CSV)
    {
        let (weak, st) = (ui.as_weak(), state.clone());
        ui.on_recap_show(move || {
            let ui = weak.upgrade().unwrap();
            let mut s = st.borrow_mut();
            let now = today();
            ui.set_recap_year(now.y);
            ui.set_recap_mode(0);
            ui.set_recap_path(SharedString::new());
            let State { ledger, recap_sel, .. } = &mut *s;
            recap_sel.clear();
            recap_sel.insert((now.y, now.m));
            if let Some(l) = ledger.as_ref() {
                refresh_recap(&ui, l, recap_sel);
            }
        });
        // every small recap action just changes the choice and redraws the preview
        let redo = |st: &Shared, ui: &MainWindow, f: &dyn Fn(&mut BTreeSet<(i32, u8)>, i32)| {
            let mut s = st.borrow_mut();
            let State { ledger, recap_sel, .. } = &mut *s;
            f(recap_sel, ui.get_recap_year());
            if let Some(l) = ledger.as_ref() {
                refresh_recap(ui, l, recap_sel);
            }
        };
        let (weak, st) = (ui.as_weak(), state.clone());
        ui.on_recap_toggle(move |i| {
            let ui = weak.upgrade().unwrap();
            redo(&st, &ui, &|sel, year| {
                let key = (year, (i.clamp(0, 11) + 1) as u8);
                if !sel.remove(&key) {
                    sel.insert(key);
                }
            });
        });
        let (weak, st) = (ui.as_weak(), state.clone());
        ui.on_recap_step_year(move |d| {
            let ui = weak.upgrade().unwrap();
            ui.set_recap_year((ui.get_recap_year() + d).clamp(1900, 9999));
            redo(&st, &ui, &|_, _| {});
        });
        let (weak, st) = (ui.as_weak(), state.clone());
        ui.on_recap_set_mode(move |m| {
            let ui = weak.upgrade().unwrap();
            ui.set_recap_mode(m.clamp(0, 1));
            redo(&st, &ui, &|_, _| {});
        });
        let (weak, st) = (ui.as_weak(), state.clone());
        ui.on_recap_all(move || {
            let ui = weak.upgrade().unwrap();
            redo(&st, &ui, &|sel, year| {
                for m in 1..=12u8 {
                    sel.insert((year, m));
                }
            });
        });
        let (weak, st) = (ui.as_weak(), state.clone());
        ui.on_recap_clear(move || {
            let ui = weak.upgrade().unwrap();
            redo(&st, &ui, &|sel, _| sel.clear());
        });
        let (weak, st) = (ui.as_weak(), state.clone());
        ui.on_recap_export(move |pdf| {
            let ui = weak.upgrade().unwrap();
            let s = st.borrow();
            let Some(l) = s.ledger.as_ref() else { return };
            let scope = if ui.get_recap_mode() == 1 { Scope::Year(ui.get_recap_year()) } else { Scope::Months(s.recap_sel.iter().copied().collect()) };
            let r = l.recap(&scope);
            if r.count() == 0 {
                return toast(&ui, "recap_empty", false);
            }
            let lang = l.settings.lang;
            let bytes = if pdf { export::pdf(&r, lang, today()) } else { export::csv(&r, lang, today()) };
            let name = export::file_name(&r, pdf);
            if platform::save_file(&name, &bytes) {
                ui.set_recap_path(platform::saved_location(&name).into());
                toast(&ui, "recap_saved", true);
            } else {
                toast(&ui, "err_generic", false);
            }
        });
    }

    // ---- accounts
    {
        let weak = ui.as_weak();
        ui.on_pick_logo(move || {
            let ui = weak.upgrade().unwrap();
            if !platform::pick_file(0) {
                toast(&ui, "err_image", false);
            }
        });
        let (weak, st) = (ui.as_weak(), state.clone());
        ui.on_add_account(move || {
            let ui = weak.upgrade().unwrap();
            let mut s = st.borrow_mut();
            let logo = s.pending_logo.clone();
            let Some(l) = s.ledger.as_mut() else { return };
            let balance = if ui.get_new_balance().trim().is_empty() { Some(0) } else { money::parse_amount(&ui.get_new_balance()) };
            let Some(balance) = balance else { return toast(&ui, "err_amount", false) };
            let kind = if ui.get_new_kind() == 0 { AccountKind::Cash } else { AccountKind::Ewallet };
            match l.add_account(&ui.get_new_name(), kind, balance, logo) {
                Ok(_) => {
                    ui.set_new_name(SharedString::new());
                    ui.set_new_balance(SharedString::new());
                    ui.set_new_logo_ready(false);
                    s.pending_logo = None;
                    if commit(&ui, &mut s) {
                        toast(&ui, "saved", true);
                    }
                }
                Err(e) => toast(&ui, err_key(&e), false),
            }
        });
        let (weak, st) = (ui.as_weak(), state.clone());
        ui.on_set_balance(move |id, text| {
            let ui = weak.upgrade().unwrap();
            let mut s = st.borrow_mut();
            let Some(l) = s.ledger.as_mut() else { return };
            let Some(v) = money::parse_amount(&text) else { return toast(&ui, "err_amount", false) };
            match l.set_balance(id as u32, v) {
                Ok(()) => {
                    if commit(&ui, &mut s) {
                        toast(&ui, "saved", true);
                    }
                }
                Err(e) => toast(&ui, err_key(&e), false),
            }
        });
        let (weak, st) = (ui.as_weak(), state.clone());
        ui.on_move_account(move |from, to| {
            let ui = weak.upgrade().unwrap();
            let mut s = st.borrow_mut();
            let Some(l) = s.ledger.as_mut() else { return };
            if from >= 0 && to >= 0 && l.move_account(from as usize, to as usize) && from != to {
                commit(&ui, &mut s);
            }
        });
        let (weak, st) = (ui.as_weak(), state.clone());
        ui.on_save_account_edit(move || {
            let ui = weak.upgrade().unwrap();
            let mut s = st.borrow_mut();
            let Some(l) = s.ledger.as_mut() else { return };
            let id = ui.get_edit_id() as u32;
            let kind = if ui.get_edit_kind() == 0 { AccountKind::Cash } else { AccountKind::Ewallet };
            let res = l.rename_account(id, &ui.get_edit_name()).and_then(|_| l.set_account_kind(id, kind));
            match res {
                Ok(()) => {
                    ui.set_edit_open(false);
                    if commit(&ui, &mut s) {
                        toast(&ui, "saved", true);
                    }
                }
                Err(e) => toast(&ui, err_key(&e), false),
            }
        });
        let (weak, st) = (ui.as_weak(), state.clone());
        ui.on_set_default_account(move |income, id| {
            let ui = weak.upgrade().unwrap();
            let mut s = st.borrow_mut();
            let Some(l) = s.ledger.as_mut() else { return };
            if l.set_default_account(income, Some(id as u32)).is_ok() {
                commit(&ui, &mut s);
                // the open form (if any) follows the new default right away
                if income == ui.get_entry_income() {
                    ui.set_entry_account(id);
                }
            }
        });
        let (weak, st) = (ui.as_weak(), state.clone());
        ui.on_add_pot(move || {
            let ui = weak.upgrade().unwrap();
            let mut s = st.borrow_mut();
            let Some(l) = s.ledger.as_mut() else { return };
            let amount = if ui.get_pot_amount().trim().is_empty() { Some(0) } else { money::parse_amount(&ui.get_pot_amount()) };
            let Some(amount) = amount else { return toast(&ui, "err_amount", false) };
            match l.add_pot(&ui.get_pot_name(), amount) {
                Ok(_) => {
                    ui.set_pot_name(SharedString::new());
                    ui.set_pot_amount(SharedString::new());
                    if commit(&ui, &mut s) {
                        toast(&ui, "saved", true);
                    }
                }
                Err(e) => toast(&ui, err_key(&e), false),
            }
        });
        let (weak, st) = (ui.as_weak(), state.clone());
        ui.on_pot_change(move |id, text, add| {
            let ui = weak.upgrade().unwrap();
            let mut s = st.borrow_mut();
            let Some(l) = s.ledger.as_mut() else { return };
            let Some(v) = money::parse_amount(&text).filter(|v| *v > 0) else { return toast(&ui, "err_amount", false) };
            match l.pot_change(id as u32, if add { v } else { -v }) {
                Ok(()) => {
                    if commit(&ui, &mut s) {
                        toast(&ui, "saved", true);
                    }
                }
                Err(e) => toast(&ui, err_key(&e), false),
            }
        });
        let (weak, st) = (ui.as_weak(), state.clone());
        ui.on_remove_pot(move |id| {
            let ui = weak.upgrade().unwrap();
            let mut s = st.borrow_mut();
            let Some(l) = s.ledger.as_mut() else { return };
            if l.remove_pot(id as u32) {
                commit(&ui, &mut s);
            }
        });
        let (weak, st) = (ui.as_weak(), state.clone());
        ui.on_remove_account(move |id| {
            let ui = weak.upgrade().unwrap();
            let mut s = st.borrow_mut();
            let Some(l) = s.ledger.as_mut() else { return };
            if l.remove_account(id as u32) {
                commit(&ui, &mut s);
            } else {
                toast(&ui, "err_inuse", false);
            }
        });
    }

    // ---- backup / transfer between phone and PC
    {
        let (weak, st) = (ui.as_weak(), state.clone());
        ui.on_export_backup(move || {
            let ui = weak.upgrade().unwrap();
            let s = st.borrow();
            let Some(l) = s.ledger.as_ref() else { return };
            match vault::backup_bytes(&ui.get_backup_password(), l) {
                Ok(bytes) => {
                    if platform::save_file("VTM-backup.vtm", &bytes) {
                        toast(&ui, "exported", true);
                    } else {
                        toast(&ui, "err_generic", false);
                    }
                }
                Err(VaultError::PasswordTooShort) => toast(&ui, "err_short", false),
                Err(_) => toast(&ui, "err_generic", false),
            }
        });
        let weak = ui.as_weak();
        ui.on_import_backup(move || {
            let ui = weak.upgrade().unwrap();
            if !platform::pick_file(2) {
                toast(&ui, "err_backup", false);
            }
        });
    }

    // Debug-only helper for screenshots/tests: seed demo data, jump to a page.
    #[cfg(debug_assertions)]
    {
        if std::env::var("VTM_DEV_SEED").is_ok() {
            let mut s = state.borrow_mut();
            if let Some(l) = s.ledger.as_mut() {
                if l.accounts.is_empty() {
                    let d = today();
                    let png = normalize_logo(&dev_logo());
                    let c = l.add_account("Cash", AccountKind::Cash, 350_000, None).unwrap();
                    let g = l.add_account("GoPay", AccountKind::Ewallet, 1_250_000, png).unwrap();
                    let o = l.add_account("OVO", AccountKind::Ewallet, 87_500, None).unwrap();
                    let _ = l.add_account("DANA", AccountKind::Ewallet, 420_000, None);
                    let _ = l.add_pot("Emergency fund", 2_500_000);
                    let _ = l.add_pot("Holiday", 750_000);
                    let _ = l.set_default_account(true, Some(g));
                    let _ = l.set_default_account(false, Some(o));
                    let _ = l.add_income(c, 500_000, d, "Salary");
                    let _ = l.add_expense(g, 45_000, d, "Food/Drink, Game");
                    let _ = l.add_expense(o, 20_000, d, "TopUp");
                    let _ = l.transfer(c, g, 100_000, d);
                    for (dd, mm, yy, inc, exp) in [(2u8, 12u8, 0i32, 1_200_000i64, 150_000i64), (5, 12, 0, 0, 320_000), (9, 12, 0, 400_000, 80_000), (12, 12, 0, 0, 640_000), (3, 11, 0, 2_000_000, 500_000), (20, 10, 0, 900_000, 700_000), (8, 3, -1, 3_000_000, 1_100_000)] {
                        if let Some(dt) = Date::new(d.y + yy, mm, dd) {
                            if inc > 0 { let _ = l.add_income(c, inc, dt, "Salary"); }
                            if exp > 0 { let _ = l.add_expense(g, exp, dt, "Shopping"); }
                        }
                    }
                }
            }
            commit(&ui, &mut s);
        }
        if let Ok(v) = std::env::var("VTM_DEV_SIZE") {
            // "WxH" - emulate a shorter phone screen
            if let Some((w, h)) = v.split_once('x') {
                use slint::ComponentHandle;
                ui.window().set_size(slint::LogicalSize::new(w.parse().unwrap_or(420.0), h.parse().unwrap_or(860.0)));
            }
        }
        if let Ok(p) = std::env::var("VTM_DEV_PAGE") {
            ui.set_page(p.parse().unwrap_or(0));
            ui.set_view(p.parse::<f32>().unwrap_or(0.0));
            ui.set_settings_page(std::env::var("VTM_DEV_SPAGE").ok().and_then(|v| v.parse().ok()).unwrap_or(0));
        }
        if let Ok(v) = std::env::var("VTM_DEV_GOTO") {
            // "page:delay_ms" - jump with the bottom bar morph
            let p: Vec<&str> = v.split(':').collect();
            let (page, ms, mode) = (p[0].parse::<i32>().unwrap_or(0), p[1].parse::<u64>().unwrap_or(1000), p.get(2).copied().unwrap_or("g").to_string());
            let weak = ui.as_weak();
            slint::Timer::single_shot(Duration::from_millis(ms), move || {
                let ui = weak.upgrade().unwrap();
                let _ = &mode;
                ui.invoke_goto(page)
            });
        }
        if std::env::var("VTM_DEV_DARK").is_ok() {
            ui.global::<Theme>().set_dark(true);
        }
        if std::env::var("VTM_DEV_HIDE").is_ok() {
            ui.set_hidden(true);
        }
        if std::env::var("VTM_DEV_ENTRY").is_ok() {
            ui.set_entry_income(std::env::var("VTM_DEV_ENTRY").unwrap() != "expense");
            ui.set_entry_open(true);
            ui.invoke_open_entry();
        }
        if let Ok(v) = std::env::var("VTM_DEV_OVERLAY") {
            if v == "savings" {
                ui.set_savings_open(true);
            } else if v == "ms" {
                ui.invoke_ms_new();
                ui.set_ms_title("Sepatu lari".into());
                ui.set_ms_link("tokoku.id/sepatu".into());
            } else if v == "ms-list" {
                ui.set_ms_open(true);
            } else if v == "recap" {
                ui.invoke_recap_show();
                ui.set_recap_open(true);
            } else if v == "edit" {
                ui.set_edit_id(2);
                ui.set_edit_name("GoPay".into());
                ui.set_edit_kind(1);
                ui.set_edit_open(true);
            }
        }
        if let Ok(v) = std::env::var("VTM_DEV_ACCENT") {
            if let Ok(rgb) = u32::from_str_radix(&v, 16) {
                ui.global::<Theme>().set_accent(rgb_color(rgb));
            }
        }
        ui.invoke_refresh_history();
    }

    ui.run()
}

/// A small generated PNG used as a fake e-wallet logo in debug screenshots.
#[cfg(debug_assertions)]
fn dev_logo() -> Vec<u8> {
    let mut img = image::RgbaImage::new(64, 64);
    for (x, y, p) in img.enumerate_pixels_mut() {
        let inside = (x as i32 - 32).pow(2) + (y as i32 - 32).pow(2) < 28 * 28;
        *p = if inside { image::Rgba([0, 170, 91, 255]) } else { image::Rgba([255, 255, 255, 255]) };
    }
    let mut out = Vec::new();
    let _ = img.write_to(&mut Cursor::new(&mut out), image::ImageFormat::Png);
    out
}

#[cfg(target_os = "android")]
#[no_mangle]
fn android_main(app: slint::android::AndroidApp) {
    let dir = app.internal_data_path().unwrap_or_else(|| PathBuf::from("."));
    slint::android::init(app).unwrap();
    let _ = run(dir);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn logos_are_cropped_square_and_round() {
        // a wide, fully opaque red picture
        let wide = image::DynamicImage::ImageRgba8(image::RgbaImage::from_pixel(300, 100, image::Rgba([255, 0, 0, 255])));
        let out = circle_logo(wide, 128);
        assert_eq!(out.dimensions(), (128, 128));
        assert_eq!(out.get_pixel(64, 64).0[3], 255, "centre is opaque");
        assert_eq!(out.get_pixel(1, 1).0[3], 0, "corner is cut away");
        assert_eq!(out.get_pixel(126, 126).0[3], 0);
        assert_eq!(out.get_pixel(64, 1).0[3] > 0, true, "edge midpoints stay inside the circle");
        // stored form is a PNG that still decodes
        let mut png = Vec::new();
        image::DynamicImage::ImageRgba8(out).write_to(&mut Cursor::new(&mut png), image::ImageFormat::Png).unwrap();
        assert!(normalize_logo(&png).is_some());
        assert!(normalize_logo(b"not an image").is_none());
    }
}
