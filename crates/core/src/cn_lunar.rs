//! Chinese calendar labels. Use the same new moons and solar longitude as the
//! Vietnamese calendar, but count civil days at UTC+8. Festivals are observances,
//! independent of any gazetted days off or make-up working days.
use super::{longitude, lunar};
use crate::date::Date;

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Info {
    /// Month on the first day, otherwise the day of the lunar month.
    pub short: &'static str,
    /// The sexagenary year changes at Chinese New Year, not on 1 January.
    pub long: String,
    /// A traditional festival takes priority if both calendars have one.
    pub festival: &'static str,
    pub also: &'static str,
    /// Kept separate: a solar term and a festival can fall on the same day.
    pub term: &'static str,
}

const BEIJING: f64 = 8.0;
const MONTHS: [[&str; 12]; 2] = [
    ["正月", "二月", "三月", "四月", "五月", "六月", "七月", "八月", "九月", "十月", "冬月", "腊月"],
    ["闰正月", "闰二月", "闰三月", "闰四月", "闰五月", "闰六月", "闰七月", "闰八月", "闰九月", "闰十月", "闰冬月", "闰腊月"],
];
const DAYS: [&str; 30] = [
    "初一", "初二", "初三", "初四", "初五", "初六", "初七", "初八", "初九", "初十", "十一", "十二", "十三", "十四", "十五", "十六", "十七", "十八", "十九", "二十", "廿一", "廿二", "廿三", "廿四",
    "廿五", "廿六", "廿七", "廿八", "廿九", "三十",
];
const STEMS: [&str; 10] = ["甲", "乙", "丙", "丁", "戊", "己", "庚", "辛", "壬", "癸"];
const BRANCHES: [&str; 12] = ["子", "丑", "寅", "卯", "辰", "巳", "午", "未", "申", "酉", "戌", "亥"];

/// The new 15-degree sector entered between two successive local midnights.
/// Longitude zero is the spring equinox.
fn term(day: i64) -> &'static str {
    const TERMS: [&str; 24] = [
        "春分", "清明", "谷雨", "立夏", "小满", "芒种", "夏至", "小暑", "大暑", "立秋", "处暑", "白露", "秋分", "寒露", "霜降", "立冬", "小雪", "大雪", "冬至", "小寒", "大寒", "立春", "雨水", "惊蛰",
    ];
    let sector = |n| (longitude(n, BEIJING) / 15.0) as usize;
    let next = sector(day + 1);
    if sector(day) == next {
        ""
    } else {
        TERMS[next % 24]
    }
}

fn traditional(month: i64, day: i64, leap: bool, today: i64) -> &'static str {
    // New Year's Eve may fall on the 29th or the 30th.
    if month == 12 && day >= 29 {
        let next = lunar(today + 1, BEIJING);
        if next.number == 1 && !next.leap {
            return "除夕";
        }
    }
    if leap {
        return "";
    }
    match (month, day) {
        (1, 1) => "春节",
        (1, 15) => "元宵节",
        (2, 2) => "龙抬头",
        (5, 5) => "端午节",
        (7, 7) => "七夕",
        (7, 15) => "中元节",
        (8, 15) => "中秋节",
        (9, 9) => "重阳节",
        (10, 1) => "寒衣节",
        (10, 15) => "下元节",
        (12, 8) => "腊八节",
        // https://wlt.hubei.gov.cn/hbsfwzwhycw/mtgz/xwdt/202402/t20240202_5073054.shtml
        (12, 23) => "北方小年",
        (12, 24) => "南方小年",
        _ => "",
    }
}

fn civil(date: Date) -> &'static str {
    match (date.m, date.d) {
        (1, 1) => "元旦",
        (2, 14) => "情人节",
        (3, 8) => "妇女节",
        (3, 12) => "植树节",
        (5, 1) => "劳动节",
        (5, 4) => "青年节",
        (5, 8..=14) if date.weekday() == 6 => "母亲节",
        (6, 1) => "儿童节",
        (6, 15..=21) if date.weekday() == 6 => "父亲节",
        (7, 1) => "建党节",
        (8, 1) => "建军节",
        (9, 10) => "教师节",
        (10, 1) => "国庆节",
        (12, 24) => "平安夜",
        (12, 25) => "圣诞节",
        _ => "",
    }
}

