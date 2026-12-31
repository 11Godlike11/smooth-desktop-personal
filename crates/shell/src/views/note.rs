//! A notification on a card of its own, in a corner of the screen.
use crate::state::*;
use crate::ui::*;
use smooth_compose::painter::Shared;
use smooth_compose::{Align, TextStyle};
use smooth_core::color::Color;
use smooth_core::i18n::{pair, tr};
use smooth_core::stash::StashKind;
use smooth_core::{rect, Rect};
use smooth_platform::notify::Note;

const W: f32 = 344.0;
const PAD: f32 = 14.0;
const TITLE: f32 = 14.0;
const BODY: f32 = 13.0;

/// Flash notifications often supply the same name for both app and title.
fn words(n: &Note) -> (&str, &str, &str) {
    let (app, title, body) = (n.app.trim(), n.title.trim(), n.body.trim());
    let sender = if app.is_empty() { tr("Notifications") } else { app };
    let title = if title.eq_ignore_ascii_case(sender) { "" } else { title };
    let body = if body == title || title.is_empty() && body == sender { "" } else { body };
    (sender, title, body)
}

/// What it says, and where a click on it leads.
fn whole(t: &Toast) -> (String, Act) {
    let act = match &t.to {
        To::Sender | To::Flash | To::Timer(_) | To::Event(_) => Act::NoteOpen(t.note.id),
        To::Thread(id) => Act::Agent(id.clone()),
        To::File(p) if smooth_core::downloads::starts_something(p) => Act::Reveal(p.clone()),
        To::File(p) => Act::Url(p.clone()),
        To::Update => Act::Open(What::Update),
    };
    let (sender, title, body) = words(&t.note);
    let who = t.note.source.as_ref().map_or_else(|| sender.to_string(), |site| format!("{sender} · {site}"));
    let said = match (title, body) {
        ("", _) => body.to_string(),
        (_, "") => title.to_string(),
        _ => format!("{title}. {body}"),
    };
    (if said.is_empty() { who } else { pair(who, said) }, act)
}
/// A right click on it leads to a menu about whoever sent it, if that is not us.
pub fn about(st: &State, n: &Note, flash: bool) -> Option<Act> {
    (!n.aumid.is_empty()).then(|| Act::Open(What::Menu(Menu::Sender(st.sender(n), flash))))
}
/// What else can be done about it: the words on the button, what they mean, and how wide it is.
fn extra(sh: &Shared, t: &Toast) -> Option<(String, &'static str, Act, f32)> {
    let (label, name, act) = match &t.to {
        To::Timer(_) => (format!("+5 {}", tr("min")), tr("Five more minutes"), Act::Snooze),
        To::Event(Some(link)) => (tr("Join").into(), tr("Join"), Act::Join(link.clone())),
        _ => return None,
    };
    let w = sh.measure(&label, 13.0, 600, None).0.ceil() + 24.0;
    Some((label, name, act, w))
}
/// Who it is from, or the file or the colour it is about.
fn face(ui: &mut Ui, t: &Toast, r: Rect) {
    let n = &t.note;
    if let To::File(p) = &t.to {
        return ui.picture(&IconRef::File(p.clone()), r.center(32.0, 32.0));
    }
    match Color::parse(&n.body) {
        _ if !n.aumid.is_empty() || n.face.is_some() => ui.sender(n, r.center(34.0, 34.0)),
        Some(picked) => ui.p.fill(r.center(30.0, 30.0), 9.0, picked),
        None if n.app == smooth_core::APP => super::welcome::mark(ui, r.center(26.0, 26.0)),
        None => ui.p.icon(g::BELL, r, 20.0, ui.c.dim),
    }
}

/// The downloaded file offered on a card, in the list of what was copied.
fn offered(st: &State) -> Option<u64> {
    let To::File(p) = &st.toast.as_ref()?.to else { return None };
    st.stash.items.iter().find(|i| matches!(&i.kind, StashKind::Files(f) if f.as_slice() == std::slice::from_ref(p))).map(|i| i.id)
}

struct Card {
    sender: Rect,
    title: Rect,
    body: Rect,
    close: Rect,
    action: Rect,
    height: f32,
}

/// All coordinates are in reading order. The action owns a separate row
/// below the text, even when a long system reminder reaches the line cap.
fn card(sh: &Shared, t: &Toast, w: f32) -> Card {
    let (_, title, body) = words(&t.note);
    let x = if w >= 222.0 { 60.0 } else { PAD };
    let width = w - x - PAD;
    let alone = title.is_empty() && body.is_empty();
    let close = rect(w - 36.0, if alone { 17.0 } else { 6.0 }, 28.0, 28.0);
    let right = if matches!(t.to, To::File(_)) { close.x - 30.0 } else { close.x };
    let sender = rect(x, close.cy() - 10.0, right - x - 6.0, 20.0);
    let mut y = if alone { 48.0 } else { close.bottom() + 1.0 };
    let mut row = |text: &str, size, weight, cap: f32| {
        let h = if text.is_empty() { 0.0 } else { (sh.measure(text, size, weight, Some(width)).1.ceil() + 1.0).min(cap) };
        let r = rect(x, y, width, h);
        if h > 0.0 {
            y = r.bottom() + 2.0;
        }
        r
    };
    let title = row(title, TITLE, 600, 42.0);
    let body = row(body, BODY, 400, 60.0);
    let action = if matches!(t.to, To::Timer(_) | To::Event(Some(_))) { rect(x, y + 6.0, width, 30.0) } else { rect(x, y, width, 0.0) };
    Card { sender, title, body, close, action, height: action.bottom() + PAD }
}

