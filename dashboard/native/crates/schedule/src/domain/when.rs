//! When a task runs: the sheet's presets (Hourly, Daily, Weekdays, Weekly) or a custom
//! schedule, an interval (`30m`, `6h`, `2d`) or five cron fields. Every time here is wall-clock
//! time in your time zone; turning it into an instant (and through a daylight-saving change) is
//! the clock adapter's job, so every rule below is pure and a unit test.
//!
//! The cron grammar is jev-code's `-p --every` grammar (`crates/turn/src/domain/schedule.rs`):
//! `*`, numbers, ranges `a-b`, lists `a,b`, steps `*/n` and `a-b/n`, day-of-week 0-7 with 0 and 7
//! Sunday, and either day field matching when both are limited. That one counts in UTC epoch
//! seconds for a terminal loop; this one counts in local wall time for a person's calendar, so
//! the two stay separate.

use chrono::{Datelike, Duration, NaiveDate, NaiveDateTime, NaiveTime, Timelike, Weekday};

/// A time of day, to the minute.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub struct At {
    hour: u8,
    minute: u8,
}

impl At {
    /// `hour`:`minute`, or `None` past 23:59.
    pub fn new(hour: u8, minute: u8) -> Option<Self> {
        (hour < 24 && minute < 60).then_some(Self { hour, minute })
    }

    /// The hour, 0 to 23.
    pub fn hour(self) -> u8 {
        self.hour
    }

    /// The minute, 0 to 59.
    pub fn minute(self) -> u8 {
        self.minute
    }

    fn time(self) -> NaiveTime {
        NaiveTime::from_hms_opt(u32::from(self.hour), u32::from(self.minute), 0).unwrap_or(NaiveTime::MIN)
    }

    /// "2:00 AM", "12:30 PM".
    pub fn words(self) -> String {
        clock_words(self.hour, self.minute)
    }

    /// Reads "2:00 AM", "2 am", "14:30" or "9" (an hour).
    pub fn parse(text: &str) -> Option<Self> {
        let text = text.trim().to_ascii_lowercase();
        let (body, half) = match text.strip_suffix("am").or_else(|| text.strip_suffix("a.m.")) {
            Some(body) => (body.trim(), Some(false)),
            None => match text.strip_suffix("pm").or_else(|| text.strip_suffix("p.m.")) {
                Some(body) => (body.trim(), Some(true)),
                None => (text.as_str(), None),
            },
        };
        let (h, m) = match body.split_once(':') {
            Some((h, m)) => (h.trim().parse::<u8>().ok()?, m.trim().parse::<u8>().ok()?),
            None => (body.parse::<u8>().ok()?, 0),
        };
        let hour = match half {
            Some(pm) if (1..=12).contains(&h) => (h % 12) + if pm { 12 } else { 0 },
            Some(_) => return None,
            None => h,
        };
        Self::new(hour, m)
    }
}

/// "2:00 AM" for 2:00, "12:00 PM" for noon.
pub fn clock_words(hour: u8, minute: u8) -> String {
    let (h, half) = match hour {
        0 => (12, "AM"),
        1..=11 => (hour, "AM"),
        12 => (12, "PM"),
        _ => (hour - 12, "PM"),
    };
    format!("{h}:{minute:02} {half}")
}

/// When a task runs.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum When {
    /// Every hour, at `minute` past.
    Hourly {
        /// The minute past each hour, 0 to 59.
        minute: u8,
    },
    /// Every day at a time.
    Daily(At),
    /// Monday to Friday at a time.
    Weekdays(At),
    /// One day a week at a time.
    Weekly {
        /// The day.
        day: Weekday,
        /// The time.
        at: At,
    },
    /// Every so many minutes, counted from the last run's due time.
    Every(Interval),
    /// Five cron fields.
    Cron(Cron),
}

/// An interval of whole minutes, 5 minutes to 365 days.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Interval(u32);

impl Interval {
    /// The shortest interval: anything shorter would keep an agent busy all the time.
    pub const MIN_MINUTES: u32 = 5;
    /// The longest: a year.
    pub const MAX_MINUTES: u32 = 365 * 24 * 60;

