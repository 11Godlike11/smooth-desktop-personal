//! Alt+Tab and Win+Tab share live window pictures. The latter keeps a desktop strip even on an empty desktop.
use crate::state::*;
use crate::ui::*;
use smooth_core::i18n::tr;
use smooth_core::{rect, Rect};

const PAD: f32 = 16.0;
const HEAD: f32 = 32.0;
const FOOT: f32 = 62.0;
const BUTTON: f32 = 38.0;
const GAP: f32 = 6.0;

/// Columns and tile size for `n` windows on this screen.
fn grid(n: usize, ctx: Ctx) -> (usize, f32, f32) {
    let n = n.max(1);
    let room = (ctx.w * 0.86 - 2.0 * PAD, ctx.h * 0.74 - 2.0 * PAD);
    let tile = |cols: usize| (room.0 / cols as f32).min(330.0).min((room.1 / n.div_ceil(cols) as f32 - HEAD) * 1.6);
    // Allow a small reduction in tile width to avoid an unnecessarily tall grid.
    // E.g. nine windows on a 1920x1080 screen fit 5+4 almost as large as 3+3+3.
    let most = (1..=n.min(9)).map(tile).fold(0.0, f32::max);
    let shape = |cols: usize| {
        let rows = n.div_ceil(cols);
        let w = tile(cols);
        let wide = cols as f32 * w / (rows as f32 * (w / 1.6 + HEAD));
        let empty = (cols * rows - n) as f32 / cols as f32;
        (wide / 2.6).ln().abs() + 0.75 * empty
    };
    let cols = (1..=n.min(9)).filter(|c| tile(*c) >= most * 0.95).min_by(|a, b| shape(*a).total_cmp(&shape(*b))).unwrap_or(1);
    let w = tile(cols);
    (cols, w, w / 1.6 + HEAD)
}

/// Column and row of the `i`th of `n` windows. A last row that is not full stands in the middle.
fn cell(i: usize, n: usize, cols: usize) -> (f32, f32) {
    let row = i / cols;
    let free = cols - (n - row * cols).min(cols);
    ((i % cols) as f32 + free as f32 / 2.0, row as f32)
}

/// Make room for the controls before fitting the previews. In a densely packed grid the
/// title can give way to the live picture, so even a short screen gets usable thumbnails.
fn overview_grid(n: usize, ctx: Ctx, filter: f32) -> (usize, f32, f32) {
    let n = n.max(1);
    let width = (ctx.w * 0.9 - PAD * 2.0).max(1.0);
    let height = (ctx.h * 0.84 - PAD * 2.0 - FOOT - filter).max(1.0);
    let tile = |cols| {
        let w = width / cols as f32;
        let h = height / n.div_ceil(cols) as f32;
        // Count the title in the tile's aspect ratio. Capping both dimensions keeps a lone
        // window compact on a large monitor, with the same proportions as its neighbours.
        let w = w.min(420.0).min(h * 1.48);
        (cols, w, h.min(w / 1.6 + HEAD))
    };
    (1..=n).map(tile).max_by(|a, b| (a.1 * a.2).total_cmp(&(b.1 * b.2))).unwrap()
}

fn overview_size(n: usize, desks: usize, ctx: Ctx, filter: f32) -> (f32, f32) {
    let (cols, w, h) = overview_grid(n, ctx, filter);
    let grid_w = if n == 0 { 0.0 } else { cols as f32 * w };
    let grid_h = if n == 0 { 122.0 } else { n.div_ceil(cols) as f32 * h };
    let strip = (desks.min(7) as f32 * 134.0 + 186.0).max(408.0);
    ((grid_w.max(strip) + 2.0 * PAD).min(ctx.w * 0.9), grid_h + 2.0 * PAD + FOOT + filter)
}

/// Keep the current desktop and its immediate neighbours in view, borrowing unused
/// slots from the other end at either boundary. The controls never scroll out of sight.
fn desk_strip(mut row: Rect, count: usize, shown: usize) -> (std::ops::Range<usize>, Rect, Rect, Option<Rect>) {
    let actions = 12.0 + if count > 1 { BUTTON + GAP } else { 0.0 };
    let neighbours = count.min(3) as f32 * (94.0 + GAP) - GAP;
    let add_width = if row.w - actions >= neighbours + 138.0 { 138.0 } else { BUTTON };
    let max_width = count.min(7) as f32 * (164.0 + GAP) - GAP + actions + add_width;
    row = row.center(row.w.min(max_width), row.h);
    let close = (count > 1).then(|| {
        let r = row.cut_right(BUTTON);
        row.cut_right(GAP);
        r
    });
    let add = row.cut_right(add_width);
    row.cut_right(12.0);
    let slots = ((row.w + GAP) / (94.0 + GAP)).floor() as usize;
    let visible = slots.clamp(3, 7).min(count);
    let first = shown.saturating_sub(visible / 2).min(count - visible);
    row.w = row.w.min(visible as f32 * (164.0 + GAP) - GAP).max(0.0);
    (first..first + visible, row, add, close)
}

