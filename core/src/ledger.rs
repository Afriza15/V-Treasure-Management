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
    /// Money leaving `account` into a savings pot (the pot's name is kept in `note`).
    ToSavings,
    /// Money coming out of a savings pot into `account` (the pot's name is kept in `note`).
    FromSavings,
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
    /// Account preselected in the income / expense form (None = first account).
    #[serde(default)]
    pub default_income: Option<u32>,
    #[serde(default)]
    pub default_expense: Option<u32>,
    /// Account chips, note chips and quick amounts: true = laid out downwards (default), false = swipe sideways.
    #[serde(default = "default_true")]
    pub wrap_accounts: bool,
    #[serde(default = "default_true")]
    pub wrap_notes: bool,
    #[serde(default = "default_true")]
    pub wrap_amounts: bool,
    /// Note choices shown under the note field. Entries starting with '@' are built-in names that
    /// follow the app language; anything else is the user's own text.
    #[serde(default = "default_notes_income")]
    pub notes_income: Vec<String>,
    #[serde(default = "default_notes_expense")]
    pub notes_expense: Vec<String>,
}

pub const MAX_NOTE_OPTIONS: usize = 30;
pub const MAX_NOTE_OPTION_LEN: usize = 24;

fn default_notes_income() -> Vec<String> {
    ["@salary", "@cat_other"].iter().map(|s| s.to_string()).collect()
}

fn default_notes_expense() -> Vec<String> {
    ["@cat_food", "@cat_play", "@cat_shop", "@cat_topup", "@cat_game", "@cat_other"].iter().map(|s| s.to_string()).collect()
}

/// The text to show for a stored note option (built-ins are translated).
pub fn note_label(lang: Lang, raw: &str) -> String {
    match raw.strip_prefix('@') {
        Some(key) => {
            let v = crate::i18n::t(lang, key);
            if v == "?" { key.to_string() } else { v.to_string() }
        }
        None => raw.to_string(),
    }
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
            default_income: None,
            default_expense: None,
            wrap_accounts: true,
            wrap_notes: true,
            wrap_amounts: true,
            notes_income: default_notes_income(),
            notes_expense: default_notes_expense(),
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
    TooManyPots,
    DuplicateNote,
    TooManyNotes,
    NoSuchNote,
    InvalidLink,
    TooManyMilestones,
    NoSuchMilestone,
    NoSuchPot,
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
    /// Savings pots: kept apart from the accounts, never part of the home total or the widget.
    #[serde(default)]
    pub savings: Vec<Pot>,
    next_account: u32,
    next_tx: u64,
    #[serde(default)]
    next_pot: u32,
    /// Wish list ("milestones"): things the user is saving up for.
    #[serde(default)]
    pub milestones: Vec<Milestone>,
    #[serde(default)]
    next_milestone: u32,
}

/// One wish-list entry: a title, an optional link (e.g. an online-shop page) and an optional picture.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Milestone {
    pub id: u32,
    pub title: String,
    /// Empty when the user gave no link; otherwise always a validated http(s) URL.
    pub link: String,
    /// Optional picture (validated PNG/JPEG, <= 400 KiB).
    pub image: Option<Vec<u8>>,
}

pub const MAX_MILESTONES: usize = 50;
pub const MAX_MILESTONE_TITLE: usize = 60;
pub const MAX_LINK_LEN: usize = 500;
pub const MAX_MILESTONE_IMAGE: usize = 400 * 1024;

/// What to do with a milestone's picture when editing it.
#[derive(Debug, Clone)]
pub enum ImageEdit {
    Keep,
    Remove,
    Set(Vec<u8>),
}

