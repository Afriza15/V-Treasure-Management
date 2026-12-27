//! Data exchange with the Android home-screen widget.
//!
//! * `snapshot_json`: what the widget may display (balances, quick amounts). The Kotlin side
//!   keeps it in Keystore-backed EncryptedSharedPreferences, never in plain files.
//! * `apply_pending`: quick income/expense entries typed in the widget are queued by Kotlin
//!   as JSON and imported here the next time the app is unlocked. Every field is re-validated,
//!   because the queue is an input boundary.

use crate::date::Date;
use crate::ledger::{AccountKind, Ledger};
use serde::Deserialize;
use serde_json::json;

const MAX_PENDING_BYTES: usize = 64 * 1024;
const MAX_PENDING_ITEMS: usize = 200;

fn notes_labels(l: &Ledger, income: bool) -> Vec<String> {
    l.notes(income).iter().map(|n| crate::ledger::note_label(l.settings.lang, n)).collect()
}

pub fn snapshot_json(l: &Ledger) -> String {
    let accounts: Vec<_> = l
        .accounts
        .iter()
        .map(|a| {
            json!({
                "id": a.id,
                "name": a.name,
                "kind": if a.kind == AccountKind::Cash { "cash" } else { "ewallet" },
                "balance": a.balance,
            })
        })
        .collect();
    json!({
        "total": l.total(),
        "accounts": accounts,
        "presets": l.settings.presets,
        "lang": if l.settings.lang == crate::ledger::Lang::Id { "id" } else { "en" },
        "accent": l.settings.accent_rgb & 0xFF_FFFF,
        "default_income": l.default_account(true).unwrap_or(0),
        "default_expense": l.default_account(false).unwrap_or(0),
        // the user's own note choices, already in the app language
        "notes_income": notes_labels(l, true),
        "notes_expense": notes_labels(l, false),
    })
    .to_string()
}

#[derive(Deserialize)]
struct Pending {
    kind: String,
    account: u32,
    amount: i64,
    date: String,
    #[serde(default)]
    note: String,
}

#[derive(Debug, PartialEq, Eq, Default)]
pub struct ApplyReport {
    pub applied: usize,
    pub rejected: usize,
}

/// Import queued widget entries. Invalid items are counted and skipped, never trusted.
pub fn apply_pending(l: &mut Ledger, json_text: &str) -> ApplyReport {
    let mut rep = ApplyReport::default();
    if json_text.len() > MAX_PENDING_BYTES {
        rep.rejected = 1;
        return rep;
    }
    let items: Vec<Pending> = match serde_json::from_str(json_text) {
        Ok(v) => v,
        Err(_) => {
            rep.rejected = 1;
            return rep;
        }
    };
    for p in items.into_iter().take(MAX_PENDING_ITEMS) {
        let ok = match (Date::parse(&p.date), p.kind.as_str()) {
            (Some(d), "income") => l.add_income(p.account, p.amount, d, &p.note).is_ok(),
            (Some(d), "expense") => l.add_expense(p.account, p.amount, d, &p.note).is_ok(),
            _ => false,
        };
        if ok {
            rep.applied += 1;
        } else {
            rep.rejected += 1;
        }
    }
    rep
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ledger() -> (Ledger, u32) {
        let mut l = Ledger::new();
        let c = l.add_account("Cash", AccountKind::Cash, 100_000, None).unwrap();
        (l, c)
    }

    #[test]
    fn snapshot_has_total_and_accounts() {
        let (l, _) = ledger();
        let v: serde_json::Value = serde_json::from_str(&snapshot_json(&l)).unwrap();
        assert_eq!(v["total"], 100_000);
        assert_eq!(v["accounts"][0]["name"], "Cash");
        assert_eq!(v["presets"][0], 5_000);
        assert_eq!(v["lang"], "en");
    }

    #[test]
    fn pending_applied_and_bad_items_rejected() {
        let (mut l, c) = ledger();
        let text = format!(
            r#"[
              {{"kind":"income","account":{c},"amount":5000,"date":"2026-12-15","note":"widget"}},
              {{"kind":"expense","account":{c},"amount":1000,"date":"2026-12-15"}},
              {{"kind":"expense","account":{c},"amount":99999999,"date":"2026-12-15"}},
              {{"kind":"hack","account":{c},"amount":1,"date":"2026-12-15"}},
              {{"kind":"income","account":999,"amount":1,"date":"2026-12-15"}},
              {{"kind":"income","account":{c},"amount":1,"date":"2026-99-99"}}
            ]"#
        );
        let rep = apply_pending(&mut l, &text);
        assert_eq!(rep, ApplyReport { applied: 2, rejected: 4 });
        assert_eq!(l.total(), 104_000);
    }

    #[test]
    fn malformed_and_oversized_input_is_safe() {
        let (mut l, _) = ledger();
        assert_eq!(apply_pending(&mut l, "not json").rejected, 1);
        let big = format!("[{}]", " ".repeat(MAX_PENDING_BYTES + 1));
        assert_eq!(apply_pending(&mut l, &big).rejected, 1);
        assert_eq!(l.total(), 100_000);
    }
}
