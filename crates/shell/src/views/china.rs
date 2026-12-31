//! Keep the civil date, festivals and gazetted breaks distinct. A weekend is
//! never evidence of a holiday, and a festival can itself be a make-up day.
use crate::state::{Act, State};
use crate::ui::{Role, Ui};
use smooth_core::cn_lunar::{info, Info};
use smooth_core::color::rgb;
use smooth_core::date::Date;
use smooth_core::{rect, Rect};

pub(super) fn source(ui: &mut Ui, mut r: Rect) {
    let st = ui.st;
    let date = st.day;
    let year = date.y + i32::from(date.m == 12 && matches!(st.holidays.day(date), Some(("元旦", _))));
    if let Some((notice, url)) = st.holidays.source(year) {
        let label = if r.w >= 90.0 { "放假通知 ↗" } else { "通知 ↗" };
        let link = r.cut_left(86.0_f32.min(r.w)).inset(0.0, 4.0);
        ui.center(label, link, 12.0, 500, ui.c.dim);
        let title = format!("国务院办公厅关于{year}年部分节假日安排的通知 · {notice}");
        let spot = ui.spot(link, &title, 7.0, Act::Url(url.into()));
        spot.tip = Some(title);
    } else {
        ui.text(if r.w >= 90.0 { "暂无调休数据" } else { "待核实" }, r, 12.0, 400, ui.c.dim);
    }
}

fn full(st: &State, d: Date, lunar: &Info) -> String {
    let mut parts = vec![lunar.long.clone()];
    let schedule = st.holidays.day(d);
    for label in [lunar.festival, lunar.also, lunar.term] {
        if !label.is_empty() && !schedule.is_some_and(|(name, _)| name == label || (name == "清明节" && label == "清明")) {
            parts.push(label.into());
        }
    }
    if let Some((name, off)) = schedule {
        parts.push(format!("{name}{}", if off { "放假" } else { "补班" }));
    }
    parts.retain(|s| !s.is_empty());
    parts.join(" · ")
}

/// Selected date, followed by its position in the break or the next verified break.
pub(super) fn detail(ui: &mut Ui, mut r: Rect) {
    let (st, c) = (ui.st, ui.c);
    let d = st.day;
    let lunar = info(d.y, d.m.into(), d.d.into());
    let detail = full(st, d, &lunar);
    let mut hint = String::new();
    if let Some((name, true)) = st.holidays.day(d) {
        let same_break = |offset| st.holidays.day(d.add(offset)) == Some((name, true));
        let before = (1..15).take_while(|&i| same_break(-i)).count();
        let after = (1..15).take_while(|&i| same_break(i)).count();
        if before + after > 0 {
            hint = format!("假期第 {} 天 / 共 {} 天", before + 1, before + after + 1);
        }
    } else if st.holidays.source(d.y).is_some() {
        for delta in 1..=110 {
            let next = d.add(delta);
            if let Some((name, true)) = st.holidays.day(next) {
                hint = format!("距{name}假期 {delta} 天");
                break;
            }
            if next.y != d.y && st.holidays.source(next.y).is_none() {
                break;
            }
        }
    }
    let width = ui.p.measure(&hint, 12.0, 400);
    if !hint.is_empty() && ui.p.measure(&detail, 13.0, 500) + 14.0 + width <= r.w {
        ui.right(&hint, r.cut_right(width + 3.0), 12.0, 400, c.dim);
    }
    ui.text(&detail, r, 13.0, 500, c.text);
}

pub(super) fn cell(ui: &mut Ui, r: Rect, d: Date, outside: bool) {
    let (st, c) = (ui.st, ui.c);
    let lunar = info(d.y, d.m.into(), d.d.into());
    let on = d == st.day;
    let work = st.holidays.day(d).map(|(_, off)| !off);
    let red = if c.dark { rgb(0xff968b) } else { rgb(0xb72731) };
    let blue = if c.dark { rgb(0x91c8ff) } else { rgb(0x1257a0) };
    let ink = if work == Some(true) { blue } else { red };
    let bright = if on { c.on_accent } else if outside { ink.mix(c.faint, 0.45) } else { ink };
    if on {
        ui.p.fill(r, 9.0, c.accent);
    } else {
        if work.is_some() {
            ui.p.fill(r, 8.0, ink.alpha(if outside { 0.045 } else { 0.095 }));
        }
        if d == st.today() {
            ui.p.stroke(r, 9.0, 1.5, c.accent);
        }
    }
    let color = if on { c.on_accent } else if outside { c.faint } else if work.is_some() { ink } else if d.weekday() >= 5 { c.dim } else { c.text };
    let large = r.h >= 44.0;
    let y = r.cy() - if large { 18.5 } else { 17.5 };
    ui.center(&d.d.to_string(), rect(r.x, y, r.w, 19.0), if large { 15.0 } else { 14.0 }, 600, color);
    if let Some(workday) = work {
        ui.center(if workday { "班" } else { "休" }, rect(r.right() - 13.0, r.y + 1.0, 12.0, 14.0), 10.0, 600, bright);
    }
    let (line, highlight) = match (lunar.festival, lunar.term) {
        ("", "") => (lunar.short, false),
        ("", term) => (term, true),
        (name, _) => (name, true),
    };
    let sub = if on || outside { color } else if highlight { red } else { c.dim };
    ui.center(line, rect(r.x, y + if large { 20.0 } else { 18.0 }, r.w, 15.0), if large { 11.5 } else { 10.5 }, if highlight { 600 } else { 400 }, sub);
    let n = st.count(d, 3);
    for k in 0..n {
        ui.p.circle(r.cx() + (k as f32 - (n as f32 - 1.0) / 2.0) * 5.0, r.bottom() - 3.0, 1.55, if on { c.on_accent } else { c.accent });
    }
    let spot = ui.spot(r, &st.long_date(d), 9.0, Act::Day(d));
    spot.role = Role::Radio(on);
    spot.detail = full(st, d, &lunar);
    if !spot.detail.is_empty() {
        spot.tip = Some(spot.detail.clone());
    }
}
