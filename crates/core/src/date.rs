//! Civil dates. Times are "local seconds": seconds since 1970-01-01 on the user's own clock.
use serde::{Deserialize, Serialize};

pub const DAY: i64 = 86_400;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Date {
    pub y: i32,
    pub m: u8,
    pub d: u8,
}

impl Date {
    pub fn new(y: i32, m: u8, d: u8) -> Self {
        Self { y, m, d }
    }
    /// Days since 1970-01-01.
    pub fn days(&self) -> i64 {
        let y = self.y as i64 - (self.m <= 2) as i64;
        let era = y.div_euclid(400);
        let yoe = y - era * 400;
        let mp = (self.m as i64 + 9) % 12;
        let doy = (153 * mp + 2) / 5 + self.d as i64 - 1;
        era * 146_097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719_468
    }
    pub fn from_days(z: i64) -> Self {
        let z = z + 719_468;
        let era = z.div_euclid(146_097);
        let doe = z - era * 146_097;
        let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
        let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
        let mp = (5 * doy + 2) / 153;
        let d = (doy - (153 * mp + 2) / 5 + 1) as u8;
        let m = if mp < 10 { mp + 3 } else { mp - 9 } as u8;
        Self { y: (yoe + era * 400 + (m <= 2) as i64) as i32, m, d }
    }
    pub fn add(&self, days: i64) -> Self {
        Self::from_days(self.days() + days)
    }
    /// 0 = Monday … 6 = Sunday.
    pub fn weekday(&self) -> usize {
        (self.days() + 3).rem_euclid(7) as usize
    }
    pub fn month_len(&self) -> u8 {
        match self.m {
            2 => 28 + ((self.y % 4 == 0 && self.y % 100 != 0) || self.y % 400 == 0) as u8,
            4 | 6 | 9 | 11 => 30,
            _ => 31,
        }
    }
    pub fn add_months(&self, n: i32) -> Self {
        let t = self.y * 12 + self.m as i32 - 1 + n;
        let mut r = Self { y: t.div_euclid(12), m: (t.rem_euclid(12) + 1) as u8, d: 1 };
        r.d = self.d.min(r.month_len());
        r
    }
    /// The day its week began, when weeks begin with that weekday.
    pub fn week_start(&self, first: usize) -> Self {
        self.add(-(((self.weekday() + 7 - first) % 7) as i64))
    }
    pub fn at(&self, minutes: i64) -> i64 {
        self.days() * DAY + minutes * 60
    }
    pub fn of(secs: i64) -> Self {
        Self::from_days(secs.div_euclid(DAY))
    }
    pub fn key(&self) -> String {
        format!("{:04}-{:02}-{:02}", self.y, self.m, self.d)
    }
    pub fn parse(s: &str) -> Option<Self> {
        let mut p = s.splitn(3, '-');
        let d = Self { y: p.next()?.parse().ok()?, m: p.next()?.parse().ok()?, d: p.next()?.get(..2)?.parse().ok()? };
        (1..=12).contains(&d.m).then_some(d).filter(|d| d.d >= 1 && d.d <= d.month_len())
    }
}

/// Minutes after midnight.
pub fn minutes(secs: i64) -> i64 {
    secs.rem_euclid(DAY) / 60
}

/// Which part of a day something takes, with minutes after midnight.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Whole,
    From(i64),
    /// It began on a day before.
    Until(i64),
}
/// `start` and `end` are local seconds of something that touches this day.
pub fn part(start: i64, end: i64, day: Date) -> Part {
    let (a, b) = (day.at(0), day.add(1).at(0));
    match (start <= a, end >= b) {
        (true, true) => Part::Whole,
        (true, false) if start < a => Part::Until(minutes(end)),
        _ => Part::From(minutes(start)),
    }
}

/// `2026-12-25 140322`, for the names of files.
pub fn stamp(secs: i64) -> String {
    let s = secs.rem_euclid(DAY);
    format!("{} {:02}{:02}{:02}", Date::of(secs).key(), s / 3600, s / 60 % 60, s % 60)
}