    /// `minutes`, or `None` outside 5 minutes to 365 days.
    pub fn minutes(minutes: u32) -> Option<Self> {
        (Self::MIN_MINUTES..=Self::MAX_MINUTES).contains(&minutes).then_some(Self(minutes))
    }

    /// Its length in minutes.
    pub fn in_minutes(self) -> u32 {
        self.0
    }

    /// "Every 30 minutes", "Every 6 hours", "Every 2 days", "Every 90 minutes".
    pub fn words(self) -> String {
        let (n, unit) = if self.0.is_multiple_of(1440) { (self.0 / 1440, "day") } else if self.0.is_multiple_of(60) { (self.0 / 60, "hour") } else { (self.0, "minute") };
        if n == 1 { format!("Every {unit}") } else { format!("Every {n} {unit}s") }
    }
}

/// Why a custom schedule could not be read; the words say what to write instead.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct WhenError(pub String);

impl When {
    /// Reads the sheet's Custom field: an interval (`30m`, `6h`, `2d`) or five cron fields.
    pub fn parse_custom(text: &str) -> Result<Self, WhenError> {
        let text = text.trim();
        if text.split_whitespace().count() == 5 {
            return Cron::parse(text).map(Self::Cron);
        }
        let usage = || WhenError(format!("“{text}” isn't a schedule. Write an interval like 30m, 6h or 2d, or five cron fields."));
        let split = text.find(|c: char| !c.is_ascii_digit()).ok_or_else(usage)?;
        let (digits, unit) = text.split_at(split);
        let n: u32 = digits.parse().map_err(|_| usage())?;
        let per = match unit.trim() {
            "m" | "min" | "mins" | "minutes" => 1,
            "h" | "hour" | "hours" => 60,
            "d" | "day" | "days" => 1440,
            _ => return Err(usage()),
        };
        let minutes = n.checked_mul(per).ok_or_else(usage)?;
        Interval::minutes(minutes).map(Self::Every).ok_or_else(|| WhenError("An interval is at least 5 minutes and at most 365 days.".to_owned()))
    }

    /// The first time this schedule fires strictly after `after` (for an interval, `after` plus
    /// the interval: `after` is the last run's due time). `None` only for a cron expression
    /// that never matches a real date (February 30th).
    pub fn next(&self, after: NaiveDateTime) -> Option<NaiveDateTime> {
        let start = minute_floor(after) + Duration::minutes(1);
        match *self {
            Self::Every(every) => Some(after + Duration::minutes(i64::from(every.0))),
            Self::Hourly { minute } => {
                let here = start.with_minute(u32::from(minute))?;
                Some(if here >= start { here } else { here + Duration::hours(1) })
            }
            Self::Daily(at) => first_day(start, at, |_| true),
            Self::Weekdays(at) => first_day(start, at, |d| !matches!(d.weekday(), Weekday::Sat | Weekday::Sun)),
            Self::Weekly { day, at } => first_day(start, at, |d| d.weekday() == day),
            Self::Cron(ref cron) => cron.next_from(start),
        }
    }

    /// The next `count` times after `after`, for the sheet's "Next: …" line.
    pub fn upcoming(&self, after: NaiveDateTime, count: usize) -> Vec<NaiveDateTime> {
        std::iter::successors(self.next(after), |t| self.next(*t)).take(count).collect()
    }

    /// The schedule in words: "Every day at 2:00 AM", "Weekdays at 8:30 AM", "Fridays at
    /// 9:00 AM", "Every hour at :15", "Every 6 hours", or the cron's words.
    pub fn words(&self) -> String {
        match *self {
            Self::Hourly { minute } => format!("Every hour at :{minute:02}"),
            Self::Daily(at) => format!("Every day at {}", at.words()),
            Self::Weekdays(at) => format!("Weekdays at {}", at.words()),
            Self::Weekly { day, at } => format!("{}s at {}", day_name(day), at.words()),
            Self::Every(every) => every.words(),
            Self::Cron(ref cron) => cron.words(),
        }
    }

    /// The sheet's preset this is (0 Hourly, 1 Daily, 2 Weekdays, 3 Weekly, 4 Custom).
    pub fn preset(&self) -> usize {
        match self {
            Self::Hourly { .. } => 0,
            Self::Daily(_) => 1,
            Self::Weekdays(_) => 2,
            Self::Weekly { .. } => 3,
            Self::Every(_) | Self::Cron(_) => 4,
        }
    }

