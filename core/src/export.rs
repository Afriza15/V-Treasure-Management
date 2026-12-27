//! Turns a [`Recap`] into a downloadable file: CSV (for spreadsheets) or PDF (for reading and sharing).
//! No external crates: the PDF is a small, text-only document written by hand (A4, built-in Helvetica).

use crate::date::Date;
use crate::i18n::t;
use crate::ledger::Lang;
use crate::money::format_rp;
use crate::recap::Recap;

const MAX_PDF_TX_ROWS: usize = 3000;

fn signed_rp(v: i64) -> String {
    if v < 0 {
        format!("-{}", format_rp(-v))
    } else {
        format_rp(v)
    }
}

// ------------------------------------------------------------------ CSV

/// A text cell: quoted when needed, and neutralised when a spreadsheet could read it as a formula.
fn csv_text(s: &str, sep: char) -> String {
    let mut v: String = s.chars().filter(|c| !matches!(c, '\r' | '\n' | '\t')).collect();
    if v.starts_with(['=', '+', '-', '@']) {
        v.insert(0, '\'');
    }
    if v.contains(sep) || v.contains('"') {
        format!("\"{}\"", v.replace('"', "\"\""))
    } else {
        v
    }
}

/// UTF-8 CSV with a byte-order mark so Excel shows accents correctly. Indonesian spreadsheets
/// expect `;` as the separator, English ones `,`. Amounts are plain integers (expenses negative).
pub fn csv(r: &Recap, lang: Lang, generated: Date) -> Vec<u8> {
    let sep = if lang == Lang::Id { ';' } else { ',' };
    let mut out = String::from("\u{feff}");
    let mut line = |cells: &[String]| {
        out.push_str(&cells.join(&sep.to_string()));
        out.push_str("\r\n");
    };
    let tx = |k: &str| csv_text(t(lang, k), sep);
    line(&["VTM".into(), csv_text(&r.period_label(lang), sep)]);
    line(&[tx("generated"), generated.to_string()]);
    line(&[]);
    line(&[tx("income"), r.income.to_string()]);
    line(&[tx("expense"), r.expense.to_string()]);
    line(&[tx("net"), r.net().to_string()]);
    line(&[]);
    let months: Vec<&str> = t(lang, "months").split(',').collect();
    line(&[tx("by_month"), tx("income"), tx("expense"), tx("net")]);
    for m in &r.months {
        let name = months.get(m.m as usize - 1).copied().unwrap_or("?");
        line(&[format!("{name} {}", m.y), m.income.to_string(), m.expense.to_string(), (m.income - m.expense).to_string()]);
    }
    line(&[]);
    line(&[tx("date"), tx("kind"), tx("account"), tx("note"), tx("amount")]);
    for x in &r.txs {
        let kind = if x.income { tx("income") } else { tx("expense") };
        let amount = if x.income { x.amount } else { -x.amount };
        line(&[x.date.to_string(), kind, csv_text(&x.account, sep), csv_text(&x.note, sep), amount.to_string()]);
    }
    out.into_bytes()
}

// ------------------------------------------------------------------ PDF

const W: f32 = 595.0;
const H: f32 = 842.0;
const M: f32 = 42.0;

type Rgb = (f32, f32, f32);
const INK: Rgb = (0.08, 0.08, 0.10);
const MUTED: Rgb = (0.45, 0.45, 0.50);
const GREEN: Rgb = (0.05, 0.60, 0.28);
const RED: Rgb = (0.88, 0.18, 0.16);
const CARD: Rgb = (0.95, 0.95, 0.97);
const BAND: Rgb = (0.07, 0.07, 0.09);
const ACCENT: Rgb = (0.85, 0.97, 0.36);

/// Helvetica glyph widths for ASCII 32..=126 (1000 units per em).
const WIDTHS: [u16; 95] = [
    278, 278, 355, 556, 556, 889, 667, 191, 333, 333, 389, 584, 278, 333, 278, 278, 556, 556, 556, 556, 556, 556, 556, 556, 556, 556, 278, 278,
    584, 584, 584, 556, 1015, 667, 667, 722, 722, 667, 611, 778, 722, 278, 500, 667, 556, 833, 722, 778, 667, 778, 722, 667, 611, 722, 667,
    944, 667, 667, 611, 278, 278, 278, 469, 556, 333, 556, 556, 500, 556, 556, 278, 556, 556, 222, 222, 500, 222, 833, 556, 556, 556, 556,
    333, 500, 278, 556, 500, 722, 500, 500, 500, 334, 260, 334, 584,
];

