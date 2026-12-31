//! Mainland China public holidays and compensatory workdays. Only the dates
//! listed in an annual notice get markers, with no guesses for future years.
use crate::date::Date;
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};

const BUNDLED: &str = include_str!("../../../calendar/china.json");
const NAMES: [&str; 7] = ["元旦", "春节", "清明节", "劳动节", "端午节", "中秋节", "国庆节"];
const COMBINED: &str = "国庆节、中秋节";

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Schedule {
    revision: u32,
    sources: BTreeMap<i32, (String, String)>,
    days: BTreeMap<Date, (&'static str, bool)>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Calendar {
    schema: u32,
    revision: u32,
    years: Vec<Year>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Year {
    year: i32,
    source: String,
    notice: String,
    holidays: Vec<Holiday>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Holiday {
    name: String,
    start: String,
    end: String,
    work: Vec<String>,
}

impl Schedule {
    pub fn bundled() -> Self {
        Self::parse(BUNDLED).unwrap_or_default()
    }

    /// Treat a download as a single unit. Never replace good local data with a partial calendar.
    pub fn parse(s: &str) -> Option<Self> {
        if s.len() > 128 * 1024 {
            return None;
        }
        let data: Calendar = serde_json::from_str(s).ok()?;
        if data.schema != 1 || data.revision == 0 || data.years.is_empty() {
            return None;
        }
        let mut out = Self { revision: data.revision, ..Self::default() };
        for Year { year, source, notice, holidays } in data.years {
            if !(2008..=9999).contains(&year) || !(6..=7).contains(&holidays.len()) || !official_link(&source) {
                return None;
            }
            let number = notice.strip_prefix(&format!("国办发明电〔{}〕", year - 1))?.strip_suffix('号')?;
            if !(1..=3).contains(&number.len()) || !number.bytes().all(|b| b.is_ascii_digit()) || number.starts_with('0') {
                return None;
            }
            if out.sources.insert(year, (notice, source)).is_some() {
                return None;
            }
            let mut missing = BTreeSet::from(NAMES);
            let mut net_days = 0;
            for holiday in holidays {
                let name = NAMES.into_iter().chain([COMBINED]).find(|&name| name == holiday.name)?;
                // A joint National Day and Mid-Autumn break accounts for both exactly once.
                if !name.split('、').all(|item| missing.remove(item)) {
                    return None;
                }
                let start = iso_date(&holiday.start)?;
                let end = iso_date(&holiday.end)?;
                let span = end.days() - start.days();
                if !(0..14).contains(&span) || !in_season(year, name, start, end) || holiday.work.len() > 4 {
                    return None;
                }
                for n in 0..=span {
                    let date = start.add(n);
                    net_days += i32::from(date.weekday() < 5);
                    if out.days.insert(date, (name, true)).is_some() {
                        return None;
                    }
                }
                // A New Year break or the weekend worked in exchange can start in December.
                for day in holiday.work {
                    let date = iso_date(&day)?;
                    net_days -= 1;
                    if date.weekday() < 5 || date < start.add(-14) || date > end.add(14) || out.days.insert(date, (name, false)).is_some() {
                        return None;
                    }
                }
            }
            // Verify the known notices even if a work array was silently truncated.
            if !missing.is_empty() || (2025..=2027).contains(&year) && net_days != 13 {
                return None;
            }
        }
        Some(out)
    }

    pub fn revision(&self) -> u32 {
        self.revision
    }

    pub fn covers(&self, older: &Self) -> bool {
        older.sources.keys().all(|year| self.sources.contains_key(year))
    }

    pub fn source(&self, year: i32) -> Option<(&str, &str)> {
        self.sources.get(&year).map(|(notice, url)| (notice.as_str(), url.as_str()))
    }

    /// Holiday name and whether the date is off (休) or worked in exchange (班).
    pub fn day(&self, date: Date) -> Option<(&str, bool)> {
        self.days.get(&date).copied()
    }
}

fn iso_date(s: &str) -> Option<Date> {
    // Date::parse also accepts timestamp suffixes for calendar imports.
    let date = Date::parse(s)?;
    (date.key() == s).then_some(date)
}

fn in_season(year: i32, name: &str, start: Date, end: Date) -> bool {
    let includes = |m| (start..=end).contains(&Date::new(year, m, 1));
    let months = |lo, hi| start.y == year && end.y == year && start.m >= lo && end.m <= hi;
    match name {
        "元旦" => includes(1),
        "春节" => months(1, 2),
        "清明节" => months(3, 4),
        "劳动节" => includes(5),
        "端午节" => months(5, 6),
        "中秋节" => months(9, 10),
        "国庆节" | COMBINED => includes(10),
        _ => false,
    }
}

/// Only static pages on the official domain. Reject credentials, ports, escaped
/// delimiters and ambiguous separators before exposing a clickable source.
fn official_link(url: &str) -> bool {
    let Some((host, path)) = url.strip_prefix("https://").and_then(|s| s.split_once('/')) else { return false };
    let label = |s: &str| (1..=63).contains(&s.len()) && !s.starts_with('-') && !s.ends_with('-') && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-');
    host.len() <= 253
        && (host == "gov.cn" || host.ends_with(".gov.cn"))
        && host.split('.').all(label)
        && path.len() <= 1024
        && path.split('/').all(|s| !matches!(s, "" | "." | "..") && s.bytes().all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{json, Value};

    fn modified(edit: impl FnOnce(&mut Value)) -> Option<Schedule> {
        let mut data: Value = serde_json::from_str(BUNDLED).unwrap();
        edit(&mut data);
        Schedule::parse(&data.to_string())
    }

    #[test]
    fn breaks_and_workdays_match_the_annual_notices() {
        let calendar = Schedule::bundled();
        assert!(calendar.revision() > 0);
        for (year, expected) in [(2025, (28, 5)), (2026, (33, 6)), (2027, (29, 5))] {
            assert!(calendar.source(year).is_some());
            // An adjacent notice may add days to December of this year.
            let annual = modified(|d| d["years"].as_array_mut().unwrap().retain(|y| y["year"] == year)).unwrap();
            let mut totals = (0, 0);
            for n in Date::new(year, 1, 1).days()..Date::new(year + 1, 1, 1).days() {
                match annual.day(Date::from_days(n)) {
                    Some((_, true)) => totals.0 += 1,
                    Some((_, false)) => totals.1 += 1,
                    None => {}
                }
            }
            assert_eq!(totals, expected, "{year}");
        }
        assert_eq!(calendar.day(Date::new(2025, 10, 6)), Some((COMBINED, true)));
        assert_eq!(calendar.day(Date::new(2026, 1, 4)), Some(("元旦", false)));
        assert_eq!(calendar.day(Date::new(2026, 9, 20)), Some(("国庆节", false)));
        assert_eq!(calendar.day(Date::new(2027, 2, 13)), Some(("春节", true)));
        assert_eq!(calendar.day(Date::new(2027, 2, 14)), Some(("春节", false)));
        assert_eq!(calendar.day(Date::new(2027, 6, 8)), None);
        assert_eq!(calendar.day(Date::new(2027, 6, 9)), Some(("端午节", true)));
        assert_eq!(calendar.day(Date::new(2027, 9, 15)), Some(("中秋节", true)));
        assert_eq!(calendar.day(Date::new(2027, 10, 9)), Some(("国庆节", false)));
        assert_eq!(calendar.source(1999), None);
        assert_eq!(calendar.day(Date::new(1999, 10, 1)), None);
    }

    #[test]
    fn no_guesses_or_partial_downloads() {
        assert!(Schedule::parse("{}").is_none());
        assert!(modified(|d| d["schema"] = json!(2)).is_none());
        assert!(modified(|d| d["revision"] = json!(0)).is_none());
        assert!(modified(|d| d["years"] = json!([])).is_none());
        assert!(modified(|d| d["years"][0]["notice"] = json!("unknown")).is_none());
        assert!(modified(|d| d["years"][0] = d["years"][1].clone()).is_none());
        assert!(modified(|d| d["years"][1]["holidays"].as_array_mut().unwrap().truncate(6)).is_none());
        let shortened = modified(|d| d["years"].as_array_mut().unwrap().truncate(2)).unwrap();
        assert!(!shortened.covers(&Schedule::bundled()));
        assert!(Schedule::bundled().covers(&shortened));
    }

    #[test]
    fn strict_dates_and_no_overlapping_workdays() {
        for s in ["2026-02-29", "2026-02-01T12:00", "2026-04-31", "2026-1-01", "2026-13-01"] {
            assert_eq!(iso_date(s), None);
        }
        assert_eq!(iso_date("2028-02-29"), Some(Date::new(2028, 2, 29)));
        let holiday = |key: &str, v| modified(|d| d["years"][1]["holidays"][0][key] = v);
        assert!(holiday("name", json!("春节")).is_none());
        assert!(holiday("start", json!("2026-01-05")).is_none());
        assert!(holiday("end", json!("2026-03-01")).is_none());
        for work in [json!(["2026-01-03"]), json!(["2026-01-04", "2026-01-04"]), json!(["2026-01-05"]), json!(["2024-12-29"])] {
            assert!(holiday("work", work).is_none());
        }
        let dec = Date::new(2025, 12, 28);
        let cross = holiday("work", json!([dec.key()])).unwrap();
        assert_eq!(cross.day(dec), Some(("元旦", false)));
        assert!(holiday("work", json!([])).is_none());
        let cross = modified(|d| {
            let new_year = &mut d["years"][1]["holidays"][0];
            new_year["start"] = json!("2025-12-31");
            new_year["work"] = json!([dec.key(), "2026-01-04"]);
        })
        .unwrap();
        assert_eq!(cross.day(dec.add(3)), Some(("元旦", true)));
    }

    #[test]
    fn only_static_government_pages_are_sources() {
        for url in [
            "http://www.gov.cn/a.html",
            "https://gov.cn.fake.com/a",
            "https://fakegov.cn/a",
            "https://a.gov.cn@fake.gov.cn/a",
            "https://a.gov.cn:443/path",
            "https://a.gov.cn/%20",
            "https://中.gov.cn/a",
            "https://gov.cn/../a",
            "https://gov.cn/a\nb",
        ] {
            assert!(!official_link(url), "{url}");
        }
    }
}
