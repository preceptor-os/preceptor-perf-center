//! UTC timestamps and BIOS age without extra date crates.

use std::time::{SystemTime, UNIX_EPOCH};

/// RFC 3339 UTC with a trailing `Z` and second precision.
pub fn rfc3339_utc_now() -> String {
    let secs = unix_secs_now();
    let (year, month, day, hour, min, sec) = civil_from_unix(secs);
    format!("{year:04}-{month:02}-{day:02}T{hour:02}:{min:02}:{sec:02}Z")
}

pub fn utc_today() -> (i32, u32, u32) {
    let (year, month, day, _, _, _) = civil_from_unix(unix_secs_now());
    (year, month, day)
}

fn unix_secs_now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

/// Howard Hinnant civil-from-days, Unix epoch.
fn civil_from_unix(secs: i64) -> (i32, u32, u32, u32, u32, u32) {
    let days = secs.div_euclid(86_400);
    let tod = secs.rem_euclid(86_400) as u32;
    let (year, month, day) = civil_from_days(days);
    let hour = tod / 3_600;
    let min = (tod % 3_600) / 60;
    let sec = tod % 60;
    (year, month, day, hour, min, sec)
}

fn civil_from_days(days: i64) -> (i32, u32, u32) {
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u32;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe as i32 + era as i32 * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = if m <= 2 { y + 1 } else { y };
    (year, m, d)
}

/// Parse `YYYY-MM-DD` or `MM/DD/YYYY`.
pub fn parse_bios_date(raw: &str) -> Option<(i32, u32, u32)> {
    let trimmed = raw.trim();
    if let Some((y, rest)) = trimmed.split_once('-') {
        let (m, d) = rest.split_once('-')?;
        return ymd(y, m, d);
    }
    if let Some((m, rest)) = trimmed.split_once('/') {
        let (d, y) = rest.split_once('/')?;
        return ymd(y, m, d);
    }
    None
}

fn ymd(y: &str, m: &str, d: &str) -> Option<(i32, u32, u32)> {
    let year: i32 = y.trim().parse().ok()?;
    let month: u32 = m.trim().parse().ok()?;
    let day: u32 = d.trim().parse().ok()?;
    if !(1..=12).contains(&month) || !(1..=31).contains(&day) || year < 1970 {
        return None;
    }
    Some((year, month, day))
}

/// Whole months elapsed from `from` to `to`, subtracting one if the day has not been reached.
pub fn age_months(from: (i32, u32, u32), to: (i32, u32, u32)) -> i32 {
    let (fy, fm, fd) = from;
    let (ty, tm, td) = to;
    let mut months = (ty - fy) * 12 + (tm as i32 - fm as i32);
    if td < fd {
        months -= 1;
    }
    months
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    #[test]
    fn parses_both_bios_date_formats() {
        assert_eq!(parse_bios_date("2024-03-04"), Some((2024, 3, 4)));
        assert_eq!(parse_bios_date("03/04/2024"), Some((2024, 3, 4)));
        assert!(parse_bios_date("not-a-date").is_none());
    }

    #[test]
    fn templar_bios_is_older_than_24_months_from_2026_12_30() {
        let age = age_months((2024, 3, 4), (2026, 12, 30));
        assert!(age > 24, "age_months={age}");
    }

    #[test]
    fn rfc3339_ends_with_z() {
        let stamp = rfc3339_utc_now();
        assert!(stamp.ends_with('Z'), "{stamp}");
        assert_eq!(stamp.len(), 20);
    }
}
