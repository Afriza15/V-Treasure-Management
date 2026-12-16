//! Money is stored as whole currency units in an i64 (Rupiah has no minor unit).

pub const MAX_AMOUNT: i64 = 9_999_999_999_999; // ~10 trillion, far below i64 overflow

/// Parse user input such as "50000", "50.000", "50,000" or "Rp 50.000".
/// Only digits and separators are accepted; negative or empty input is rejected.
pub fn parse_amount(s: &str) -> Option<i64> {
    let mut v: i64 = 0;
    let mut digits = 0;
    let t = s.trim();
    let t = t
        .strip_prefix("Rp")
        .or_else(|| t.strip_prefix("rp"))
        .or_else(|| t.strip_prefix("RP"))
        .unwrap_or(t);
    for c in t.chars() {
        match c {
            '0'..='9' => {
                v = v.checked_mul(10)?.checked_add(c as i64 - '0' as i64)?;
                digits += 1;
                if v > MAX_AMOUNT {
                    return None;
                }
            }
            '.' | ',' | ' ' | '_' => {}
            _ => return None,
        }
    }
    if digits == 0 {
        None
    } else {
        Some(v)
    }
}

/// "1.250.000" style grouping, with a leading minus when negative.
pub fn format_plain(v: i64) -> String {
    let neg = v < 0;
    let s = v.unsigned_abs().to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            out.push('.');
        }
        out.push(c);
    }
    if neg {
        format!("-{out}")
    } else {
        out
    }
}

pub fn format_rp(v: i64) -> String {
    if v < 0 {
        format!("-Rp {}", format_plain(-v))
    } else {
        format!("Rp {}", format_plain(v))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse() {
        assert_eq!(parse_amount("50000"), Some(50_000));
        assert_eq!(parse_amount("Rp"), None);
        assert_eq!(parse_amount("Rp 50.000"), Some(50_000));
        assert_eq!(parse_amount("50.000"), Some(50_000));
        assert_eq!(parse_amount(" 1,250,000 "), Some(1_250_000));
        assert_eq!(parse_amount("-5"), None);
        assert_eq!(parse_amount(""), None);
        assert_eq!(parse_amount("abc"), None);
        assert_eq!(parse_amount("99999999999999999999"), None);
        assert_eq!(parse_amount("10000000000000"), None);
    }

    #[test]
    fn format() {
        assert_eq!(format_plain(0), "0");
        assert_eq!(format_plain(999), "999");
        assert_eq!(format_plain(1_000), "1.000");
        assert_eq!(format_plain(1_250_000), "1.250.000");
        assert_eq!(format_rp(-50_000), "-Rp 50.000");
        assert_eq!(format_rp(5), "Rp 5");
    }
}