pub fn size(st: &State, sh: &Shared, ctx: Ctx) -> (f32, f32) {
    let strip = if st.cfg.bar.edge.upright() { crate::layout::strip(st) } else { 0.0 };
    let w = (ctx.w - strip - 24.0).clamp(128.0, W);
    (w, st.toast.as_ref().map_or(62.0, |t| card(sh, t, w).height))
}
pub fn draw(ui: &mut Ui) {
    let (st, c, a) = (ui.st, ui.c, ui.p.area());
    let Some(t) = &st.toast else { return };
    let n = &t.note;
    let (label, act) = whole(t);
    let s = ui.spot(a, &label, super::radius(st, &What::Note, (a.w, a.h)), act);
    s.take = offered(st);
    s.alt = about(st, n, t.to == To::Flash).unwrap_or(Act::None);

    let r = card(ui.p.shared(), t, a.w);
    if r.sender.x > PAD {
        face(ui, t, rect(PAD, PAD, 34.0, 34.0));
    }
    let (sender, title, body) = words(n);
    // The domain belongs to the sender. A long title must not push it out.
    if n.source.is_some() || title.is_empty() {
        ui.headline(sender, n.source.as_deref(), r.sender, if title.is_empty() { TITLE } else { 12.0 });
    } else {
        ui.text(sender, r.sender, 12.0, 400, c.dim);
    }
    ui.p.text(title, r.title, TextStyle { size: TITLE, weight: 600, align: Align::Left, color: c.text, wrap: true });
    ui.p.text(body, r.body, TextStyle { size: BODY, weight: 400, align: Align::Left, color: c.dim, wrap: true });

    if let Some((label, name, act, w)) = extra(ui.p.shared(), t) {
        let button = Rect { w: w.min(r.action.w), ..r.action };
        ui.plate(button, 7.0, c.track);
        ui.center(&label, button.inset(8.0, 0.0), 13.0, 600, c.text);
        ui.spot(button, name, 7.0, act);
    }
    ui.icon_button(r.close, g::CLOSE, tr("Dismiss"), Act::NoteDismiss(n.id));
    if let To::File(p) = &t.to {
        ui.icon_button(r.close.offset(-30.0, 0.0), g::FOLDER, tr("Show in folder"), Act::Reveal(p.clone()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::tests::{screen, state, Easel};
    use std::time::Instant;

    fn sample(to: To) -> Toast {
        let note =
            Note { id: 91, app: " Mail ".into(), aumid: "mail".into(), title: " Mail ".into(), body: "  New message  ".into(), at: 0, face: None, click: None, source: None, tray: None, asks: false };
        Toast { note, to, until: Instant::now() }
    }

    #[test]
    fn card_names_the_sender_once_and_keeps_the_full_message_accessible() {
        let mut t = sample(To::Sender);
        assert_eq!(words(&t.note), ("Mail", "", "New message"));
        assert_eq!(whole(&t).0.matches("Mail").count(), 1);
        t.note.title.clear();
        t.note.source = Some("example.org".into());
        let (label, act) = whole(&t);
        assert!(label.contains("example.org") && label.contains("New message"));
        assert!(matches!(act, Act::NoteOpen(91)));
        t.note.title = "消息提醒".into();
        t.note.body = "  消息提醒  ".into();
        assert_eq!(words(&t.note), ("Mail", "消息提醒", ""));
    }

    #[test]
    fn card_reserves_controls_for_wrapped_reminders_and_downloads() {
        let sh = smooth_compose::Gfx::fonts().unwrap();
        let easel = Easel::new();
        let mut st = state();
        for rtl in [true, false] {
            st.rtl = rtl;
            for to in [To::Timer(false), To::Event(Some("meeting".into())), To::File("readme.txt".into())] {
                let mut t = sample(to.clone());
                t.note.title = "A meeting that starts very soon ".repeat(6);
                t.note.body = "明天上午在会议室讨论项目计划。".repeat(20);
                st.toast = Some(t);
                for width in [1920.0, 304.0, 230.0] {
                    let ctx = Ctx { w: width, ..screen(720.0) };
                    let (w, h) = size(&st, &sh, ctx);
                    assert!(w <= W && w <= width - 24.0 && h <= 192.0);
                    let r = card(&sh, st.toast.as_ref().unwrap(), w);
                    let controls = if matches!(to, To::File(_)) { r.close.x - 30.0 } else { r.close.x };
                    assert!(r.sender.right() <= controls);
                    assert!(r.close.bottom() <= r.title.y && r.title.bottom() <= r.body.y && r.body.bottom() <= r.action.y);
                    assert!(r.action.bottom() <= h - PAD);
                    let out = easel.draw(&st, ctx, (w, h), draw);
                    assert!(out.spots.iter().any(|s| matches!(s.act, Act::NoteDismiss(91))));
                    let action = out.spots.iter().find(|s| matches!(s.act, Act::Snooze | Act::Join(_) | Act::Reveal(_))).unwrap();
                    if matches!(to, To::File(_)) {
                        assert_eq!(action.r, if rtl { r.close.offset(-30.0, 0.0).mirror(w) } else { r.close.offset(-30.0, 0.0) });
                    } else {
                        assert!(action.r.y >= r.body.bottom());
                    }
                }
            }
        }
    }
}