fn desktops(ui: &mut Ui, mut footer: Rect) {
    let (st, c) = (ui.st, ui.c);
    let d = &st.desks;
    footer.cut_top(10.0);
    ui.p.fill(footer.cut_top(1.0), 0.0, c.line);
    let (visible, tabs, add, close) = desk_strip(footer.cut_bottom(BUTTON), d.all.len(), d.shown);
    for (i, r) in visible.clone().zip(tabs.columns(visible.len(), GAP)) {
        let on = i == d.shown;
        let name = super::bar::desk_name(st, i);
        if on {
            ui.p.fill(r, 13.0, c.accent);
        } else {
            ui.plate(r, 13.0, c.card);
        }
        let label = if r.w < 72.0 { (i + 1).to_string() } else { name.clone() };
        let ink = if on { c.on_accent } else { c.text };
        let mut line = r.inset(7.0, 0.0);
        if on && r.w > 108.0 {
            line = line.center((ui.p.measure(&label, 13.0, 600) + 22.0).min(line.w), line.h);
            ui.p.icon(g::CHECK, line.cut_left(16.0), 13.0, ink);
            line.cut_left(6.0);
        }
        ui.center(&label, line, 13.0, if on { 600 } else { 400 }, ink);
        let s = ui.spot(r, &name, 13.0, Act::Desktop(i));
        s.role = Role::Radio(on);
        s.tip = Some(name);
    }
    if add.w > BUTTON {
        ui.button(add, Some(g::ADD), tr("New desktop"), Kind::Normal, Act::NewDesktop);
    } else {
        ui.plate(add, 13.0, c.track);
        ui.icon_button(add, g::ADD, tr("New desktop"), Act::NewDesktop);
    }
    if let Some(r) = close {
        let label = format!("{} · {}", tr("Close desktop"), super::bar::desk_name(st, d.shown));
        ui.icon_button(r, g::CLOSE, &label, Act::CloseDesktop);
    }
}

pub fn size(st: &State, ctx: Ctx) -> (f32, f32) {
    let n = st.switch.len();
    let filter = if st.query(Field::Filter).is_empty() { 0.0 } else { 40.0 };
    if st.overview {
        return overview_size(n, st.desks.all.len(), ctx, filter);
    }
    if n == 0 {
        return (380.0, 130.0 + filter);
    }
    let (cols, w, h) = grid(n, ctx);
    ((cols as f32 * w + 2.0 * PAD).max(260.0), n.div_ceil(cols) as f32 * h + 2.0 * PAD + filter)
}