    /// What the Custom field shows for this schedule.
    pub fn custom_text(&self) -> String {
        match self {
            Self::Every(every) => {
                let m = every.0;
                if m % 1440 == 0 { format!("{}d", m / 1440) } else if m % 60 == 0 { format!("{}h", m / 60) } else { format!("{m}m") }
            }
            Self::Cron(cron) => cron.text.clone(),
            _ => String::new(),
        }
    }
}

/// The first day from `start`'s date on that `fits`, at `at`, not before `start`.
fn first_day(start: NaiveDateTime, at: At, fits: impl Fn(NaiveDate) -> bool) -> Option<NaiveDateTime> {
    (0..8).map(|i| start.date() + Duration::days(i)).filter(|d| fits(*d)).map(|d| d.and_time(at.time())).find(|t| *t >= start)
}

fn minute_floor(t: NaiveDateTime) -> NaiveDateTime {
    t.with_second(0).and_then(|t| t.with_nanosecond(0)).unwrap_or(t)
}

/// "Monday" … "Sunday".
pub fn day_name(day: Weekday) -> &'static str {
    match day {
        Weekday::Mon => "Monday",
        Weekday::Tue => "Tuesday",
        Weekday::Wed => "Wednesday",
        Weekday::Thu => "Thursday",
        Weekday::Fri => "Friday",
        Weekday::Sat => "Saturday",
        Weekday::Sun => "Sunday",
    }
}

/// Five cron fields, kept with the text they were read from.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Cron {
    text: String,
    minutes: u64,
    hours: u64,
    days: u64,
    months: u64,
    weekdays: u64,
    day_limited: bool,
    weekday_limited: bool,
}

/// How far ahead a cron search looks: five years covers every real date pattern.
const CRON_HORIZON_DAYS: i64 = 5 * 366;

impl Cron {
    /// Reads `minute hour day-of-month month day-of-week`.
    pub fn parse(text: &str) -> Result<Self, WhenError> {
        let fields: Vec<&str> = text.split_whitespace().collect();
        let [m, h, dom, mon, dow] = fields.as_slice() else {
            return Err(WhenError("A cron schedule has five fields: minute hour day month weekday.".to_owned()));
        };
        let weekdays = field(dow, 0, 7, "weekday")?;
        // 7 is Sunday too.
        let weekdays = if weekdays & (1 << 7) != 0 { (weekdays | 1) & !(1 << 7) } else { weekdays };
        Ok(Self {
            text: fields.join(" "),
            minutes: field(m, 0, 59, "minute")?,
            hours: field(h, 0, 23, "hour")?,
            days: field(dom, 1, 31, "day")?,
            months: field(mon, 1, 12, "month")?,
            weekdays,
            day_limited: !dom.starts_with('*'),
            weekday_limited: !dow.starts_with('*'),
        })
    }

    /// The text it was read from, fields single-spaced.
    pub fn text(&self) -> &str {
        &self.text
    }

    fn day_fits(&self, d: NaiveDate) -> bool {
        if self.months & (1 << d.month()) == 0 {
            return false;
        }
        let dom = self.days & (1 << d.day()) != 0;
        let dow = self.weekdays & (1 << d.weekday().num_days_from_sunday()) != 0;
        match (self.day_limited, self.weekday_limited) {
            (true, true) => dom || dow,
            (true, false) => dom,
            (false, true) => dow,
            (false, false) => true,
        }
    }

    fn next_from(&self, start: NaiveDateTime) -> Option<NaiveDateTime> {
        (0..CRON_HORIZON_DAYS).map(|i| start.date() + Duration::days(i)).filter(|d| self.day_fits(*d)).find_map(|d| {
            let from = if d == start.date() { (start.hour(), start.minute()) } else { (0, 0) };
            (from.0..24).filter(|h| self.hours & (1 << h) != 0).find_map(|h| {
                let lo = if h == from.0 { from.1 } else { 0 };
                (lo..60).find(|m| self.minutes & (1 << m) != 0).and_then(|m| d.and_hms_opt(h, m, 0))
            })
        })
    }

