//! The data model and all business rules. No I/O, no UI: fully unit-testable.

use crate::date::Date;
use crate::money::MAX_AMOUNT;
use serde::{Deserialize, Serialize};

pub const MAX_ACCOUNTS: usize = 30;
pub const MAX_NAME_LEN: usize = 24;
pub const MAX_NOTE_LEN: usize = 120;
pub const MAX_LOGO_BYTES: usize = 256 * 1024;
pub const MAX_BACKGROUND_BYTES: usize = 2 * 1024 * 1024;
pub const MAX_PRESETS: usize = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AccountKind {
    Cash,
    Ewallet,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Account {
    pub id: u32,
    pub name: String,
    pub kind: AccountKind,
    pub balance: i64,
    /// Optional user-supplied logo (validated PNG/JPEG, <= 256 KiB).
    pub logo: Option<Vec<u8>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TxKind {
    Income,
    Expense,
    /// Money leaving `account` towards `peer`.
    TransferOut,
    /// Money arriving in `account` from `peer`.
    TransferIn,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Tx {
    pub id: u64,
    pub kind: TxKind,
    pub amount: i64,
    pub account: u32,
    /// The other account for transfers.
    pub peer: Option<u32>,
    pub date: Date,
    pub note: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Lang {
    En,
    Id,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Theme {
    Dark,
    Light,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Background {
    Solid,
    Gradient(u8),
    /// A user-imported image (stored in `Settings::background_image`).
    Custom,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Settings {
    pub lang: Lang,
    pub theme: Theme,
    /// Accent colour as 0xRRGGBB (preset or picked with the colour picker).
    #[serde(default = "default_accent")]
    pub accent_rgb: u32,
    pub background: Background,
    pub background_image: Option<Vec<u8>>,
    pub presets: Vec<i64>,
    /// Show the in/out line graph on the History page.
    #[serde(default = "default_true")]
    pub graph_show: bool,
    /// Graph granularity: 0 daily, 1 monthly, 2 yearly.
    #[serde(default)]
    pub graph_mode: u8,
}

fn default_true() -> bool {
    true
}

/// One point of the history graph: a day, a month or a year that has at least one income/expense.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChartPoint {
    pub y: i32,
    pub m: u8,
    pub d: u8,
    pub income: i64,
    pub expense: i64,
}

pub const DEFAULT_ACCENT: u32 = 0xD9F75B;

fn default_accent() -> u32 {
    DEFAULT_ACCENT
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            lang: Lang::En,
            theme: Theme::Light,
            accent_rgb: DEFAULT_ACCENT,
            background: Background::Solid,
            background_image: None,
            presets: vec![5_000, 10_000, 20_000, 50_000, 100_000],
            graph_show: true,
            graph_mode: 0,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LedgerError {
    InvalidAmount,
    InvalidName,
    InvalidDate,
    NoSuchAccount,
    SameAccount,
    InsufficientFunds,
    TooManyAccounts,
    InvalidImage,
    TooManyPresets,
    NoSuchTx,
}

impl std::fmt::Display for LedgerError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{self:?}")
    }
}

impl std::error::Error for LedgerError {}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Ledger {
    pub accounts: Vec<Account>,
    pub txs: Vec<Tx>,
    pub settings: Settings,
    next_account: u32,
    next_tx: u64,
}

/// Accept only real PNG or JPEG data and enforce a size cap.
pub fn validate_image(bytes: &[u8], max: usize) -> Result<(), LedgerError> {
    const PNG: &[u8] = &[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
    const JPG: &[u8] = &[0xFF, 0xD8, 0xFF];
    if bytes.is_empty() || bytes.len() > max {
        return Err(LedgerError::InvalidImage);
    }
    if bytes.starts_with(PNG) || bytes.starts_with(JPG) {
        Ok(())
    } else {
        Err(LedgerError::InvalidImage)
    }
}

fn clean_text(s: &str, max: usize) -> String {
    s.chars()
        .filter(|c| !c.is_control())
        .collect::<String>()
        .trim()
        .chars()
        .take(max)
        .collect()
}

impl Ledger {
    pub fn new() -> Self {
        Ledger { next_account: 1, next_tx: 1, ..Default::default() }
    }

    // ---------- accounts ----------

    pub fn add_account(
        &mut self,
        name: &str,
        kind: AccountKind,
        opening_balance: i64,
        logo: Option<Vec<u8>>,
    ) -> Result<u32, LedgerError> {
        let name = clean_text(name, MAX_NAME_LEN);
        if name.is_empty() {
            return Err(LedgerError::InvalidName);
        }
        if !(0..=MAX_AMOUNT).contains(&opening_balance) {
            return Err(LedgerError::InvalidAmount);
        }
        if self.accounts.len() >= MAX_ACCOUNTS {
            return Err(LedgerError::TooManyAccounts);
        }
        if let Some(l) = &logo {
            validate_image(l, MAX_LOGO_BYTES)?;
        }
        if self.next_account == 0 {
            self.next_account = 1;
        }
        let id = self.next_account;
        self.next_account += 1;
        self.accounts.push(Account { id, name, kind, balance: opening_balance, logo });
        Ok(id)
    }

    pub fn account(&self, id: u32) -> Option<&Account> {
        self.accounts.iter().find(|a| a.id == id)
    }

    fn account_mut(&mut self, id: u32) -> Option<&mut Account> {
        self.accounts.iter_mut().find(|a| a.id == id)
    }

    /// Manually correct an account's balance (used by setup / "edit balance").
    pub fn set_balance(&mut self, id: u32, balance: i64) -> Result<(), LedgerError> {
        if !(0..=MAX_AMOUNT).contains(&balance) {
            return Err(LedgerError::InvalidAmount);
        }
        self.account_mut(id).ok_or(LedgerError::NoSuchAccount)?.balance = balance;
        Ok(())
    }

    pub fn rename_account(&mut self, id: u32, name: &str) -> Result<(), LedgerError> {
        let name = clean_text(name, MAX_NAME_LEN);
        if name.is_empty() {
            return Err(LedgerError::InvalidName);
        }
        self.account_mut(id).ok_or(LedgerError::NoSuchAccount)?.name = name;
        Ok(())
    }

    pub fn set_logo(&mut self, id: u32, logo: Option<Vec<u8>>) -> Result<(), LedgerError> {
        if let Some(l) = &logo {
            validate_image(l, MAX_LOGO_BYTES)?;
        }
        self.account_mut(id).ok_or(LedgerError::NoSuchAccount)?.logo = logo;
        Ok(())
    }

    /// Delete an account only if it holds no history, to keep the ledger consistent.
    pub fn remove_account(&mut self, id: u32) -> bool {
        let used = self.txs.iter().any(|t| t.account == id || t.peer == Some(id));
        if used {
            return false;
        }
        let before = self.accounts.len();
        self.accounts.retain(|a| a.id != id);
        self.accounts.len() != before
    }

    pub fn total(&self) -> i64 {
        self.accounts.iter().map(|a| a.balance).sum()
    }

    // ---------- transactions ----------

    fn check_amount(amount: i64) -> Result<(), LedgerError> {
        if (1..=MAX_AMOUNT).contains(&amount) {
            Ok(())
        } else {
            Err(LedgerError::InvalidAmount)
        }
    }

    fn push_tx(&mut self, kind: TxKind, amount: i64, account: u32, peer: Option<u32>, date: Date, note: String) -> u64 {
        if self.next_tx == 0 {
            self.next_tx = 1;
        }
        let id = self.next_tx;
        self.next_tx += 1;
        self.txs.push(Tx { id, kind, amount, account, peer, date, note });
        id
    }

    pub fn add_income(&mut self, account: u32, amount: i64, date: Date, note: &str) -> Result<u64, LedgerError> {
        Self::check_amount(amount)?;
        let acc = self.account_mut(account).ok_or(LedgerError::NoSuchAccount)?;
        acc.balance = acc.balance.checked_add(amount).filter(|b| *b <= MAX_AMOUNT).ok_or(LedgerError::InvalidAmount)?;
        Ok(self.push_tx(TxKind::Income, amount, account, None, date, clean_text(note, MAX_NOTE_LEN)))
    }

    pub fn add_expense(&mut self, account: u32, amount: i64, date: Date, note: &str) -> Result<u64, LedgerError> {
        Self::check_amount(amount)?;
        let acc = self.account_mut(account).ok_or(LedgerError::NoSuchAccount)?;
        if acc.balance < amount {
            return Err(LedgerError::InsufficientFunds);
        }
        acc.balance -= amount;
        Ok(self.push_tx(TxKind::Expense, amount, account, None, date, clean_text(note, MAX_NOTE_LEN)))
    }

    /// Move money between two accounts (cash <-> e-wallet, e-wallet <-> e-wallet).
    /// Atomic: either both balances change or neither does.
    pub fn transfer(&mut self, from: u32, to: u32, amount: i64, date: Date) -> Result<(), LedgerError> {
        Self::check_amount(amount)?;
        if from == to {
            return Err(LedgerError::SameAccount);
        }
        let src = self.account(from).ok_or(LedgerError::NoSuchAccount)?.balance;
        let dst = self.account(to).ok_or(LedgerError::NoSuchAccount)?.balance;
        if src < amount {
            return Err(LedgerError::InsufficientFunds);
        }
        let new_dst = dst.checked_add(amount).filter(|b| *b <= MAX_AMOUNT).ok_or(LedgerError::InvalidAmount)?;
        self.account_mut(from).unwrap().balance = src - amount;
        self.account_mut(to).unwrap().balance = new_dst;
        self.push_tx(TxKind::TransferOut, amount, from, Some(to), date, String::new());
        self.push_tx(TxKind::TransferIn, amount, to, Some(from), date, String::new());
        Ok(())
    }

    /// Delete an income/expense and reverse its effect. Transfers are not deletable
    /// (they would need to be undone as a pair); returns an error for them.
    pub fn delete_tx(&mut self, id: u64) -> Result<(), LedgerError> {
        let pos = self.txs.iter().position(|t| t.id == id).ok_or(LedgerError::NoSuchTx)?;
        let tx = self.txs[pos].clone();
        match tx.kind {
            TxKind::Income => {
                let acc = self.account_mut(tx.account).ok_or(LedgerError::NoSuchAccount)?;
                if acc.balance < tx.amount {
                    return Err(LedgerError::InsufficientFunds);
                }
                acc.balance -= tx.amount;
            }
            TxKind::Expense => {
                let acc = self.account_mut(tx.account).ok_or(LedgerError::NoSuchAccount)?;
                acc.balance = acc.balance.checked_add(tx.amount).filter(|b| *b <= MAX_AMOUNT).ok_or(LedgerError::InvalidAmount)?;
            }
            TxKind::TransferOut | TxKind::TransferIn => return Err(LedgerError::NoSuchTx),
        }
        self.txs.remove(pos);
        Ok(())
    }

    // ---------- history & summaries ----------

    /// History filtered by year, optional month, optional day; newest first.
    pub fn history(&self, year: i32, month: Option<u8>, day: Option<u8>) -> Vec<&Tx> {
        let mut v: Vec<&Tx> = self
            .txs
            .iter()
            .filter(|t| t.date.y == year && month.map_or(true, |m| t.date.m == m) && day.map_or(true, |d| t.date.d == d))
            .collect();
        v.sort_by(|a, b| (b.date, b.id).cmp(&(a.date, a.id)));
        v
    }

    /// The newest `n` transactions regardless of date filters.
    pub fn recent(&self, n: usize) -> Vec<&Tx> {
        let mut v: Vec<&Tx> = self.txs.iter().collect();
        v.sort_by(|a, b| (b.date, b.id).cmp(&(a.date, a.id)));
        v.truncate(n);
        v
    }

    /// Points for the history graph, oldest first. Only periods that have income or expense
    /// appear, so the horizontal axis grows by itself as new days/months/years get entries.
    /// mode 0 = per day, 1 = per month (both limited to `year`, and to `month` when given for
    /// daily), 2 = per year over all data. Transfers are ignored.
    pub fn chart(&self, mode: u8, year: i32, month: Option<u8>) -> Vec<ChartPoint> {
        use std::collections::BTreeMap;
        let mut map: BTreeMap<Date, (i64, i64)> = BTreeMap::new();
        for t in &self.txs {
            if !matches!(t.kind, TxKind::Income | TxKind::Expense) {
                continue;
            }
            let key = match mode {
                2 => Date { y: t.date.y, m: 1, d: 1 },
                1 => {
                    if t.date.y != year {
                        continue;
                    }
                    Date { y: t.date.y, m: t.date.m, d: 1 }
                }
                _ => {
                    if t.date.y != year || month.map_or(false, |m| t.date.m != m) {
                        continue;
                    }
                    t.date
                }
            };
            let e = map.entry(key).or_insert((0, 0));
            if t.kind == TxKind::Income {
                e.0 += t.amount;
            } else {
                e.1 += t.amount;
            }
        }
        map.into_iter().map(|(k, (i, x))| ChartPoint { y: k.y, m: k.m, d: k.d, income: i, expense: x }).collect()
    }

    /// (income, expense) totals for a set of transactions. Transfers are neutral.
    pub fn totals(txs: &[&Tx]) -> (i64, i64) {
        let mut inc = 0i64;
        let mut exp = 0i64;
        for t in txs {
            match t.kind {
                TxKind::Income => inc += t.amount,
                TxKind::Expense => exp += t.amount,
                _ => {}
            }
        }
        (inc, exp)
    }

    // ---------- settings ----------

    pub fn set_presets(&mut self, presets: Vec<i64>) -> Result<(), LedgerError> {
        if presets.len() > MAX_PRESETS {
            return Err(LedgerError::TooManyPresets);
        }
        if presets.iter().any(|p| !(1..=MAX_AMOUNT).contains(p)) {
            return Err(LedgerError::InvalidAmount);
        }
        self.settings.presets = presets;
        Ok(())
    }

    pub fn set_background_image(&mut self, bytes: Vec<u8>) -> Result<(), LedgerError> {
        validate_image(&bytes, MAX_BACKGROUND_BYTES)?;
        self.settings.background_image = Some(bytes);
        self.settings.background = Background::Custom;
        Ok(())
    }

    /// Verify the books are internally consistent (used in tests and on load).
    pub fn is_consistent(&self) -> bool {
        self.accounts.iter().all(|a| a.balance >= 0 && a.balance <= MAX_AMOUNT)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(y: i32, m: u8, dd: u8) -> Date {
        Date::new(y, m, dd).unwrap()
    }

    fn setup() -> (Ledger, u32, u32) {
        let mut l = Ledger::new();
        let cash = l.add_account("Cash", AccountKind::Cash, 100_000, None).unwrap();
        let gopay = l.add_account("GoPay", AccountKind::Ewallet, 50_000, None).unwrap();
        (l, cash, gopay)
    }

    #[test]
    fn total_is_sum() {
        let (l, _, _) = setup();
        assert_eq!(l.total(), 150_000);
    }

    #[test]
    fn income_and_expense_change_balance() {
        let (mut l, cash, _) = setup();
        l.add_income(cash, 25_000, d(2026, 12, 15), "Salary\u{0007}").unwrap();
        assert_eq!(l.account(cash).unwrap().balance, 125_000);
        l.add_expense(cash, 10_000, d(2026, 12, 15), "Food").unwrap();
        assert_eq!(l.account(cash).unwrap().balance, 115_000);
        // control characters stripped
        assert_eq!(l.txs[0].note, "Salary");
    }

    #[test]
    fn rejects_bad_input() {
        let (mut l, cash, _) = setup();
        let day = d(2026, 12, 15);
        assert_eq!(l.add_income(cash, 0, day, ""), Err(LedgerError::InvalidAmount));
        assert_eq!(l.add_income(cash, -5, day, ""), Err(LedgerError::InvalidAmount));
        assert_eq!(l.add_expense(cash, 1_000_000, day, ""), Err(LedgerError::InsufficientFunds));
        assert_eq!(l.add_income(999, 5, day, ""), Err(LedgerError::NoSuchAccount));
        assert_eq!(l.add_account("  ", AccountKind::Cash, 0, None), Err(LedgerError::InvalidName));
        assert_eq!(l.add_income(cash, MAX_AMOUNT, day, ""), Err(LedgerError::InvalidAmount));
        assert_eq!(l.account(cash).unwrap().balance, 100_000);
    }

    #[test]
    fn transfer_is_atomic_and_conserves_total() {
        let (mut l, cash, gopay) = setup();
        let before = l.total();
        l.transfer(cash, gopay, 40_000, d(2026, 12, 15)).unwrap();
        assert_eq!(l.account(cash).unwrap().balance, 60_000);
        assert_eq!(l.account(gopay).unwrap().balance, 90_000);
        assert_eq!(l.total(), before);
        // failures leave everything untouched
        assert_eq!(l.transfer(cash, gopay, 999_999, d(2026, 12, 15)), Err(LedgerError::InsufficientFunds));
        assert_eq!(l.transfer(cash, cash, 1, d(2026, 12, 15)), Err(LedgerError::SameAccount));
        assert_eq!(l.transfer(cash, 77, 1, d(2026, 12, 15)), Err(LedgerError::NoSuchAccount));
        assert_eq!(l.total(), before);
        assert_eq!(l.txs.len(), 2);
    }

    #[test]
    fn transfers_do_not_count_as_income_or_expense() {
        let (mut l, cash, gopay) = setup();
        l.transfer(gopay, cash, 10_000, d(2026, 12, 15)).unwrap();
        let h = l.history(2026, Some(12), None);
        assert_eq!(Ledger::totals(&h), (0, 0));
    }

    #[test]
    fn history_filters_and_sorts_newest_first() {
        let (mut l, cash, _) = setup();
        l.add_income(cash, 1_000, d(2026, 11, 30), "a").unwrap();
        l.add_income(cash, 2_000, d(2026, 12, 1), "b").unwrap();
        l.add_expense(cash, 500, d(2026, 12, 15), "c").unwrap();
        l.add_income(cash, 3_000, d(2025, 12, 15), "d").unwrap();
        let dec = l.history(2026, Some(12), None);
        assert_eq!(dec.len(), 2);
        assert_eq!(dec[0].note, "c");
        assert_eq!(l.history(2026, None, None).len(), 3);
        assert_eq!(l.history(2026, Some(12), Some(1)).len(), 1);
        assert_eq!(Ledger::totals(&dec), (2_000, 500));
    }

    #[test]
    fn recent_is_newest_first_and_limited() {
        let (mut l, cash, _) = setup();
        for i in 1..=5u8 {
            l.add_income(cash, 100, d(2026, 12, i), &format!("n{i}")).unwrap();
        }
        let r = l.recent(3);
        assert_eq!(r.len(), 3);
        assert_eq!(r[0].note, "n5");
        assert_eq!(r[2].note, "n3");
    }

    #[test]
    fn chart_groups_by_day_month_year_and_skips_empty_periods() {
        let (mut l, cash, gopay) = setup();
        l.add_income(cash, 100, d(2026, 12, 14), "").unwrap();
        l.add_income(cash, 50, d(2026, 12, 14), "").unwrap();
        l.add_expense(cash, 30, d(2026, 12, 16), "").unwrap();
        l.add_income(cash, 10, d(2026, 11, 2), "").unwrap();
        l.add_income(cash, 7, d(2025, 5, 2), "").unwrap();
        l.transfer(cash, gopay, 20, d(2026, 12, 15)).unwrap();
        let day = l.chart(0, 2026, Some(12));
        assert_eq!(day.len(), 2); // the 15th (transfer only) and empty days do not appear
        assert_eq!((day[0].d, day[0].income, day[0].expense), (14, 150, 0));
        assert_eq!((day[1].d, day[1].income, day[1].expense), (16, 0, 30));
        assert_eq!(l.chart(0, 2026, None).len(), 3);
        let mon = l.chart(1, 2026, None);
        assert_eq!(mon.iter().map(|p| p.m).collect::<Vec<_>>(), vec![11, 12]);
        assert_eq!(mon[1].income, 150);
        let yr = l.chart(2, 0, None);
        assert_eq!(yr.iter().map(|p| p.y).collect::<Vec<_>>(), vec![2025, 2026]);
    }

    #[test]
    fn old_settings_without_graph_fields_default_to_visible_daily() {
        let mut v = serde_json::to_value(Settings::default()).unwrap();
        let o = v.as_object_mut().unwrap();
        o.remove("graph_show");
        o.remove("graph_mode");
        let s: Settings = serde_json::from_value(v).unwrap();
        assert!(s.graph_show);
        assert_eq!(s.graph_mode, 0);
    }

    #[test]
    fn old_settings_without_accent_still_load() {
        let mut v = serde_json::to_value(Settings::default()).unwrap();
        v.as_object_mut().unwrap().remove("accent_rgb");
        let s: Settings = serde_json::from_value(v).unwrap();
        assert_eq!(s.accent_rgb, DEFAULT_ACCENT);
    }

    #[test]
    fn delete_reverses_effect() {
        let (mut l, cash, _) = setup();
        let id = l.add_expense(cash, 30_000, d(2026, 12, 15), "x").unwrap();
        l.delete_tx(id).unwrap();
        assert_eq!(l.account(cash).unwrap().balance, 100_000);
        assert_eq!(l.delete_tx(id), Err(LedgerError::NoSuchTx));
    }

    #[test]
    fn accounts_with_history_cannot_be_removed() {
        let (mut l, cash, gopay) = setup();
        l.add_income(cash, 1, d(2026, 12, 15), "").unwrap();
        assert!(!l.remove_account(cash));
        assert!(l.remove_account(gopay));
    }

    #[test]
    fn image_validation() {
        let png = [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 0, 0];
        let (mut l, cash, _) = setup();
        assert!(l.set_logo(cash, Some(png.to_vec())).is_ok());
        assert_eq!(l.set_logo(cash, Some(b"<svg onload=x>".to_vec())), Err(LedgerError::InvalidImage));
        let mut oversized = vec![0xFF, 0xD8, 0xFF];
        oversized.resize(MAX_LOGO_BYTES + 1, 0);
        assert_eq!(l.set_logo(cash, Some(oversized)), Err(LedgerError::InvalidImage));
        assert!(l.set_background_image(png.to_vec()).is_ok());
        assert_eq!(l.settings.background, Background::Custom);
    }

    #[test]
    fn presets_validation() {
        let (mut l, _, _) = setup();
        assert!(l.set_presets(vec![1_000, 2_000]).is_ok());
        assert_eq!(l.set_presets(vec![0]), Err(LedgerError::InvalidAmount));
        assert_eq!(l.set_presets(vec![1; 9]), Err(LedgerError::TooManyPresets));
    }

    #[test]
    fn name_is_truncated() {
        let mut l = Ledger::new();
        let id = l.add_account(&"x".repeat(100), AccountKind::Cash, 0, None).unwrap();
        assert_eq!(l.account(id).unwrap().name.chars().count(), MAX_NAME_LEN);
    }
}
