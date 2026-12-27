//! History recap: totals for chosen months or a whole year, built from the ledger.
//! Transfers (between accounts or to/from savings) are neutral and never counted.

use crate::date::Date;
use crate::i18n::t;
use crate::ledger::{Lang, Ledger, TxKind};
use std::collections::BTreeMap;

/// Upper bound on selected months, so a request can never explode.
pub const MAX_MONTHS: usize = 240;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Scope {
    /// Any set of (year, month) pairs, e.g. July, or July + August + December.
    Months(Vec<(i32, u8)>),
    /// A whole calendar year.
    Year(i32),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MonthRow {
    pub y: i32,
    pub m: u8,
    pub income: i64,
    pub expense: i64,
    pub count: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NoteRow {
    pub label: String,
    pub amount: i64,
    pub count: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TxRow {
    pub date: Date,
    pub income: bool,
    pub account: String,
    pub note: String,
    pub amount: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Recap {
    pub scope: Scope,
    pub income: i64,
    pub expense: i64,
    /// One row per selected month (all 12 for a year), oldest first.
    pub months: Vec<MonthRow>,
    /// Totals per note text, biggest first. Empty notes are grouped under an empty label.
    pub income_notes: Vec<NoteRow>,
    pub expense_notes: Vec<NoteRow>,
    /// Oldest first.
    pub txs: Vec<TxRow>,
}

impl Recap {
    pub fn net(&self) -> i64 {
        self.income - self.expense
    }

    pub fn count(&self) -> usize {
        self.txs.len()
    }

    /// "Jul 2026", "Jul - Sep 2026", "Jan 2026, Mar 2026, Dec 2026" or "Year 2026".
    pub fn period_label(&self, lang: Lang) -> String {
        let months: Vec<&str> = t(lang, "months").split(',').collect();
        let name = |m: u8| months.get(m as usize - 1).copied().unwrap_or("?");
        match &self.scope {
            Scope::Year(y) => format!("{} {y}", t(lang, "year")),
            Scope::Months(list) => {
                let list = normalized(list);
                match list.as_slice() {
                    [] => String::new(),
                    [(y, m)] => format!("{} {y}", name(*m)),
                    _ => {
                        let contiguous = list.windows(2).all(|w| next_month(w[0]) == w[1]);
                        let (a, b) = (list[0], list[list.len() - 1]);
                        if contiguous && a.0 == b.0 {
                            format!("{} - {} {}", name(a.1), name(b.1), a.0)
                        } else if contiguous {
                            format!("{} {} - {} {}", name(a.1), a.0, name(b.1), b.0)
                        } else if list.len() <= 4 {
                            list.iter().map(|(y, m)| format!("{} {y}", name(*m))).collect::<Vec<_>>().join(", ")
                        } else {
                            format!("{} {} - {} {} ({})", name(a.1), a.0, name(b.1), b.0, list.len())
                        }
                    }
                }
            }
        }
    }

    /// A safe file name stem: letters, digits and dashes only.
    pub fn file_stem(&self) -> String {
        match &self.scope {
            Scope::Year(y) => format!("VTM-Recap-{y}"),
            Scope::Months(list) => {
                let list = normalized(list);
                match list.as_slice() {
                    [] => "VTM-Recap".to_string(),
                    [(y, m)] => format!("VTM-Recap-{y}-{m:02}"),
                    _ => {
                        let (a, b) = (list[0], list[list.len() - 1]);
                        format!("VTM-Recap-{}-{:02}-to-{}-{:02}", a.0, a.1, b.0, b.1)
                    }
                }
            }
        }
    }
}

fn next_month((y, m): (i32, u8)) -> (i32, u8) {
    if m >= 12 {
        (y + 1, 1)
    } else {
        (y, m + 1)
    }
}

/// Sorted, unique, valid months only, at most `MAX_MONTHS`.
fn normalized(list: &[(i32, u8)]) -> Vec<(i32, u8)> {
    let mut v: Vec<(i32, u8)> = list.iter().copied().filter(|(y, m)| (1..=12).contains(m) && (1900..=9999).contains(y)).collect();
    v.sort_unstable();
    v.dedup();
    v.truncate(MAX_MONTHS);
    v
}

fn group(map: BTreeMap<String, (i64, usize)>) -> Vec<NoteRow> {
    let mut rows: Vec<NoteRow> = map.into_iter().map(|(label, (amount, count))| NoteRow { label, amount, count }).collect();
    rows.sort_by(|a, b| b.amount.cmp(&a.amount).then_with(|| a.label.cmp(&b.label)));
    rows
}

impl Ledger {
    pub fn recap(&self, scope: &Scope) -> Recap {
        let months: Vec<(i32, u8)> = match scope {
            Scope::Year(y) => (1..=12).map(|m| (*y, m)).collect(),
            Scope::Months(list) => normalized(list),
        };
        let mut rows: Vec<MonthRow> = months.iter().map(|&(y, m)| MonthRow { y, m, income: 0, expense: 0, count: 0 }).collect();
        let mut inc_notes: BTreeMap<String, (i64, usize)> = BTreeMap::new();
        let mut exp_notes: BTreeMap<String, (i64, usize)> = BTreeMap::new();
        let mut txs = Vec::new();
        let (mut income, mut expense) = (0i64, 0i64);

        let mut picked: Vec<&crate::ledger::Tx> = self.txs.iter().filter(|t| matches!(t.kind, TxKind::Income | TxKind::Expense)).collect();
        picked.sort_by_key(|t| (t.date, t.id));
        for tx in picked {
            let Ok(idx) = months.binary_search(&(tx.date.y, tx.date.m)) else { continue };
            let is_income = tx.kind == TxKind::Income;
            let row = &mut rows[idx];
            row.count += 1;
            let map = if is_income {
                row.income += tx.amount;
                income += tx.amount;
                &mut inc_notes
            } else {
                row.expense += tx.amount;
                expense += tx.amount;
                &mut exp_notes
            };
            let e = map.entry(tx.note.clone()).or_insert((0, 0));
            e.0 += tx.amount;
            e.1 += 1;
            txs.push(TxRow {
                date: tx.date,
                income: is_income,
                account: self.account(tx.account).map(|a| a.name.clone()).unwrap_or_default(),
                note: tx.note.clone(),
                amount: tx.amount,
            });
        }
        Recap { scope: scope.clone(), income, expense, months: rows, income_notes: group(inc_notes), expense_notes: group(exp_notes), txs }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ledger::AccountKind;

    fn d(y: i32, m: u8, dd: u8) -> Date {
        Date::new(y, m, dd).unwrap()
    }

    fn sample() -> Ledger {
        let mut l = Ledger::new();
        let c = l.add_account("Cash", AccountKind::Cash, 1_000_000, None).unwrap();
        let g = l.add_account("GoPay", AccountKind::Ewallet, 500_000, None).unwrap();
        l.add_income(c, 300_000, d(2026, 7, 1), "Salary").unwrap();
        l.add_expense(c, 50_000, d(2026, 7, 5), "Food/Drink").unwrap();
        l.add_expense(g, 20_000, d(2026, 7, 6), "Food/Drink").unwrap();
        l.add_income(g, 10_000, d(2026, 8, 2), "").unwrap();
        l.add_expense(g, 70_000, d(2026, 9, 9), "Shopping").unwrap();
        l.add_expense(g, 5_000, d(2025, 12, 31), "Old").unwrap();
        l.transfer(c, g, 100_000, d(2026, 7, 7)).unwrap();
        let pot = l.add_pot("Trip", 0).unwrap();
        l.transfer_savings(c, pot, 40_000, d(2026, 7, 8), true).unwrap();
        l
    }

    #[test]
    fn one_month() {
        let r = sample().recap(&Scope::Months(vec![(2026, 7)]));
        assert_eq!((r.income, r.expense, r.net()), (300_000, 70_000, 230_000));
        assert_eq!(r.count(), 3, "transfers and savings moves are not counted");
        assert_eq!(r.months.len(), 1);
        assert_eq!(r.expense_notes[0], NoteRow { label: "Food/Drink".into(), amount: 70_000, count: 2 });
        assert_eq!(r.txs[0].date, d(2026, 7, 1), "oldest first");
        assert_eq!(r.txs[1].account, "Cash");
        assert_eq!(r.period_label(Lang::En), "Jul 2026");
        assert_eq!(r.file_stem(), "VTM-Recap-2026-07");
    }

    #[test]
    fn several_months_including_empty_ones() {
        let r = sample().recap(&Scope::Months(vec![(2026, 9), (2026, 7), (2026, 7), (2026, 10)]));
        assert_eq!(r.months.iter().map(|m| (m.m, m.count)).collect::<Vec<_>>(), vec![(7, 3), (9, 1), (10, 0)]);
        assert_eq!((r.income, r.expense), (300_000, 140_000));
        assert_eq!(r.period_label(Lang::En), "Jul 2026, Sep 2026, Oct 2026");
        assert_eq!(r.file_stem(), "VTM-Recap-2026-07-to-2026-10");
    }

    #[test]
    fn contiguous_and_cross_year_labels() {
        let l = sample();
        assert_eq!(l.recap(&Scope::Months(vec![(2026, 7), (2026, 8), (2026, 9)])).period_label(Lang::Id), "Jul - Sep 2026");
        assert_eq!(l.recap(&Scope::Months(vec![(2025, 12), (2026, 1)])).period_label(Lang::En), "Dec 2025 - Jan 2026");
        let r = l.recap(&Scope::Months(vec![(2025, 12), (2026, 7)]));
        assert_eq!((r.income, r.expense), (300_000, 75_000), "months from different years combine");
        assert_eq!(l.recap(&Scope::Months(vec![(2026, 1), (2026, 3), (2026, 5), (2026, 7), (2026, 9)])).period_label(Lang::En), "Jan 2026 - Sep 2026 (5)");
    }

    #[test]
    fn whole_year_has_twelve_rows() {
        let r = sample().recap(&Scope::Year(2026));
        assert_eq!(r.months.len(), 12);
        assert_eq!((r.income, r.expense), (310_000, 140_000));
        assert_eq!(r.months[7].income, 10_000);
        assert_eq!(r.period_label(Lang::En), "Year 2026");
        assert_eq!(r.period_label(Lang::Id), "Tahun 2026");
        assert_eq!(r.file_stem(), "VTM-Recap-2026");
        // totals always equal the sum of the month rows
        assert_eq!(r.months.iter().map(|m| m.income).sum::<i64>(), r.income);
        assert_eq!(r.months.iter().map(|m| m.expense).sum::<i64>(), r.expense);
    }

    #[test]
    fn invalid_months_are_ignored_and_empty_is_safe() {
        let l = sample();
        let r = l.recap(&Scope::Months(vec![(2026, 0), (2026, 13), (0, 5)]));
        assert_eq!((r.income, r.expense, r.count()), (0, 0, 0));
        assert_eq!(r.period_label(Lang::En), "");
        assert_eq!(r.file_stem(), "VTM-Recap");
        let huge: Vec<(i32, u8)> = (0..5000).map(|i| (1900 + i / 12, (i % 12) as u8 + 1)).collect();
        assert_eq!(l.recap(&Scope::Months(huge)).months.len(), MAX_MONTHS);
    }
}
