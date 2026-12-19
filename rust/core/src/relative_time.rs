//! A beszélgetéslistában látszó idő magyar szövege.

const MINUTE: i64 = 60_000;
const HOUR: i64 = 60 * MINUTE;
const DAY: i64 = 24 * HOUR;

/// `updated_at` időpont szövege a `now` pillanathoz képest.
/// Ismeretlen (<= 0) időpontnál üres szöveg; jövőbeli időpontnál „Most”.
pub fn format(updated_at: i64, now: i64) -> String {
    if updated_at <= 0 {
        return String::new();
    }
    let diff = now - updated_at;
    if diff < MINUTE {
        return "Most".to_string();
    }
    if diff < HOUR {
        let minutes = diff / MINUTE;
        return if minutes == 1 {
            "1 perccel ezelőtt".to_string()
        } else {
            format!("{minutes} perccel ezelőtt")
        };
    }
    if diff < DAY {
        let hours = diff / HOUR;
        return if hours == 1 {
            "1 órával ezelőtt".to_string()
        } else {
            format!("{hours} órával ezelőtt")
        };
    }
    if diff < 7 * DAY {
        let days = diff / DAY;
        return if days == 1 {
            "1 nappal ezelőtt".to_string()
        } else {
            format!("{days} nappal ezelőtt")
        };
    }
    date_of(updated_at)
}

/// A helyi idő szerinti dátum, pl. 2026. 12. 09.
pub fn date_of(millis: i64) -> String {
    let (year, month, day) = local_date(millis);
    format!("{year:04}. {month:02}. {day:02}.")
}

#[cfg(unix)]
fn local_date(millis: i64) -> (i64, u32, u32) {
    let secs = millis.div_euclid(1000);
    unsafe {
        let t = secs as libc::time_t;
        let mut tm: libc::tm = std::mem::zeroed();
        if libc::localtime_r(&t, &mut tm).is_null() {
            return utc_date(millis);
        }
        (
            tm.tm_year as i64 + 1900,
            (tm.tm_mon + 1) as u32,
            tm.tm_mday as u32,
        )
    }
}

#[cfg(not(unix))]
fn local_date(millis: i64) -> (i64, u32, u32) {
    utc_date(millis)
}

/// Tartalék számítás (UTC): napok a 1970-01-01 óta (Howard Hinnant algoritmusa).
fn utc_date(millis: i64) -> (i64, u32, u32) {
    let days = millis.div_euclid(86_400_000);
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    (y, m as u32, d as u32)
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: i64 = 1_800_000_000_000;

    fn ago(ms: i64) -> String {
        format(NOW - ms, NOW)
    }

    #[test]
    fn one_minute_is_most() {
        assert_eq!("Most", ago(0));
        assert_eq!("Most", ago(30_000));
        assert_eq!("Most", ago(59_999));
        assert_eq!("Most", format(NOW + 5_000, NOW));
    }

    #[test]
    fn minutes_hours_days() {
        assert_eq!("1 perccel ezelőtt", ago(60_000));
        assert_eq!("1 perccel ezelőtt", ago(119_999));
        assert_eq!("2 perccel ezelőtt", ago(120_000));
        assert_eq!("59 perccel ezelőtt", ago(59 * 60_000));
        assert_eq!("1 órával ezelőtt", ago(60 * 60_000));
        assert_eq!("5 órával ezelőtt", ago(5 * 60 * 60_000));
        assert_eq!("1 nappal ezelőtt", ago(24 * 60 * 60_000));
        assert_eq!("6 nappal ezelőtt", ago(6 * 24 * 60 * 60_000));
    }

    #[test]
    fn after_a_week_a_date() {
        let at = 1_796_083_200_000; // 2026-12-01 00:00 UTC
        let now = at + 8 * 24 * 60 * 60_000;
        let text = format(at, now);
        // A helyi időzónától függően 2026. 11. 30. vagy 2026. 12. 01.
        assert!(text.starts_with("2026. 1"), "{text}");
        assert!(text.ends_with('.'), "{text}");
        #[cfg(not(unix))]
        {
            assert_eq!("2026. 12. 01.", text);
            assert_eq!("2026. 12. 01.", date_of(at));
        }
    }

    #[test]
    fn unknown_time_is_empty() {
        assert_eq!("", format(0, NOW));
        assert_eq!("", format(-5, NOW));
    }
}