/// Turn what the user typed into a safe web address. Empty stays empty. A missing scheme becomes
/// `https://`; only http(s) with a plain host name (letters, digits, dots, dashes, optional port)
/// is accepted, so `javascript:`, `file:`, `intent:` and the like never get through.
pub fn normalize_link(input: &str) -> Result<String, LedgerError> {
    let t = input.trim();
    if t.is_empty() {
        return Ok(String::new());
    }
    if t.len() > MAX_LINK_LEN || t.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return Err(LedgerError::InvalidLink);
    }
    let lower = t.to_ascii_lowercase();
    let full = if lower.starts_with("http://") || lower.starts_with("https://") {
        t.to_string()
    } else if t.contains("://") {
        return Err(LedgerError::InvalidLink);
    } else {
        format!("https://{t}")
    };
    let rest = &full[full.find("://").unwrap() + 3..];
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    let (host, port) = match authority.rsplit_once(':') {
        Some((h, p)) => (h, Some(p)),
        None => (authority, None),
    };
    let host_ok = !host.is_empty()
        && host.contains('.')
        && !host.starts_with(['.', '-'])
        && !host.ends_with(['.', '-'])
        && host.chars().all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-');
    let port_ok = port.map_or(true, |p| !p.is_empty() && p.len() <= 5 && p.chars().all(|c| c.is_ascii_digit()));
    if host_ok && port_ok {
        Ok(full)
    } else {
        Err(LedgerError::InvalidLink)
    }
}

/// One savings pot (e.g. "Emergency fund").
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Pot {
    pub id: u32,
    pub name: String,
    pub amount: i64,
}