/// Convert a Gregorian civil date in the range of the HKO conversion tables.
/// Invalid or unsupported dates have no labels.
pub fn info(year: i32, month: u32, day: u32) -> Info {
    if !(1901..=2100).contains(&year) || !(1..=12).contains(&month) || !(1..=31).contains(&day) {
        return Info::default();
    }
    let date = Date::new(year, month as u8, day as u8);
    if date.d > date.month_len() {
        return Info::default();
    }
    let today = date.days();
    let m = lunar(today, BEIJING);
    let n = today - m.first + 1;
    let month_name = MONTHS[m.leap as usize][m.number as usize - 1];
    let day_name = DAYS[n as usize - 1];
    let short = if n == 1 { month_name } else { day_name };
    let lunar_year = year - i32::from(month <= 2 && m.number >= 11);
    let cycle = (lunar_year - 4) as usize;
    let long = format!("{}{}年{month_name}{day_name}", STEMS[cycle % 10], BRANCHES[cycle % 12]);
    let (festival, also) = match traditional(m.number, n, m.leap, today) {
        "" => (civil(date), ""),
        name => (name, civil(date)),
    };
    Info { short, long, festival, also, term: term(today) }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Hong Kong Observatory Gregorian–Lunar Calendar Conversion Tables (UTC+8).
    // https://www.hko.gov.hk/tc/gts/time/calendar/pdf/files/2025.pdf
    // https://www.hko.gov.hk/tc/gts/time/calendar/pdf/files/2026.pdf
    // https://www.hko.gov.hk/tc/gts/time/calendar/pdf/files/2027.pdf
    #[test]
    fn all_twenty_four_terms_follow_the_local_day() {
        let terms = "小寒 大寒 立春 雨水 惊蛰 春分 清明 谷雨 立夏 小满 芒种 夏至 小暑 大暑 立秋 处暑 白露 秋分 寒露 霜降 立冬 小雪 大雪 冬至";
        for (year, dates) in [
            (2025, [5, 20, 3, 18, 5, 20, 4, 20, 5, 21, 5, 21, 7, 22, 7, 23, 7, 23, 8, 23, 7, 22, 7, 21]),
            (2026, [5, 20, 4, 18, 5, 20, 5, 20, 5, 21, 5, 21, 7, 23, 7, 23, 7, 23, 8, 23, 7, 22, 7, 22]),
            (2027, [5, 20, 4, 19, 6, 21, 5, 20, 6, 21, 6, 21, 7, 23, 8, 23, 8, 23, 8, 23, 7, 22, 7, 22]),
        ] {
            let expected: Vec<_> = dates.into_iter().zip(terms.split_whitespace()).enumerate().map(|(i, (d, name))| (Date::new(year, (i / 2 + 1) as u8, d), name)).collect();
            let days = Date::new(year, 1, 1).days()..Date::new(year + 1, 1, 1).days();
            let actual: Vec<_> = days.map(|d| (Date::from_days(d), term(d))).filter(|(_, name)| !name.is_empty()).collect();
            assert_eq!(actual, expected);
        }
    }

    #[test]
    fn lunar_new_year_follows_both_short_and_long_months() {
        assert_eq!(info(2024, 2, 9).long, "癸卯年腊月三十");
        assert_eq!(info(2024, 2, 9).festival, "除夕");
        assert_eq!(info(2026, 2, 10).festival, "北方小年");
        assert_eq!(info(2026, 2, 11).festival, "南方小年");
        assert_eq!(info(2026, 2, 16).long, "乙巳年腊月廿九");
        assert_eq!(info(2026, 2, 16).festival, "除夕");
        let first = info(2026, 2, 17);
        assert_eq!((first.short, first.long.as_str(), first.festival), ("正月", "丙午年正月初一", "春节"));
        assert_eq!(info(2026, 3, 3).festival, "元宵节");
        assert_eq!(info(2026, 6, 19).festival, "端午节");
        assert_eq!(info(2026, 9, 25).festival, "中秋节");
        assert_eq!(info(2027, 2, 5).festival, "除夕");
        assert_eq!(info(2027, 2, 6).long, "丁未年正月初一");
        assert_eq!(info(2027, 2, 20).festival, "元宵节");
        assert_eq!(info(2027, 9, 15).festival, "中秋节");
    }

    #[test]
    fn leap_months_do_not_repeat_festivals() {
        assert_eq!(info(2025, 7, 24).short, "三十");
        assert_eq!(info(2025, 7, 25).short, "闰六月");
        assert_eq!(info(2025, 8, 23).short, "七月");
        assert_eq!(info(2028, 6, 27).long, "戊申年闰五月初五");
        assert_ne!(info(2028, 6, 27).festival, "端午节");
        assert_eq!(info(2033, 12, 22).short, "闰冬月");
    }

    #[test]
    fn coincident_and_moving_festivals() {
        let both = info(2020, 10, 1);
        assert_eq!((both.festival, both.also), ("中秋节", "国庆节"));
        assert_eq!(info(2026, 5, 10).festival, "母亲节");
        let fathers_day = info(2026, 6, 21);
        assert_eq!((fathers_day.festival, fathers_day.term), ("父亲节", "夏至"));
        for (y, m, d) in [(1900, 1, 1), (2101, 1, 1), (2026, 2, 29), (2027, 0, 5), (2027, 3, 0), (2027, 5, 257)] {
            assert_eq!(info(y, m, d), Info::default());
        }
    }
}