pub fn clock(minutes: i64, h24: bool) -> String {
    time(minutes, h24, String::new())
}
/// The same down to the second.
pub fn clock_seconds(secs: i64, h24: bool) -> String {
    time(minutes(secs), h24, format!(":{:02}", secs.rem_euclid(60)))
}
fn time(minutes: i64, h24: bool, seconds: String) -> String {
    let minutes = minutes.rem_euclid(1440);
    let (h, m) = (minutes / 60, minutes % 60);
    if h24 {
        format!("{h}:{m:02}{seconds}")
    } else {
        crate::i18n::half_day(h >= 12).replace("{}", &format!("{}:{m:02}{seconds}", if h % 12 == 0 { 12 } else { h % 12 }))
    }
}

/// A deliberately small set of Windows-style fields. The date and time use separate patterns,
/// so mm can never be confused with MM. Punctuation and non-Latin units pass through untouched.
fn pattern(text: &str, mut token: impl FnMut(char, usize) -> Option<String>) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        let mut n = 1;
        while chars.next_if_eq(&c).is_some() {
            n += 1;
        }
        if let Some(value) = token(c, n) {
            out.push_str(&value);
        } else {
            out.extend(std::iter::repeat_n(c, n));
        }
    }
    out
}

/// Gregorian date, with weekday names in the selected language.
pub fn bar_date(day: Date, format: &str) -> String {
    let format = if format.is_empty() { "yyyy-MM-dd ddd" } else { format };
    pattern(format, |c, n| match (c, n) {
        ('y', 4) => Some(format!("{:04}", day.y)),
        ('y', 2) => Some(format!("{:02}", day.y.rem_euclid(100))),
        ('M', 1 | 2) => Some(format!("{:0n$}", day.m)),
        ('d', 1 | 2) => Some(format!("{:0n$}", day.d)),
        ('d', 3) => Some(crate::i18n::weekday_alone(day.weekday()).into()),
        ('d', 4) => Some(crate::i18n::weekday(day.weekday()).into()),
        _ => None,
    })
}

pub fn bar_time(secs: i64, format: &str) -> String {
    let s = secs.rem_euclid(DAY);
    let h = s / 3600;
    pattern(format, |c, n| {
        let v = match (c, n) {
            ('H', 1 | 2) => h,
            ('h', 1 | 2) => (h + 11) % 12 + 1,
            ('m', 1 | 2) => s / 60 % 60,
            ('s', 1 | 2) => s % 60,
            ('t', 2) => return Some(crate::i18n::half_day(h >= 12).replace("{}", "").trim().into()),
            _ => return None,
        };
        Some(format!("{v:0n$}"))
    })
}

/// `1:05`, `1:02:03`.
pub fn countdown(secs: i64) -> String {
    let s = secs.max(0);
    if s >= 3600 {
        format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
    } else {
        format!("{}:{:02}", s / 60, s % 60)
    }
}

/// Whether to tell now, so many seconds before, that something starts. `last`: when that was asked before. A computer that
/// slept through that moment is only told what has not begun, or just has.
pub fn soon(start: i64, before: i64, last: i64, now: i64) -> bool {
    (last + 1..=now).contains(&(start - before)) && start > now - 300
}

/// `4h 13m`, `8m`, `20s`.
pub fn span(secs: i64) -> String {
    if (1..60).contains(&secs) {
        return format!("{secs}s");
    }
    let m = (secs.max(0) + 30) / 60;
    if m >= 1440 {
        format!("{}d {}h", m / 1440, m / 60 % 24)
    } else if m >= 60 {
        format!("{}h {}m", m / 60, m % 60)
    } else {
        format!("{m}m")
    }
}

