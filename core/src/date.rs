//! Pure calendar date (no timezone logic; the platform supplies "today").

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct Date {
    pub y: i32,
    pub m: u8,
    pub d: u8,
}

pub fn is_leap(y: i32) -> bool {
    (y % 4 == 0 && y % 100 != 0) || y % 400 == 0
}

pub fn days_in_month(y: i32, m: u8) -> u8 {
    match m {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => {
            if is_leap(y) {
                29
            } else {
                28
            }
        }
        _ => 0,
    }
}

impl Date {
    pub fn new(y: i32, m: u8, d: u8) -> Option<Date> {
        if !(1970..=2200).contains(&y) || !(1..=12).contains(&m) {
            return None;
        }
        if d == 0 || d > days_in_month(y, m) {
            return None;
        }
        Some(Date { y, m, d })
    }

    /// Parse strictly "YYYY-MM-DD".
    pub fn parse(s: &str) -> Option<Date> {
        let b = s.trim().as_bytes();
        if b.len() != 10 || b[4] != b'-' || b[7] != b'-' {
            return None;
        }
        let num = |r: std::ops::Range<usize>| -> Option<i32> {
            let part = &b[r];
            if part.iter().all(|c| c.is_ascii_digit()) {
                std::str::from_utf8(part).ok()?.parse().ok()
            } else {
                None
            }
        };
        Date::new(num(0..4)?, num(5..7)? as u8, num(8..10)? as u8)
    }

    /// Civil date from unix seconds plus a UTC offset in seconds.
    pub fn from_unix(secs: i64, utc_offset_secs: i32) -> Date {
        let days = (secs + utc_offset_secs as i64).div_euclid(86_400);
        // Howard Hinnant's civil_from_days
        let z = days + 719_468;
        let era = z.div_euclid(146_097);
        let doe = z.rem_euclid(146_097);
        let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
        let y = yoe + era * 400;
        let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
        let mp = (5 * doy + 2) / 153;
        let d = (doy - (153 * mp + 2) / 5 + 1) as u8;
        let m = if mp < 10 { mp + 3 } else { mp - 9 } as u8;
        let y = if m <= 2 { y + 1 } else { y } as i32;
        Date { y, m, d }
    }
}

impl std::fmt::Display for Date {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{:04}-{:02}-{:02}", self.y, self.m, self.d)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_and_validate() {
        assert_eq!(Date::parse("2026-12-15"), Date::new(2026, 12, 15));
        assert!(Date::parse("2026-02-29").is_none());
        assert!(Date::parse("2028-02-29").is_some());
        assert!(Date::parse("2026-13-01").is_none());
        assert!(Date::parse("26-1-1").is_none());
        assert!(Date::parse("2026-1a-01").is_none());
    }

    #[test]
    fn from_unix_works() {
        assert_eq!(Date::from_unix(0, 0), Date::new(1970, 1, 1).unwrap());
        // 2026-12-15 14:46 UTC+7 = 07:46 UTC
        let secs = 1_797_320_760; // 2026-12-15T07:46:00Z
        assert_eq!(Date::from_unix(secs, 7 * 3600), Date::new(2026, 12, 15).unwrap());
        // offset pushes across midnight
        let late = 1_797_292_800 + 20 * 3600; // 2026-12-15 20:00Z
        assert_eq!(Date::from_unix(late, 7 * 3600), Date::new(2026, 12, 16).unwrap());
    }
}