fn text_width(s: &str, size: f32, bold: bool) -> f32 {
    // bold Helvetica keeps the digit and punctuation widths; only the letters get wider
    let units: f32 = s
        .chars()
        .map(|c| {
            let w = if (' '..='~').contains(&c) { WIDTHS[c as usize - 32] as f32 } else { 556.0 };
            if bold && c.is_alphabetic() { w * 1.07 } else { w }
        })
        .sum();
    units * size / 1000.0
}

/// Shorten `s` with "..." so it fits in `max` points.
fn fit(s: &str, size: f32, bold: bool, max: f32) -> String {
    if text_width(s, size, bold) <= max {
        return s.to_string();
    }
    let mut out = String::new();
    for c in s.chars() {
        let probe = format!("{out}{c}...");
        if text_width(&probe, size, bold) > max {
            break;
        }
        out.push(c);
    }
    out.push_str("...");
    out
}

/// Characters the built-in font can show (Latin-1 range); everything else becomes '?'.
fn pdf_bytes(s: &str) -> Vec<u8> {
    let mut out = Vec::with_capacity(s.len() + 2);
    for c in s.chars() {
        let b = match c as u32 {
            0x20..=0x7E | 0xA0..=0xFF => c as u32 as u8,
            0x00..=0x1F | 0x7F => b' ',
            _ => b'?',
        };
        if matches!(b, b'\\' | b'(' | b')') {
            out.push(b'\\');
        }
        out.push(b);
    }
    out
}

struct Doc {
    pages: Vec<Vec<u8>>,
    y: f32,
}

impl Doc {
    fn new() -> Self {
        Doc { pages: vec![Vec::new()], y: M }
    }

    fn ops(&mut self) -> &mut Vec<u8> {
        self.pages.last_mut().unwrap()
    }

    fn color(c: Rgb) -> String {
        format!("{:.3} {:.3} {:.3}", c.0, c.1, c.2)
    }

    fn rect(&mut self, x: f32, top: f32, w: f32, h: f32, c: Rgb) {
        let s = format!("{} rg {:.2} {:.2} {:.2} {:.2} re f\n", Self::color(c), x, H - top - h, w, h);
        self.ops().extend_from_slice(s.as_bytes());
    }

    fn hline(&mut self, x1: f32, x2: f32, top: f32, c: Rgb) {
        let s = format!("{} RG 0.6 w {:.2} {:.2} m {:.2} {:.2} l S\n", Self::color(c), x1, H - top, x2, H - top);
        self.ops().extend_from_slice(s.as_bytes());
    }

    /// `base` is the baseline (distance from the top of the page).
    fn text(&mut self, x: f32, base: f32, size: f32, bold: bool, c: Rgb, s: &str) {
        let head = format!("BT /{} {:.1} Tf {} rg {:.2} {:.2} Td (", if bold { "F2" } else { "F1" }, size, Self::color(c), x, H - base);
        let ops = self.ops();
        ops.extend_from_slice(head.as_bytes());
        ops.extend_from_slice(&pdf_bytes(s));
        ops.extend_from_slice(b") Tj ET\n");
    }

    fn text_right(&mut self, x_right: f32, base: f32, size: f32, bold: bool, c: Rgb, s: &str) {
        let x = x_right - text_width(s, size, bold);
        self.text(x, base, size, bold, c, s);
    }

    fn new_page(&mut self) {
        self.pages.push(Vec::new());
        self.y = M;
    }

    /// Start a new page unless `h` points still fit on this one.
    fn ensure(&mut self, h: f32) -> bool {
        if self.y + h > H - M - 14.0 {
            self.new_page();
            true
        } else {
            false
        }
    }

    fn heading(&mut self, s: &str) {
        self.ensure(60.0);
        self.text(M, self.y + 10.0, 12.0, true, INK, s);
        self.hline(M, W - M, self.y + 16.0, (0.85, 0.85, 0.88));
        self.y += 28.0;
    }