pub fn draw(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let mut a = ui.p.area().inset(PAD, PAD);
    let footer = st.overview.then(|| a.cut_bottom(FOOT));
    let filtered = !st.query(Field::Filter).is_empty();
    if filtered {
        let mut f = a.cut_top(34.0);
        a.cut_top(6.0);
        ui.p.icon(g::SEARCH, f.cut_left(28.0), 14.0, c.dim);
        ui.edit(f, Field::Filter, "", 14.0);
    }
    if st.switch.is_empty() {
        ui.empty(a, g::WINDOW, tr("No windows"), if filtered { tr("Nothing matches") } else { "" });
        if let Some(row) = footer {
            desktops(ui, row);
        }
        return;
    }
    let (cols, w, h) = if st.overview { overview_grid(st.switch.len(), ui.ctx, if filtered { 40.0 } else { 0.0 }) } else { grid(st.switch.len(), ui.ctx) };
    let left = a.cx() - cols as f32 * w / 2.0;
    let mut close = None;
    for (i, hwnd) in st.switch.iter().enumerate() {
        let Some(win) = st.wins.iter().find(|x| x.hwnd == *hwnd) else { continue };
        let id = st.owner.get(hwnd).cloned().unwrap_or_default();
        let (x, y) = cell(i, st.switch.len(), cols);
        let gap = 4.0_f32.min(w.min(h) * 0.08);
        let r = rect(left + x * w, a.y + y * h, w, h).inset(gap, gap);
        let on = i == st.selected;
        if on {
            ui.out.ring = Some((r, 16.0));
        }
        let s = ui.spot(r, &win.title, 16.0, Act::Window(*hwnd));
        s.role = Role::Radio(on);
        // Where pointing does not choose, it still has to show what a click would hit.
        s.glow = st.cfg.switcher.by_click.then_some(16.0);
        if st.overview && (r.w < 88.0 || r.h < 65.0) {
            s.tip = Some(win.title.clone());
            let shot = r.inset(gap, gap);
            ui.plate(shot, 8.0, c.card);
            let icon = shot.w.min(shot.h).min(24.0);
            ui.picture(&IconRef::App(id), shot.center(icon, icon));
            ui.out.thumbs.push((*hwnd, shot));
            continue;
        }
        let mut t = rect(r.x + 10.0, r.y + 5.0, r.w - 14.0, 22.0);
        ui.picture(&IconRef::App(id.clone()), t.cut_left(18.0).center(17.0, 17.0));
        t.cut_left(7.0);
        if st.pointed == Some(*hwnd) {
            close = Some((t.cut_right(24.0).center(24.0, 24.0), format!("{} {}", tr("Close"), win.title), *hwnd));
        } else if i < 9 {
            ui.center(&(i + 1).to_string(), t.cut_right(18.0), 11.0, 600, c.faint);
        }
        ui.text(&win.title, t, 12.0, if on { 600 } else { 400 }, if on { c.text } else { c.dim });
        let shot = rect(r.x + 7.0, r.y + 30.0, r.w - 14.0, r.h - 37.0);
        ui.plate(shot, 11.0, c.card);
        if win.minimized {
            // The window manager keeps the last picture of it, which covers this. One that was never open has none.
            let icon = shot.w.min(shot.h).min(48.0);
            ui.picture(&IconRef::App(id), shot.center(icon, icon));
        }
        ui.out.thumbs.push((*hwnd, shot));
    }
    // Behind all the others, which keep their numbers while the pointer goes from one to the next.
    if let Some((r, label, hwnd)) = close {
        ui.icon_button(r, g::CLOSE, &label, Act::CloseWindow(hwnd));
    }
    // Arrow navigation relies on the first N spots belonging to the N window previews.
    if let Some(row) = footer {
        desktops(ui, row);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn overview_leaves_the_desktop_strip_below_every_preview() {
        for (w, h) in [(320.0, 640.0), (640.0, 320.0), (960.0, 540.0), (1080.0, 1920.0), (1920.0, 1080.0), (3840.0, 1080.0)] {
            let ctx = Ctx { apps: 0, monitor: 0, w, h };
            for n in [0, 1, 2, 5, 9, 25, 60, 130] {
                for filter in [0.0, 40.0] {
                    let (sw, sh) = overview_size(n, 12, ctx, filter);
                    assert!(sw <= w * 0.9 + 0.01 && sh <= h * 0.84 + 0.01);
                    let (cols, tw, th) = overview_grid(n, ctx, filter);
                    assert!(tw > 0.0 && th > 0.0);
                    if n == 0 {
                        assert!(sh >= FOOT + 2.0 * PAD + filter + 78.0);
                    }
                    for i in 0..n {
                        let (x, y) = cell(i, n, cols);
                        assert!((x + 1.0) * tw <= sw - 2.0 * PAD + 0.01);
                        assert!((y + 1.0) * th <= sh - 2.0 * PAD - filter - FOOT + 0.01);
                    }
                }
            }
        }
    }

    #[test]
    fn desktop_controls_fit_and_keep_both_neighbours_in_reach() {
        for width in [256.0, 384.0, 482.0, 1024.0, 2400.0] {
            let row = rect(16.0, 200.0, width, BUTTON);
            for count in 1..=24 {
                for shown in 0..count {
                    let (visible, tabs, add, close) = desk_strip(row, count, shown);
                    assert!(visible.contains(&shown) && visible.end <= count && visible.len() <= 7);
                    assert!(visible.contains(&shown.saturating_sub(1)) && visible.contains(&(shown + 1).min(count - 1)));
                    assert!(tabs.x >= row.x && tabs.right() + GAP <= add.x);
                    assert!(tabs.columns(visible.len(), GAP).iter().all(|r| r.w >= BUTTON));
                    assert!(add.w >= BUTTON && add.right() <= row.right());
                    assert_eq!(close.is_some(), count > 1);
                    if let Some(r) = close {
                        assert!(r.x >= add.right() + GAP && r.right() <= row.right());
                    }
                }
            }
        }
    }

    /// Draw the windows given as (window, app, minimized), and say which have a live picture.
    fn drawn(st: &mut State, windows: &[(isize, &str, bool)]) -> Vec<isize> {
        out(st, windows).thumbs.iter().map(|t| t.0).collect()
    }
    fn out(st: &mut State, windows: &[(isize, &str, bool)]) -> Out {
        use windows::Win32::System::WinRT::*;
        // The compositor wants one on its thread.
        let queue = DispatcherQueueOptions { dwSize: size_of::<DispatcherQueueOptions>() as u32, threadType: DQTYPE_THREAD_CURRENT, apartmentType: DQTAT_COM_STA };
        let _queue = unsafe { CreateDispatcherQueueController(queue) }.unwrap();
        for &(hwnd, id, minimized) in windows {
            st.wins.push(smooth_platform::wins::Win { hwnd, title: "Files".into(), aumid: id.into(), exe: String::new(), pid: 1, minimized, monitor: 0 });
            st.owner.insert(hwnd, id.into());
            st.switch.push(hwnd);
        }
        let st = &*st;
        let ctx = Ctx { apps: 0, monitor: 0, w: 1920.0, h: 1080.0 };
        let (w, h) = size(st, ctx);
        let mut out = Out::default();
        let gfx = smooth_compose::Gfx::new().unwrap();
        gfx.offscreen(w.ceil() as u32, h.ceil() as u32, 1.0, |p| {
            p.inner(rect(0.0, 0.0, w, h), |p| {
                let mut ui = Ui::new(p, st, ctx);
                draw(&mut ui);
                out = ui.done();
            })
        })
        .unwrap();
        out
    }
    fn state() -> State {
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        State::new(Default::default(), look)
    }
    #[test]
    fn minimized_windows_have_a_picture_too() {
        assert_eq!(drawn(&mut state(), &[(1, "", false), (2, "", true)]), [1, 2]);
    }
    #[test]
    fn the_window_under_the_pointer_can_be_closed() {
        let mut st = state();
        st.pointed = Some(1);
        let is = out(&mut st, &[(1, "", false), (2, "", false)]).spots.into_iter().map(|s| s.act).collect::<Vec<_>>();
        assert!(matches!(is[..], [Act::Window(1), Act::Window(2), Act::CloseWindow(1)]), "the windows keep their places");
    }
    #[test]
    fn a_chosen_icon_is_shown_here_too() {
        let mut st = state();
        st.cfg.bar.icons.insert("a".into(), r"C:\a.png".into());
        drawn(&mut st, &[(1, "a", false), (2, "b", false)]);
        let mut asked: Vec<String> = st.wanted.borrow_mut().drain().collect();
        asked.sort();
        assert_eq!(asked, [r"C:\a.png", "a", "b"], "its own one as well, until the chosen one is there");
    }

    #[test]
    fn any_number_of_windows_fits_the_screen() {
        for (w, h) in [(1920.0, 1080.0), (1366.0, 768.0), (1080.0, 1920.0), (2560.0, 1440.0)] {
            let ctx = Ctx { apps: 0, monitor: 0, w, h };
            for n in 1..60 {
                let (cols, tw, th) = grid(n, ctx);
                assert!(cols as f32 * tw + 2.0 * PAD <= w && n.div_ceil(cols) as f32 * th + 2.0 * PAD <= h * 0.8, "{n} on {w}x{h}");
                assert!(tw > 40.0, "{n} on {w}x{h}: {tw}");
            }
        }
    }

    #[test]
    fn a_short_last_row_stands_in_the_middle() {
        let cells = |n, cols| (0..n).map(|i| cell(i, n, cols)).collect::<Vec<_>>();
        assert_eq!(cells(5, 3), [(0.0, 0.0), (1.0, 0.0), (2.0, 0.0), (0.5, 1.0), (1.5, 1.0)]);
        assert_eq!(cells(4, 2), [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0)]);
        assert_eq!(cells(1, 1), [(0.0, 0.0)]);
    }

    #[test]
    fn nine_windows_use_two_centered_rows_on_landscape_screens() {
        for (w, h) in [(1920.0, 1080.0), (1366.0, 768.0), (2560.0, 1440.0), (3840.0, 2160.0)] {
            let ctx = Ctx { apps: 0, monitor: 0, w, h };
            assert_eq!(grid(8, ctx).0, 4);
            let (cols, tw, th) = grid(9, ctx);
            assert_eq!(cols, 5);
            assert_eq!(cell(5, 9, cols), (0.5, 1.0));
            assert_eq!(cell(8, 9, cols), (3.5, 1.0));
            assert!(cols as f32 * tw + 2.0 * PAD <= w * 0.86 + 0.01);
            assert!(2.0 * th + 2.0 * PAD <= h * 0.74 + 0.01);
            assert_eq!(grid(10, ctx).0, 5);
        }
    }

    #[test]
    fn wide_rather_than_tall() {
        let ctx = Ctx { apps: 10, monitor: 1, w: 1920.0, h: 1080.0 };
        let cols = |n| grid(n, ctx).0;
        assert_eq!((cols(1), cols(2), cols(3), cols(4)), (1, 2, 3, 2));
        assert_eq!((cols(5), cols(6), cols(7), cols(8), cols(9)), (3, 3, 4, 4, 5));
    }
}