    /// The common shapes in words ("Every 4 hours on weekdays", "Every day at 6:15 PM"); the
    /// fields themselves for anything else ("Custom: 5 4 1,15 * *").
    pub fn words(&self) -> String {
        let all = |bits: u64, lo: u32, hi: u32| (lo..=hi).all(|i| bits & (1 << i) != 0);
        let ones = |bits: u64| bits.count_ones();
        let days = if !self.day_limited && !self.weekday_limited && all(self.months, 1, 12) {
            Some("")
        } else if !self.day_limited && all(self.months, 1, 12) && self.weekdays == 0b0111110 {
            Some(" on weekdays")
        } else {
            None
        };
        let (Some(days), true) = (days, ones(self.minutes) == 1) else {
            return format!("Custom: {}", self.text);
        };
        let minute = self.minutes.trailing_zeros() as u8;
        if ones(self.hours) == 1 {
            let at = clock_words(self.hours.trailing_zeros() as u8, minute);
            return if days.is_empty() { format!("Every day at {at}") } else { format!("Weekdays at {at}") };
        }
        if all(self.hours, 0, 23) {
            return format!("Every hour at :{minute:02}{days}");
        }
        let hours: Vec<u32> = (0..24).filter(|h| self.hours & (1 << h) != 0).collect();
        let step = hours.windows(2).map(|w| w[1] - w[0]).collect::<Vec<_>>();
        if hours.len() > 1 && step.iter().all(|s| *s == step[0]) && hours[0] < step[0] && 24 % step[0] == 0 {
            return format!("Every {} hours{days}", step[0]);
        }
        format!("Custom: {}", self.text)
    }
}