    fn finish(self, title: &str, footer: &dyn Fn(usize, usize) -> String) -> Vec<u8> {
        let mut doc = self;
        let n = doc.pages.len();
        for i in 0..n {
            let label = footer(i + 1, n);
            let x = (W - text_width(&label, 8.0, false)) / 2.0;
            doc.pages[i].extend_from_slice(format!("BT /F1 8.0 Tf {} rg {:.2} {:.2} Td (", Self::color(MUTED), x, 22.0).as_bytes());
            doc.pages[i].extend_from_slice(&pdf_bytes(&label));
            doc.pages[i].extend_from_slice(b") Tj ET\n");
        }

        let mut out: Vec<u8> = b"%PDF-1.4\n%\xE2\xE3\xCF\xD3\n".to_vec();
        let mut offsets: Vec<usize> = Vec::new();
        let total_objs = 4 + 2 * n;
        let mut obj = |out: &mut Vec<u8>, body: &[u8]| {
            offsets.push(out.len());
            let id = offsets.len();
            out.extend_from_slice(format!("{id} 0 obj\n").as_bytes());
            out.extend_from_slice(body);
            out.extend_from_slice(b"\nendobj\n");
        };
        obj(&mut out, b"<< /Type /Catalog /Pages 2 0 R >>");
        let kids: Vec<String> = (0..n).map(|i| format!("{} 0 R", 5 + 2 * i)).collect();
        obj(&mut out, format!("<< /Type /Pages /Kids [{}] /Count {n} >>", kids.join(" ")).as_bytes());
        obj(&mut out, b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>");
        obj(&mut out, b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica-Bold /Encoding /WinAnsiEncoding >>");
        for i in 0..n {
            let content_id = 6 + 2 * i;
            obj(
                &mut out,
                format!(
                    "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {W} {H}] /Resources << /Font << /F1 3 0 R /F2 4 0 R >> >> /Contents {content_id} 0 R >>"
                )
                .as_bytes(),
            );
            let mut body = format!("<< /Length {} >>\nstream\n", doc.pages[i].len()).into_bytes();
            body.extend_from_slice(&doc.pages[i]);
            body.extend_from_slice(b"endstream");
            obj(&mut out, &body);
        }
        // document info (title only)
        let mut info = b"<< /Producer (VTM) /Title (".to_vec();
        info.extend_from_slice(&pdf_bytes(title));
        info.extend_from_slice(b") >>");
        obj(&mut out, &info);

        let xref = out.len();
        out.extend_from_slice(format!("xref\n0 {}\n0000000000 65535 f \n", total_objs + 2).as_bytes());
        for o in &offsets {
            out.extend_from_slice(format!("{o:010} 00000 n \n").as_bytes());
        }
        out.extend_from_slice(
            format!("trailer\n<< /Size {} /Root 1 0 R /Info {} 0 R >>\nstartxref\n{xref}\n%%EOF\n", total_objs + 2, total_objs + 1).as_bytes(),
        );
        out
    }
}

/// A4 PDF: summary cards, month table, per-note totals and the list of entries.
pub fn pdf(r: &Recap, lang: Lang, generated: Date) -> Vec<u8> {
    let tx = |k: &str| t(lang, k);
    let period = r.period_label(lang);
    let mut d = Doc::new();

    // ---- header band
    d.rect(0.0, 0.0, W, 82.0, BAND);
    d.rect(M, 26.0, 26.0, 26.0, ACCENT);
    d.text(M + 7.5, 45.0, 16.0, true, BAND, "V");
    d.text(M + 38.0, 44.0, 18.0, true, (1.0, 1.0, 1.0), &format!("VTM - {}", tx("recap_title")));
    d.text(M, 70.0, 11.0, false, (0.80, 0.80, 0.85), &period);
    d.text_right(W - M, 70.0, 9.0, false, (0.70, 0.70, 0.76), &format!("{}: {}", tx("generated"), generated));
    d.y = 104.0;

    // ---- summary cards
    let cw = (W - 2.0 * M - 20.0) / 3.0;
    let net_color = if r.net() >= 0 { GREEN } else { RED };
    for (i, (label, value, color)) in [(tx("income"), format_rp(r.income), GREEN), (tx("expense"), format_rp(r.expense), RED), (tx("net"), signed_rp(r.net()), net_color)]
        .into_iter()
        .enumerate()
    {
        let x = M + i as f32 * (cw + 10.0);
        d.rect(x, d.y, cw, 54.0, CARD);
        d.text(x + 12.0, d.y + 20.0, 9.5, false, MUTED, label);
        d.text(x + 12.0, d.y + 40.0, 14.0, true, color, &fit(&value, 14.0, true, cw - 24.0));
    }
    d.y += 70.0;
    d.text(M, d.y, 9.0, false, MUTED, &format!("{} {}  -  {}", r.count(), tx("entries"), tx("recap_excluded")));
    d.y += 24.0;

    // ---- by month
    if r.months.len() > 1 {
        d.heading(tx("by_month"));
        let months: Vec<&str> = tx("months").split(',').collect();
        let head = |d: &mut Doc| {
            d.text(M, d.y + 10.0, 9.0, true, MUTED, tx("month"));
            d.text_right(M + 290.0, d.y + 10.0, 9.0, true, MUTED, tx("income"));
            d.text_right(M + 400.0, d.y + 10.0, 9.0, true, MUTED, tx("expense"));
            d.text_right(W - M, d.y + 10.0, 9.0, true, MUTED, tx("net"));
            d.y += 18.0;
        };
        head(&mut d);
        for (i, m) in r.months.iter().enumerate() {
            if d.ensure(18.0) {
                head(&mut d);
            }
            if i % 2 == 1 {
                d.rect(M - 4.0, d.y - 2.0, W - 2.0 * M + 8.0, 16.0, (0.975, 0.975, 0.985));
            }
            let name = months.get(m.m as usize - 1).copied().unwrap_or("?");
            let net = m.income - m.expense;
            d.text(M, d.y + 9.0, 9.5, false, INK, &format!("{name} {}", m.y));
            d.text_right(M + 290.0, d.y + 9.0, 9.5, false, if m.income > 0 { GREEN } else { MUTED }, &format_rp(m.income));
            d.text_right(M + 400.0, d.y + 9.0, 9.5, false, if m.expense > 0 { RED } else { MUTED }, &format_rp(m.expense));
            d.text_right(W - M, d.y + 9.0, 9.5, false, if net >= 0 { GREEN } else { RED }, &signed_rp(net));
            d.y += 16.0;
        }
        d.ensure(24.0);
        d.hline(M, W - M, d.y + 1.0, (0.7, 0.7, 0.75));
        d.text(M, d.y + 13.0, 9.5, true, INK, tx("total"));
        d.text_right(M + 290.0, d.y + 13.0, 9.5, true, GREEN, &format_rp(r.income));
        d.text_right(M + 400.0, d.y + 13.0, 9.5, true, RED, &format_rp(r.expense));
        d.text_right(W - M, d.y + 13.0, 9.5, true, net_color, &signed_rp(r.net()));
        d.y += 36.0;
    }

    // ---- per note
    let notes = |d: &mut Doc, title: &str, rows: &[crate::recap::NoteRow], color: Rgb| {
        if rows.is_empty() {
            return;
        }
        d.heading(title);
        const SHOWN: usize = 10;
        let label = |s: &str| if s.is_empty() { tx("no_note").to_string() } else { s.to_string() };
        for row in rows.iter().take(SHOWN) {
            d.ensure(18.0);
            d.text(M, d.y + 9.0, 9.5, false, INK, &fit(&label(&row.label), 9.5, false, 300.0));
            d.text_right(M + 350.0, d.y + 9.0, 9.0, false, MUTED, &format!("{}x", row.count));
            d.text_right(W - M, d.y + 9.0, 9.5, true, color, &format_rp(row.amount));
            d.y += 16.0;
        }
        if rows.len() > SHOWN {
            d.ensure(18.0);
            let rest = &rows[SHOWN..];
            d.text(M, d.y + 9.0, 9.5, false, MUTED, &format!("{} ({})", tx("cat_other"), rest.len()));
            d.text_right(M + 350.0, d.y + 9.0, 9.0, false, MUTED, &format!("{}x", rest.iter().map(|r| r.count).sum::<usize>()));
            d.text_right(W - M, d.y + 9.0, 9.5, true, color, &format_rp(rest.iter().map(|r| r.amount).sum()));
            d.y += 16.0;
        }
        d.y += 14.0;
    };
    notes(&mut d, tx("income_by_note"), &r.income_notes, GREEN);
    notes(&mut d, tx("expense_by_note"), &r.expense_notes, RED);

    // ---- entries
    if !r.txs.is_empty() {
        d.heading(tx("transactions"));
        let head = |d: &mut Doc| {
            d.text(M, d.y + 10.0, 9.0, true, MUTED, tx("date"));
            d.text(M + 66.0, d.y + 10.0, 9.0, true, MUTED, tx("account"));
            d.text(M + 170.0, d.y + 10.0, 9.0, true, MUTED, tx("note"));
            d.text_right(W - M, d.y + 10.0, 9.0, true, MUTED, tx("amount"));
            d.y += 18.0;
        };
        head(&mut d);
        for (i, x) in r.txs.iter().take(MAX_PDF_TX_ROWS).enumerate() {
            if d.ensure(16.0) {
                head(&mut d);
            }
            if i % 2 == 1 {
                d.rect(M - 4.0, d.y - 2.0, W - 2.0 * M + 8.0, 14.0, (0.975, 0.975, 0.985));
            }
            d.text(M, d.y + 8.0, 8.5, false, INK, &x.date.to_string());
            d.text(M + 66.0, d.y + 8.0, 8.5, false, INK, &fit(&x.account, 8.5, false, 98.0));
            let note = if x.note.is_empty() { "-" } else { &x.note };
            d.text(M + 170.0, d.y + 8.0, 8.5, false, INK, &fit(note, 8.5, false, 220.0));
            let (sign, color) = if x.income { ("+", GREEN) } else { ("-", RED) };
            d.text_right(W - M, d.y + 8.0, 8.5, true, color, &format!("{sign}{}", format_rp(x.amount)));
            d.y += 14.0;
        }
        if r.txs.len() > MAX_PDF_TX_ROWS {
            d.ensure(20.0);
            d.text(M, d.y + 12.0, 9.0, false, MUTED, &format!("+{} {}", r.txs.len() - MAX_PDF_TX_ROWS, tx("recap_more")));
        }
    }

    let title = format!("VTM - {} - {}", tx("recap_title"), period);
    let page_word = tx("page");
    d.finish(&title, &|i, n| format!("VTM  -  {page_word} {i} / {n}"))
}

/// File name for the export (letters, digits and dashes only).
pub fn file_name(r: &Recap, pdf: bool) -> String {
    format!("{}.{}", r.file_stem(), if pdf { "pdf" } else { "csv" })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ledger::{AccountKind, Ledger};
    use crate::recap::Scope;

    fn d(y: i32, m: u8, dd: u8) -> Date {
        Date::new(y, m, dd).unwrap()
    }

    fn ledger(n: usize) -> Ledger {
        let mut l = Ledger::new();
        let c = l.add_account("Cash (main)", AccountKind::Cash, 900_000_000, None).unwrap();
        l.add_income(c, 5_000_000, d(2026, 7, 1), "Salary").unwrap();
        l.add_expense(c, 12_500, d(2026, 7, 2), "=HYPERLINK(\"http://x\")").unwrap();
        l.add_expense(c, 7_000, d(2026, 8, 3), "Caf\u{e9}, snack \u{1F600} \\ ) (").unwrap();
        for i in 0..n {
            l.add_expense(c, 1_000, d(2026, 9, 1 + (i % 27) as u8), &format!("Item {i}")).unwrap();
        }
        l
    }

    /// Minimal structural check of the PDF: every xref offset points at its object.
    fn check_pdf(b: &[u8]) -> usize {
        assert!(b.starts_with(b"%PDF-1.4\n"));
        assert!(b.ends_with(b"%%EOF\n"));
        // one char per byte, so byte offsets in `text` match the file
        let text: String = b.iter().map(|&c| if c < 128 { c as char } else { '?' }).collect();
        let sx = text.rfind("startxref\n").unwrap();
        let xref_off: usize = text[sx + 10..].lines().next().unwrap().trim().parse().unwrap();
        assert_eq!(&b[xref_off..xref_off + 5], b"xref\n");
        let table: Vec<&str> = text[xref_off..].lines().skip(1).collect();
        let count: usize = table[0].split(' ').nth(1).unwrap().parse().unwrap();
        for id in 1..count {
            let line = table[1 + id];
            let off: usize = line[..10].parse().unwrap();
            let want = format!("{id} 0 obj\n");
            assert_eq!(&b[off..off + want.len()], want.as_bytes(), "object {id}");
        }
        text.matches("/Type /Page ").count()
    }

    #[test]
    fn pdf_is_well_formed_and_has_the_numbers() {
        let l = ledger(3);
        let r = l.recap(&Scope::Months(vec![(2026, 7), (2026, 8)]));
        let bytes = pdf(&r, Lang::En, d(2026, 12, 26));
        assert_eq!(check_pdf(&bytes), 1);
        let s = String::from_utf8_lossy(&bytes);
        assert!(s.contains("Jul - Aug 2026"));
        assert!(s.contains("Rp 5.000.000"), "income total");
        assert!(s.contains("Rp 19.500"), "expense total");
        assert!(s.contains("Page 1 / 1"));
        // text is escaped so it cannot break out of the string
        assert!(s.contains("\\\\ \\) \\("));
        assert!(!s.contains("\u{1F600}"), "unsupported characters are replaced");
        assert!(bytes.windows(2).any(|w| w == [b'C', b'a']), "sanity");
        assert!(bytes.contains(&0xE9), "latin-1 e-acute is kept as a single byte");
    }

    #[test]
    fn long_lists_run_over_several_pages() {
        let l = ledger(400);
        let r = l.recap(&Scope::Year(2026));
        let bytes = pdf(&r, Lang::Id, d(2026, 12, 26));
        let pages = check_pdf(&bytes);
        assert!(pages >= 7, "{pages} pages");
        let s = String::from_utf8_lossy(&bytes);
        assert!(s.contains(&format!("Halaman {pages} / {pages}")));
        assert!(s.contains("Tahun 2026"));
    }

    #[test]
    fn huge_lists_are_capped_in_the_pdf_but_not_the_csv() {
        let l = ledger(3100);
        let r = l.recap(&Scope::Year(2026));
        let bytes = pdf(&r, Lang::En, d(2026, 12, 26));
        check_pdf(&bytes);
        assert!(String::from_utf8_lossy(&bytes).contains("more entries, see the CSV file"));
        let csv = String::from_utf8(csv(&r, Lang::En, d(2026, 12, 26))).unwrap();
        assert_eq!(csv.lines().filter(|l| l.contains("Item ")).count(), 3100);
    }

    #[test]
    fn empty_recap_still_produces_a_valid_pdf() {
        let l = Ledger::new();
        let r = l.recap(&Scope::Months(vec![(2026, 1)]));
        assert_eq!(check_pdf(&pdf(&r, Lang::En, d(2026, 1, 1))), 1);
        assert!(!csv(&r, Lang::En, d(2026, 1, 1)).is_empty());
    }

    #[test]
    fn csv_layout_separator_and_injection_guard() {
        let l = ledger(0);
        let r = l.recap(&Scope::Months(vec![(2026, 7), (2026, 8)]));
        let en = String::from_utf8(csv(&r, Lang::En, d(2026, 12, 26))).unwrap();
        assert!(en.starts_with('\u{feff}'));
        assert!(en.contains("Income,5000000\r\n"));
        assert!(en.contains("Expense,19500\r\n"));
        assert!(en.contains("Net,4980500\r\n"));
        assert!(en.contains("2026-07-01,Income,Cash (main),Salary,5000000\r\n"));
        assert!(en.contains(",-12500\r\n"), "expenses are negative");
        // a note that would run as a formula in a spreadsheet is defused
        assert!(en.contains("'=HYPERLINK(\"\"http://x\"\")"), "{en}");
        let id = String::from_utf8(csv(&r, Lang::Id, d(2026, 12, 26))).unwrap();
        assert!(id.contains("Pemasukan;5000000\r\n"));
        assert!(id.contains("Caf\u{e9}, snack"), "commas are fine when the separator is ';'");
    }

    #[test]
    fn helpers() {
        assert_eq!(fit("short", 10.0, false, 200.0), "short");
        let cut = fit(&"w".repeat(80), 10.0, false, 100.0);
        assert!(cut.ends_with("...") && text_width(&cut, 10.0, false) <= 100.0);
        assert_eq!(pdf_bytes("a(b)\\"), b"a\\(b\\)\\\\");
        assert_eq!(pdf_bytes("\u{20AC}\n"), b"? ");
        let l = ledger(0);
        assert_eq!(file_name(&l.recap(&Scope::Year(2026)), true), "VTM-Recap-2026.pdf");
        assert_eq!(file_name(&l.recap(&Scope::Months(vec![(2026, 7)])), false), "VTM-Recap-2026-07.csv");
    }
}