pub const MAX_POTS: usize = 30;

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

    pub fn set_account_kind(&mut self, id: u32, kind: AccountKind) -> Result<(), LedgerError> {
        self.account_mut(id).ok_or(LedgerError::NoSuchAccount)?.kind = kind;
        Ok(())
    }

    /// Drag and drop: move the account at index `from` so that it ends up at index `to`.
    /// The order is what Home and the widget show.
    pub fn move_account(&mut self, from: usize, to: usize) -> bool {
        let n = self.accounts.len();
        if from >= n || to >= n {
            return false;
        }
        if from != to {
            let a = self.accounts.remove(from);
            self.accounts.insert(to, a);
        }
        true
    }

    /// Choose the account preselected when adding income (`income == true`) or expense.
    pub fn set_default_account(&mut self, income: bool, id: Option<u32>) -> Result<(), LedgerError> {
        if let Some(id) = id {
            self.account(id).ok_or(LedgerError::NoSuchAccount)?;
        }
        if income {
            self.settings.default_income = id;
        } else {
            self.settings.default_expense = id;
        }
        Ok(())
    }

    /// The account the entry form starts on: the chosen default, else the first account.
    pub fn default_account(&self, income: bool) -> Option<u32> {
        let pick = if income { self.settings.default_income } else { self.settings.default_expense };
        pick.filter(|id| self.account(*id).is_some()).or_else(|| self.accounts.first().map(|a| a.id))
    }

    // ---------- savings pots ----------

    pub fn add_pot(&mut self, name: &str, amount: i64) -> Result<u32, LedgerError> {
        let name = clean_text(name, MAX_NAME_LEN);
        if name.is_empty() {
            return Err(LedgerError::InvalidName);
        }
        if !(0..=MAX_AMOUNT).contains(&amount) {
            return Err(LedgerError::InvalidAmount);
        }
        if self.savings.len() >= MAX_POTS {
            return Err(LedgerError::TooManyPots);
        }
        if self.next_pot == 0 {
            self.next_pot = 1;
        }
        let id = self.next_pot;
        self.next_pot += 1;
        self.savings.push(Pot { id, name, amount });
        Ok(id)
    }

    /// Add (`delta > 0`) or take out (`delta < 0`) money; a pot never goes below zero.
    pub fn pot_change(&mut self, id: u32, delta: i64) -> Result<(), LedgerError> {
        if delta == 0 || delta.abs() > MAX_AMOUNT {
            return Err(LedgerError::InvalidAmount);
        }
        let p = self.savings.iter_mut().find(|p| p.id == id).ok_or(LedgerError::NoSuchAccount)?;
        let next = p.amount.checked_add(delta).ok_or(LedgerError::InvalidAmount)?;
        if next < 0 {
            return Err(LedgerError::InsufficientFunds);
        }
        if next > MAX_AMOUNT {
            return Err(LedgerError::InvalidAmount);
        }
        p.amount = next;
        Ok(())
    }

    pub fn remove_pot(&mut self, id: u32) -> bool {
        let before = self.savings.len();
        self.savings.retain(|p| p.id != id);
        self.savings.len() != before
    }

    pub fn savings_total(&self) -> i64 {
        self.savings.iter().map(|p| p.amount).sum()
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
        if self.settings.default_income == Some(id) {
            self.settings.default_income = None;
        }
        if self.settings.default_expense == Some(id) {
            self.settings.default_expense = None;
        }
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
            TxKind::TransferOut | TxKind::TransferIn | TxKind::ToSavings | TxKind::FromSavings => return Err(LedgerError::NoSuchTx),
        }
        self.txs.remove(pos);
        Ok(())
    }

    // ---------- savings transfers ----------

    /// Move money between an account and a savings pot and record it in the history.
    /// `to_savings == true`: account -> pot, otherwise pot -> account. Atomic.
    pub fn transfer_savings(&mut self, account: u32, pot: u32, amount: i64, date: Date, to_savings: bool) -> Result<(), LedgerError> {
        Self::check_amount(amount)?;
        let bal = self.account(account).ok_or(LedgerError::NoSuchAccount)?.balance;
        let (pot_amount, pot_name) = {
            let p = self.savings.iter().find(|p| p.id == pot).ok_or(LedgerError::NoSuchPot)?;
            (p.amount, p.name.clone())
        };
        let (new_bal, new_pot) = if to_savings {
            if bal < amount {
                return Err(LedgerError::InsufficientFunds);
            }
            (bal - amount, pot_amount.checked_add(amount).filter(|v| *v <= MAX_AMOUNT).ok_or(LedgerError::InvalidAmount)?)
        } else {
            if pot_amount < amount {
                return Err(LedgerError::InsufficientFunds);
            }
            (bal.checked_add(amount).filter(|v| *v <= MAX_AMOUNT).ok_or(LedgerError::InvalidAmount)?, pot_amount - amount)
        };
        self.account_mut(account).unwrap().balance = new_bal;
        self.savings.iter_mut().find(|p| p.id == pot).unwrap().amount = new_pot;
        let kind = if to_savings { TxKind::ToSavings } else { TxKind::FromSavings };
        self.push_tx(kind, amount, account, None, date, pot_name);
        Ok(())
    }

    // ---------- note options ----------

    fn notes_mut(&mut self, income: bool) -> &mut Vec<String> {
        if income {
            &mut self.settings.notes_income
        } else {
            &mut self.settings.notes_expense
        }
    }

    pub fn notes(&self, income: bool) -> &[String] {
        if income {
            &self.settings.notes_income
        } else {
            &self.settings.notes_expense
        }
    }

    fn clean_note_option(text: &str) -> Result<String, LedgerError> {
        // a leading '@' would be mistaken for a built-in name
        let t = clean_text(text, MAX_NOTE_OPTION_LEN + 8);
        let t: String = t.trim_start_matches('@').trim().chars().take(MAX_NOTE_OPTION_LEN).collect();
        if t.is_empty() {
            Err(LedgerError::InvalidName)
        } else {
            Ok(t)
        }
    }

    fn note_taken(&self, income: bool, text: &str, except: Option<usize>) -> bool {
        let lang = self.settings.lang;
        let want = text.to_lowercase();
        self.notes(income).iter().enumerate().any(|(i, n)| Some(i) != except && note_label(lang, n).to_lowercase() == want)
    }

    pub fn add_note(&mut self, income: bool, text: &str) -> Result<(), LedgerError> {
        let t = Self::clean_note_option(text)?;
        if self.notes(income).len() >= MAX_NOTE_OPTIONS {
            return Err(LedgerError::TooManyNotes);
        }
        if self.note_taken(income, &t, None) {
            return Err(LedgerError::DuplicateNote);
        }
        self.notes_mut(income).push(t);
        Ok(())
    }

    pub fn rename_note(&mut self, income: bool, idx: usize, text: &str) -> Result<(), LedgerError> {
        let t = Self::clean_note_option(text)?;
        if idx >= self.notes(income).len() {
            return Err(LedgerError::NoSuchNote);
        }
        if self.note_taken(income, &t, Some(idx)) {
            return Err(LedgerError::DuplicateNote);
        }
        self.notes_mut(income)[idx] = t;
        Ok(())
    }

    pub fn remove_note(&mut self, income: bool, idx: usize) -> Result<(), LedgerError> {
        if idx >= self.notes(income).len() {
            return Err(LedgerError::NoSuchNote);
        }
        self.notes_mut(income).remove(idx);
        Ok(())
    }

    /// Reorder: the option at `from` ends up at index `to`.
    pub fn move_note(&mut self, income: bool, from: usize, to: usize) -> Result<(), LedgerError> {
        let n = self.notes(income).len();
        if from >= n || to >= n {
            return Err(LedgerError::NoSuchNote);
        }
        let v = self.notes_mut(income);
        let item = v.remove(from);
        v.insert(to, item);
        Ok(())
    }

    // ---------- milestones ----------

    fn clean_milestone_title(title: &str) -> Result<String, LedgerError> {
        let t = clean_text(title, MAX_MILESTONE_TITLE);
        if t.is_empty() {
            Err(LedgerError::InvalidName)
        } else {
            Ok(t)
        }
    }

    pub fn add_milestone(&mut self, title: &str, link: &str, image: Option<Vec<u8>>) -> Result<u32, LedgerError> {
        let title = Self::clean_milestone_title(title)?;
        let link = normalize_link(link)?;
        if let Some(i) = &image {
            validate_image(i, MAX_MILESTONE_IMAGE)?;
        }
        if self.milestones.len() >= MAX_MILESTONES {
            return Err(LedgerError::TooManyMilestones);
        }
        if self.next_milestone == 0 {
            self.next_milestone = 1;
        }
        let id = self.next_milestone;
        self.next_milestone += 1;
        // newest first
        self.milestones.insert(0, Milestone { id, title, link, image });
        Ok(id)
    }

    pub fn edit_milestone(&mut self, id: u32, title: &str, link: &str, image: ImageEdit) -> Result<(), LedgerError> {
        let title = Self::clean_milestone_title(title)?;
        let link = normalize_link(link)?;
        if let ImageEdit::Set(i) = &image {
            validate_image(i, MAX_MILESTONE_IMAGE)?;
        }
        let m = self.milestones.iter_mut().find(|m| m.id == id).ok_or(LedgerError::NoSuchMilestone)?;
        m.title = title;
        m.link = link;
        match image {
            ImageEdit::Keep => {}
            ImageEdit::Remove => m.image = None,
            ImageEdit::Set(i) => m.image = Some(i),
        }
        Ok(())
    }

    pub fn remove_milestone(&mut self, id: u32) -> bool {
        let before = self.milestones.len();
        self.milestones.retain(|m| m.id != id);
        self.milestones.len() != before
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
    fn edit_kind_and_reorder_accounts() {
        let (mut l, cash, gopay) = setup();
        let ovo = l.add_account("OVO", AccountKind::Ewallet, 0, None).unwrap();
        l.set_account_kind(cash, AccountKind::Ewallet).unwrap();
        assert_eq!(l.account(cash).unwrap().kind, AccountKind::Ewallet);
        assert!(l.set_account_kind(999, AccountKind::Cash).is_err());
        assert!(l.move_account(2, 0)); // OVO to the top
        assert_eq!(l.accounts.iter().map(|a| a.id).collect::<Vec<_>>(), vec![ovo, cash, gopay]);
        assert!(l.move_account(0, 2));
        assert_eq!(l.accounts.iter().map(|a| a.id).collect::<Vec<_>>(), vec![cash, gopay, ovo]);
        assert!(!l.move_account(0, 3));
        assert!(l.is_consistent() && l.total() == 150_000);
    }

    #[test]
    fn default_accounts_for_income_and_expense() {
        let (mut l, cash, gopay) = setup();
        assert_eq!(l.default_account(true), Some(cash)); // nothing chosen: first account
        l.set_default_account(true, Some(gopay)).unwrap();
        l.set_default_account(false, Some(cash)).unwrap();
        assert_eq!(l.default_account(true), Some(gopay));
        assert_eq!(l.default_account(false), Some(cash));
        assert!(l.set_default_account(true, Some(42)).is_err());
        l.remove_account(gopay);
        assert_eq!(l.settings.default_income, None);
        assert_eq!(l.default_account(true), Some(cash));
    }

    #[test]
    fn savings_are_separate_from_the_total() {
        let (mut l, _, _) = setup();
        let before = l.total();
        let p = l.add_pot("Emergency", 500_000).unwrap();
        l.pot_change(p, 250_000).unwrap();
        assert_eq!(l.savings_total(), 750_000);
        assert_eq!(l.total(), before);
        assert_eq!(l.pot_change(p, -800_000), Err(LedgerError::InsufficientFunds));
        l.pot_change(p, -750_000).unwrap();
        assert_eq!(l.savings_total(), 0);
        assert!(l.add_pot("  ", 1).is_err());
        assert!(l.remove_pot(p) && !l.remove_pot(p));
    }

    #[test]
    fn old_data_without_savings_still_loads() {
        let l = Ledger::new();
        let mut v = serde_json::to_value(&l).unwrap();
        let o = v.as_object_mut().unwrap();
        o.remove("savings");
        o.remove("next_pot");
        let l2: Ledger = serde_json::from_value(v).unwrap();
        assert!(l2.savings.is_empty());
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

    #[test]
    fn savings_transfer_moves_money_and_shows_in_history() {
        let (mut l, cash, _) = setup();
        let pot = l.add_pot("Holiday", 10_000).unwrap();
        let day = d(2026, 12, 15);
        l.transfer_savings(cash, pot, 30_000, day, true).unwrap();
        assert_eq!(l.account(cash).unwrap().balance, 70_000);
        assert_eq!(l.savings[0].amount, 40_000);
        // the home total shrinks, savings are still kept apart
        assert_eq!(l.total(), 120_000);
        l.transfer_savings(cash, pot, 5_000, day, false).unwrap();
        assert_eq!(l.account(cash).unwrap().balance, 75_000);
        assert_eq!(l.savings[0].amount, 35_000);
        let h = l.history(2026, Some(12), None);
        assert_eq!(h.len(), 2);
        assert!(h.iter().any(|t| t.kind == TxKind::ToSavings && t.note == "Holiday" && t.amount == 30_000));
        assert!(h.iter().any(|t| t.kind == TxKind::FromSavings));
        // neutral for income/expense totals, and not deletable
        assert_eq!(Ledger::totals(&h), (0, 0));
        assert_eq!(l.delete_tx(h[0].id), Err(LedgerError::NoSuchTx));
    }

    #[test]
    fn savings_transfer_rejects_bad_requests_without_changes() {
        let (mut l, cash, _) = setup();
        let pot = l.add_pot("P", 1_000).unwrap();
        let day = d(2026, 12, 15);
        assert_eq!(l.transfer_savings(cash, pot, 999_999, day, true), Err(LedgerError::InsufficientFunds));
        assert_eq!(l.transfer_savings(cash, pot, 2_000, day, false), Err(LedgerError::InsufficientFunds));
        assert_eq!(l.transfer_savings(cash, pot, 0, day, true), Err(LedgerError::InvalidAmount));
        assert_eq!(l.transfer_savings(cash, 999, 5, day, true), Err(LedgerError::NoSuchPot));
        assert_eq!(l.transfer_savings(999, pot, 5, day, true), Err(LedgerError::NoSuchAccount));
        assert_eq!(l.account(cash).unwrap().balance, 100_000);
        assert_eq!(l.savings[0].amount, 1_000);
        assert!(l.txs.is_empty());
    }

    #[test]
    fn note_options_add_edit_delete_reorder() {
        let mut l = Ledger::new();
        // built-ins first, in the order the user saw before
        assert_eq!(l.notes(false).len(), 6);
        assert_eq!(l.notes(true), ["@salary", "@cat_other"]);
        assert_eq!(note_label(Lang::En, "@cat_food"), "Food/Drink");
        assert_eq!(note_label(Lang::Id, "@cat_food"), "Makanan/Minuman");
        assert_eq!(note_label(Lang::En, "Coffee"), "Coffee");

        l.add_note(false, "  Coffee ").unwrap();
        assert_eq!(l.notes(false).last().unwrap(), "Coffee");
        assert_eq!(l.add_note(false, "coffee"), Err(LedgerError::DuplicateNote));
        assert_eq!(l.add_note(false, "food/drink"), Err(LedgerError::DuplicateNote), "built-in names count too");
        assert_eq!(l.add_note(false, "   "), Err(LedgerError::InvalidName));
        assert_eq!(l.add_note(false, "@@"), Err(LedgerError::InvalidName));
        // a typed '@' can never forge a built-in token
        l.add_note(false, "@secret").unwrap();
        assert_eq!(l.notes(false).last().unwrap(), "secret");

        l.rename_note(false, 0, "Meals").unwrap();
        assert_eq!(l.notes(false)[0], "Meals");
        assert_eq!(l.rename_note(false, 0, "Play"), Err(LedgerError::DuplicateNote));
        l.rename_note(false, 0, "meals").unwrap(); // renaming to itself (other case) is fine
        assert_eq!(l.rename_note(false, 99, "x"), Err(LedgerError::NoSuchNote));

        let first = l.notes(false)[1].clone();
        l.move_note(false, 1, 4).unwrap();
        assert_eq!(l.notes(false)[4], first);
        assert_eq!(l.move_note(false, 0, 99), Err(LedgerError::NoSuchNote));

        let n = l.notes(false).len();
        l.remove_note(false, 0).unwrap();
        assert_eq!(l.notes(false).len(), n - 1);
        assert_eq!(l.remove_note(false, 99), Err(LedgerError::NoSuchNote));
        // income list is independent
        assert_eq!(l.notes(true).len(), 2);

        // long names are cut
        l.add_note(true, &"y".repeat(100)).unwrap();
        assert_eq!(l.notes(true).last().unwrap().chars().count(), MAX_NOTE_OPTION_LEN);
        // list cap
        let mut m = Ledger::new();
        for i in 0..(MAX_NOTE_OPTIONS - 2) {
            m.add_note(true, &format!("n{i}")).unwrap();
        }
        assert_eq!(m.add_note(true, "one too many"), Err(LedgerError::TooManyNotes));
    }

    #[test]
    fn old_data_without_new_fields_still_loads_with_defaults() {
        let l = Ledger::new();
        let mut v: serde_json::Value = serde_json::to_value(&l).unwrap();
        let st = v["settings"].as_object_mut().unwrap();
        for k in ["wrap_accounts", "wrap_notes", "wrap_amounts", "notes_income", "notes_expense"] {
            st.remove(k);
        }
        v.as_object_mut().unwrap().remove("milestones");
        v.as_object_mut().unwrap().remove("next_milestone");
        let back: Ledger = serde_json::from_value(v).unwrap();
        assert!(back.settings.wrap_accounts && back.settings.wrap_notes && back.settings.wrap_amounts, "default is downwards");
        assert_eq!(back.notes(false).len(), 6);
        assert!(back.milestones.is_empty());
    }

    #[test]
    fn links_are_normalised_and_dangerous_ones_refused() {
        assert_eq!(normalize_link(""), Ok(String::new()));
        assert_eq!(normalize_link("  "), Ok(String::new()));
        assert_eq!(normalize_link("tokopedia.com/p/1?x=2"), Ok("https://tokopedia.com/p/1?x=2".into()));
        assert_eq!(normalize_link("HTTP://shop.example.co.id/item#a"), Ok("HTTP://shop.example.co.id/item#a".into()));
        assert_eq!(normalize_link("https://a.io:8080/x"), Ok("https://a.io:8080/x".into()));
        for bad in [
            "javascript:alert(1)",
            "file:///etc/passwd",
            "intent://x#Intent;scheme=a;end",
            "ftp://x.com",
            "https://evil.com@good.com",
            "https://nodot/x",
            "https://-bad.com",
            "https://a.com:99999x",
            "a b.com",
            "https://exa mple.com",
            "https://.com",
            "data:text/html;base64,AAAA",
        ] {
            assert_eq!(normalize_link(bad), Err(LedgerError::InvalidLink), "{bad}");
        }
        assert_eq!(normalize_link(&format!("https://a.com/{}", "x".repeat(600))), Err(LedgerError::InvalidLink));
    }

    #[test]
    fn milestones_add_edit_remove() {
        let png = [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 0, 0].to_vec();
        let mut l = Ledger::new();
        let a = l.add_milestone("New phone", "shop.example.com/phone", Some(png.clone())).unwrap();
        let b = l.add_milestone("Shoes", "", None).unwrap();
        assert_eq!(l.milestones[0].id, b, "newest first");
        assert_eq!(l.milestones[1].link, "https://shop.example.com/phone");
        assert_eq!(l.add_milestone("  ", "", None), Err(LedgerError::InvalidName));
        assert_eq!(l.add_milestone("x", "javascript:1", None), Err(LedgerError::InvalidLink));
        assert_eq!(l.add_milestone("x", "", Some(b"GIF89a".to_vec())), Err(LedgerError::InvalidImage));
        assert_eq!(l.milestones.len(), 2);

        l.edit_milestone(a, "Phone 2", "", ImageEdit::Remove).unwrap();
        let m = l.milestones.iter().find(|m| m.id == a).unwrap();
        assert_eq!((m.title.as_str(), m.link.as_str(), m.image.is_none()), ("Phone 2", "", true));
        l.edit_milestone(a, "Phone 2", "a.com", ImageEdit::Set(png.clone())).unwrap();
        l.edit_milestone(a, "Phone 3", "a.com", ImageEdit::Keep).unwrap();
        let m = l.milestones.iter().find(|m| m.id == a).unwrap();
        assert!(m.image.is_some() && m.title == "Phone 3");
        // a failed edit changes nothing
        assert_eq!(l.edit_milestone(a, "ok", "bad link", ImageEdit::Remove), Err(LedgerError::InvalidLink));
        assert!(l.milestones.iter().find(|m| m.id == a).unwrap().image.is_some());
        assert_eq!(l.edit_milestone(999, "x", "", ImageEdit::Keep), Err(LedgerError::NoSuchMilestone));

        assert!(l.remove_milestone(a));
        assert!(!l.remove_milestone(a));
        assert_eq!(l.milestones.len(), 1);
        for i in 0..MAX_MILESTONES {
            let _ = l.add_milestone(&format!("m{i}"), "", None);
        }
        assert_eq!(l.add_milestone("over", "", None), Err(LedgerError::TooManyMilestones));
    }
}