/// One cron field as a bit set over `lo..=hi`.
fn field(text: &str, lo: u32, hi: u32, name: &str) -> Result<u64, WhenError> {
    let bad = || WhenError(format!("The {name} field “{text}” isn't one cron understands ({lo} to {hi}, *, a-b, a,b, */n)."));
    let mut bits = 0u64;
    for part in text.split(',') {
        let (range, step) = match part.split_once('/') {
            Some((range, step)) => (range, step.parse::<u32>().ok().filter(|s| *s > 0).ok_or_else(bad)?),
            None => (part, 1),
        };
        let (a, b) = if range == "*" {
            (lo, hi)
        } else if let Some((a, b)) = range.split_once('-') {
            (a.parse().map_err(|_| bad())?, b.parse().map_err(|_| bad())?)
        } else {
            let n: u32 = range.parse().map_err(|_| bad())?;
            (n, if step > 1 { hi } else { n })
        };
        if a < lo || b > hi || a > b {
            return Err(bad());
        }
        bits |= (a..=b).step_by(step as usize).fold(0u64, |acc, i| acc | (1 << i));
    }
    Ok(bits)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(s: &str) -> NaiveDateTime {
        NaiveDateTime::parse_from_str(s, "%Y-%m-%d %H:%M").unwrap()
    }

    #[test]
    fn daily_fires_later_today_or_tomorrow() {
        let two = When::Daily(At::new(2, 0).unwrap());
        assert_eq!(two.next(at("2026-12-11 01:59")), Some(at("2026-12-11 02:00")));
        assert_eq!(two.next(at("2026-12-11 02:00")), Some(at("2026-12-12 02:00")));
        assert_eq!(two.next(at("2026-12-11 09:40")), Some(at("2026-12-12 02:00")));
    }

    #[test]
    fn weekdays_skip_the_weekend() {
        let triage = When::Weekdays(At::new(8, 30).unwrap());
        // Friday 11 December 2026, after the run: next is Monday.
        assert_eq!(triage.next(at("2026-12-11 08:30")), Some(at("2026-12-14 08:30")));
        assert_eq!(triage.upcoming(at("2026-12-10 09:00"), 3), vec![at("2026-12-11 08:30"), at("2026-12-14 08:30"), at("2026-12-15 08:30")]);
    }

    #[test]
    fn weekly_and_hourly() {
        let fridays = When::Weekly { day: Weekday::Fri, at: At::new(9, 0).unwrap() };
        assert_eq!(fridays.next(at("2026-12-11 09:00")), Some(at("2026-12-18 09:00")));
        assert_eq!(fridays.next(at("2026-12-11 08:00")), Some(at("2026-12-11 09:00")));
        let hourly = When::Hourly { minute: 15 };
        assert_eq!(hourly.next(at("2026-12-11 09:40")), Some(at("2026-12-11 10:15")));
        assert_eq!(hourly.next(at("2026-12-11 09:14")), Some(at("2026-12-11 09:15")));
        assert_eq!(hourly.next(at("2026-12-31 23:20")), Some(at("2027-01-01 00:15")));
    }

    #[test]
    fn intervals_count_from_the_last_due_time() {
        let six = When::parse_custom("6h").unwrap();
        assert_eq!(six.next(at("2026-12-11 06:00")), Some(at("2026-12-11 12:00")));
        assert_eq!(six.words(), "Every 6 hours");
        assert_eq!(When::parse_custom("30m").unwrap().words(), "Every 30 minutes");
        assert_eq!(When::parse_custom("1d").unwrap().words(), "Every day");
        assert_eq!(When::parse_custom("90m").unwrap().words(), "Every 90 minutes");
        assert!(When::parse_custom("2m").is_err());
        assert!(When::parse_custom("400d").is_err());
        assert!(When::parse_custom("soon").is_err());
    }

    #[test]
    fn cron_reads_and_fires() {
        let cron = When::parse_custom("0 */4 * * 1-5").unwrap();
        assert_eq!(cron.words(), "Every 4 hours on weekdays");
        assert_eq!(cron.upcoming(at("2026-12-11 09:40"), 3), vec![at("2026-12-11 12:00"), at("2026-12-11 16:00"), at("2026-12-11 20:00")]);
        // Saturday is skipped.
        assert_eq!(cron.next(at("2026-12-11 20:00")), Some(at("2026-12-14 00:00")));
        assert_eq!(When::parse_custom("15 18 * * *").unwrap().words(), "Every day at 6:15 PM");
        assert_eq!(When::parse_custom("5 * * * *").unwrap().words(), "Every hour at :05");
        assert_eq!(When::parse_custom("5 4 1,15 * *").unwrap().words(), "Custom: 5 4 1,15 * *");
        // Sunday as 7.
        let sunday = When::parse_custom("0 10 * * 7").unwrap();
        assert_eq!(sunday.next(at("2026-12-11 00:00")), Some(at("2026-12-13 10:00")));
        // Either day field, when both are limited.
        let either = When::parse_custom("0 0 1 * 1").unwrap();
        assert_eq!(either.next(at("2026-12-11 00:00")), Some(at("2026-12-14 00:00")));
        assert_eq!(When::parse_custom("0 0 30 2 *").unwrap().next(at("2026-12-11 00:00")), None);
        assert!(When::parse_custom("61 * * * *").is_err());
        assert!(When::parse_custom("* * * *  x").is_err());
    }

    #[test]
    fn words_and_times() {
        assert_eq!(When::Daily(At::new(2, 0).unwrap()).words(), "Every day at 2:00 AM");
        assert_eq!(When::Weekdays(At::new(8, 30).unwrap()).words(), "Weekdays at 8:30 AM");
        assert_eq!(When::Weekly { day: Weekday::Fri, at: At::new(21, 5).unwrap() }.words(), "Fridays at 9:05 PM");
        assert_eq!(clock_words(0, 0), "12:00 AM");
        assert_eq!(clock_words(12, 0), "12:00 PM");
        assert_eq!(At::parse("2:00 AM"), At::new(2, 0));
        assert_eq!(At::parse("12 am"), At::new(0, 0));
        assert_eq!(At::parse("14:30"), At::new(14, 30));
        assert_eq!(At::parse("9pm"), At::new(21, 0));
        assert_eq!(At::parse("13 pm"), None);
        assert_eq!(At::parse("25:00"), None);
    }

    #[test]
    fn custom_text_round_trips() {
        for text in ["30m", "6h", "2d", "0 */4 * * 1-5"] {
            assert_eq!(When::parse_custom(text).unwrap().custom_text(), text);
        }
    }
}
