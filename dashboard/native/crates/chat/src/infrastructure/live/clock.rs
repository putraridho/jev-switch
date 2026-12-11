//! Local time for the live adapter: the clock a message is stamped with, the day the sessions
//! list groups by, and a folder path in the words the rail uses ("~/src/jev-switch").

use jev_usage_core::text::{LocalStamp, LocalTime};
use jev_usage_core::time::UnixSeconds;

use crate::domain::sessions::Day;
use crate::domain::transcript::ClockTime;

/// A time of day on the user's clock, to the minute.
pub fn clock_time(stamp: LocalStamp) -> ClockTime {
    ClockTime::new(stamp.hour, stamp.minute).unwrap_or_default()
}

/// The calendar day of `stamp`, counted from the Unix epoch.
pub fn day(stamp: LocalStamp) -> Day {
    days_from_civil(i64::from(stamp.year), i64::from(stamp.month), i64::from(stamp.day))
}

/// Days since 1970-01-01 of a proleptic Gregorian date.
fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let era = year.div_euclid(400);
    let year_of_era = year.rem_euclid(400);
    let shifted = if month > 2 { month - 3 } else { month + 9 };
    let day_of_year = (153 * shifted + 2) / 5 + day - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    era * 146_097 + day_of_era - 719_468
}

/// The user's clock now.
pub fn now(local: &dyn LocalTime) -> LocalStamp {
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    local.local(UnixSeconds(secs))
}

/// Milliseconds since the epoch now.
pub fn now_millis() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX))
}

/// The user's clock at `millis` since the epoch.
pub fn at_millis(local: &dyn LocalTime, millis: u64) -> LocalStamp {
    local.local(UnixSeconds(millis / 1000))
}

/// `path` with the home folder written as `~`.
pub fn tilde(path: &str, home: Option<&str>) -> String {
    match home.map(|h| h.trim_end_matches('/')) {
        Some(home) if !home.is_empty() && path == home => "~".to_owned(),
        Some(home) if !home.is_empty() && path.strip_prefix(home).is_some_and(|rest| rest.starts_with('/')) => format!("~{}", &path[home.len()..]),
        _ => path.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stamp(year: i32, month: u8, day: u8, hour: u8, minute: u8) -> LocalStamp {
        LocalStamp { year, month, day, weekday: 0, hour, minute }
    }

    #[test]
    fn days_count_from_the_epoch() {
        assert_eq!(day(stamp(1970, 1, 1, 0, 0)), 0);
        assert_eq!(day(stamp(2000, 3, 1, 0, 0)), 11_017);
        assert_eq!(day(stamp(2025, 12, 3, 9, 0)), 20_425);
        assert_eq!(day(stamp(2026, 12, 10, 23, 59)) - day(stamp(2026, 12, 9, 0, 0)), 1);
    }

    #[test]
    fn a_time_of_day_is_kept_to_the_minute() {
        assert_eq!(clock_time(stamp(2026, 1, 1, 14, 18)), ClockTime::new(14, 18).unwrap_or_default());
    }

    #[test]
    fn the_home_folder_is_a_tilde() {
        assert_eq!(tilde("/home/r/src/x", Some("/home/r")), "~/src/x");
        assert_eq!(tilde("/home/r", Some("/home/r/")), "~");
        assert_eq!(tilde("/home/rx/src", Some("/home/r")), "/home/rx/src");
        assert_eq!(tilde("/etc", None), "/etc");
    }
}