/// The same without rounding, for what somebody has asked for: `1m 30s`.
pub fn exact(secs: i64) -> String {
    let (h, m, s) = (secs / 3600, secs / 60 % 60, secs % 60);
    match (h, m) {
        _ if secs <= 60 || s == 0 => span(secs),
        (0, _) => format!("{m}m {s}s"),
        (_, 0) => format!("{h}h {s}s"),
        _ => format!("{h}h {m}m {s}s"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bar_patterns_format_midnight_noon_seconds_and_local_dates() {
        let leap = Date::new(2024, 2, 29);
        assert_eq!(bar_date(leap, "yyyy年M月d日"), "2024年2月29日");
        // The global locale can change in parallel tests.
        assert!(bar_date(leap, "yy/MM/dd ddd").strip_prefix("24/02/29 ").is_some_and(|day| !day.is_empty()));
        assert!(bar_date(leap, "").strip_prefix("2024-02-29 ").is_some_and(|day| !day.is_empty()));
        assert_eq!(bar_time(0, "HH:mm:ss"), "00:00:00");
        assert_eq!(bar_time(0, "hh:mm"), "12:00");
        assert_eq!(bar_time(12 * 3600, "h:mm"), "12:00");
        assert_eq!(bar_time(13 * 3600 + 127, "h:mm:ss"), "1:02:07");
        assert_eq!(bar_time(-1, "H时m分s秒"), "23时59分59秒");
        assert!(bar_time(3600, "tt h:mm").ends_with(" 1:00"));
    }
    #[test]
    fn a_reminder_comes_once_and_not_too_late() {
        let (start, ten) = (36_000, 600);
        assert!(!soon(start, ten, 35_300, 35_360));
        assert!(soon(start, ten, 35_360, 35_420));
        assert!(!soon(start, ten, 35_420, 35_480), "once is enough");
        assert!(soon(start, ten, 30_000, 36_200), "asleep in between, but it has only just begun");
        assert!(!soon(start, ten, 30_000, 40_000));
    }
    #[test]
    fn round_trips_and_weekdays() {
        for z in -200_000..200_000 {
            assert_eq!(Date::from_days(z).days(), z);
        }
        assert_eq!(Date::new(2026, 12, 24).weekday(), 3); // Thursday
        assert_eq!(Date::new(2026, 12, 24).week_start(0), Date::new(2026, 12, 21));
        assert_eq!(Date::new(2026, 12, 24).week_start(6), Date::new(2026, 12, 20));
        assert_eq!([24, 25, 26].map(|d| Date::new(2026, 12, d).week_start(5).d), [19, 19, 26]);
        assert_eq!(Date::new(2026, 1, 31).add_months(1), Date::new(2026, 2, 28));
        assert_eq!(Date::new(2026, 1, 15).add_months(-1), Date::new(2025, 12, 15));
    }
    #[test]
    fn a_night_shift_ends_the_next_day() {
        let d = Date::new(2026, 12, 24);
        let (ten, six) = (d.at(22 * 60), d.add(1).at(6 * 60));
        assert_eq!((part(ten, six, d), part(ten, six, d.add(1))), (Part::From(22 * 60), Part::Until(6 * 60)));
        // Over a weekend only the days between are taken as a whole.
        let end = d.add(2).at(12 * 60 + 30);
        assert_eq!([0, 1, 2].map(|i| part(ten, end, d.add(i))), [Part::From(22 * 60), Part::Whole, Part::Until(12 * 60 + 30)]);
        // From midnight to midnight is the whole day, and what ends there takes nothing of the next one.
        assert_eq!(part(d.at(0), d.add(1).at(0), d), Part::Whole);
        assert_eq!(part(ten, d.add(1).at(0), d), Part::From(22 * 60));
        // At midnight, for an hour or for no time at all.
        assert_eq!((part(d.at(0), d.at(60), d), part(d.at(0), d.at(0), d)), (Part::From(0), Part::From(0)));
        assert_eq!(part(d.at(15 * 60), d.at(15 * 60), d), Part::From(15 * 60));
    }
    #[test]
    fn formats() {
        let _language = crate::i18n::alone();
        assert_eq!(stamp(Date::new(2026, 12, 25).at(14 * 60 + 3) + 7), "2026-12-25 140307");
        assert_eq!(clock(13 * 60 + 5, true), "13:05");
        assert_eq!((clock(-10, true), clock(-10, false)), ("23:50".into(), "11:50 PM".into()));
        assert_eq!((clock_seconds(5 * 60 + 7, false), clock_seconds(5 * 60 + 7, true)), ("12:05:07 AM".into(), "0:05:07".into()));
        assert_eq!(clock_seconds(Date::new(2026, 12, 25).at(12 * 60 + 32) + 5, false), "12:32:05 PM");
        assert_eq!(countdown(3723), "1:02:03");
        assert_eq!(span(4 * 3600 + 13 * 60), "4h 13m");
        assert_eq!((span(0), span(4), span(59), span(61), exact(90)), ("0m".into(), "4s".into(), "59s".into(), "1m".into(), "1m 30s".into()));
        assert_eq!([45, 3600, 3630, 5400, 5445].map(exact), ["45s", "1h 0m", "1h 30s", "1h 30m", "1h 30m 45s"]);
        assert!(Date::parse("2026-02-30").is_none());
    }
}
