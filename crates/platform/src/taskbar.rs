//! Hiding the Windows taskbar, and always being able to bring it back.
//!
//! Before anything is hidden the original state is written to a file. As long as that file
//! exists the taskbar is ours to restore: on exit, by the guard process, or on the next start.
use crate::util::data_dir;
use smooth_core::config::Edge;
use smooth_core::layout::Sides;
use std::cell::RefCell;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::sync::mpsc::{channel, RecvTimeoutError, Sender};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::Threading::GetCurrentProcessId;
use windows::Win32::UI::Accessibility::{SetWinEventHook, UnhookWinEvent, HWINEVENTHOOK};
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

fn note() -> PathBuf {
    data_dir().join("taskbar.txt")
}

/// Explorer's taskbars. The tray host of this app has the same class name and must not be touched.
pub fn explorer_bars() -> Vec<HWND> {
    let mut out = vec![];
    let explorer = crate::util::explorer();
    unsafe {
        for class in [w!("Shell_TrayWnd"), w!("Shell_SecondaryTrayWnd")] {
            let mut after = None;
            while let Ok(h) = FindWindowExW(None, after, class, None) {
                let mut pid = 0;
                GetWindowThreadProcessId(h, Some(&mut pid));
                if pid != GetCurrentProcessId() && crate::util::process_path(pid).is_some_and(|p| p.eq_ignore_ascii_case(&explorer)) {
                    out.push(h);
                }
                after = Some(h);
            }
        }
    }
    out
}

/// The taskbar of the main screen, which is another window after Explorer has started again; 0 while there is none.
pub fn main_bar() -> isize {
    explorer_bars().first().map_or(0, |h| h.0 as isize)
}

fn bar_class(name: &str) -> bool {
    matches!(name, "Shell_TrayWnd" | "Shell_SecondaryTrayWnd")
}

// Some shells have a Start HWND. Others draw it as part of the XAML taskbar. A
// composition bridge in a folder window or a separate Start menu must be left alone.
fn part_bar(h: HWND, name: &str) -> Option<HWND> {
    let button = matches!(name, "Start" | "StartButton" | "Button");
    if !button && !matches!(name, "Windows.UI.Composition.DesktopWindowContentBridge" | "Windows.UI.Input.InputSite.WindowClass") {
        return None;
    }
    unsafe {
        let root = GetAncestor(h, GA_ROOT);
        // A standalone Start button must be owned by this taskbar. Never guess by
        // title, screen position or the fact that a window belongs to Explorer.
        let bar = if root == h && button { GetWindow(h, GW_OWNER).ok()? } else { root };
        if bar == h || bar.is_invalid() || (name == "Button" && GetParent(h).ok() != Some(bar)) {
            return None;
        }
        let pid = crate::wins::pid(bar);
        (pid != 0 && pid == crate::wins::pid(h)).then_some(bar)
    }
}

/// Only called for a taskbar whose Explorer executable has been verified.
fn parts(bar: HWND) -> Vec<HWND> {
    unsafe extern "system" fn collect(h: HWND, p: LPARAM) -> BOOL {
        let out = unsafe { &mut *(p.0 as *mut Vec<HWND>) };
        out.push(h);
        TRUE
    }
    let mut out = Vec::new();
    unsafe {
        let _ = EnumChildWindows(Some(bar), Some(collect), LPARAM(&mut out as *mut Vec<HWND> as isize));
        for class in [w!("Start"), w!("StartButton"), w!("Button")] {
            let mut after = None;
            while let Ok(h) = FindWindowExW(None, after, class, None) {
                if GetWindow(h, GW_OWNER).ok() == Some(bar) {
                    out.push(h);
                }
                after = Some(h);
            }
        }
    }
    out.retain(|&h| part_bar(h, &crate::wins::class(h)) == Some(bar));
    out
}

// Commands of Explorer's taskbar. Microsoft does not document the numbers. The official ways look for the first taskbar and may find
// ours, or end in a message that no program can open this.
const RUN: usize = 401;
const SHOW_DESKTOP: usize = 407;

fn command(bar: HWND, id: usize) -> bool {
    unsafe { PostMessageW(Some(bar), WM_COMMAND, WPARAM(id), LPARAM(0)).is_ok() }
}
/// Hide all windows, or bring back those that were hidden. Explorer keeps track of them.
pub fn toggle_desktop() -> bool {
    explorer_bars().first().is_some_and(|b| command(*b, SHOW_DESKTOP))
}
/// Close the Start menu of Windows. The same would open it, so only for when it is open.
pub fn close_start() {
    if let Some(b) = explorer_bars().first() {
        let _ = unsafe { PostMessageW(Some(*b), WM_SYSCOMMAND, WPARAM(SC_TASKLIST as usize), LPARAM(0)) };
    }
}
/// Open the Start menu of Windows. A hidden taskbar may be deaf to the command, so the keys come first. Never both: the second
/// would close it again.
pub fn open_start() {
    if !crate::keys::busy() && crate::keys::ctrl_esc() {
        return;
    }
    if let Some(b) = explorer_bars().first() {
        let mut explorer = 0;
        unsafe { GetWindowThreadProcessId(*b, Some(&mut explorer)) };
        let _ = unsafe { AllowSetForegroundWindow(explorer) };
        close_start();
    }
}
/// Open the window that runs a command, and bring it to the front. Waits for it, so not for the interface.
pub fn run_dialog() -> bool {
    let Some(bar) = explorer_bars().first().copied() else { return false };
    let mut explorer = 0;
    unsafe { GetWindowThreadProcessId(bar, Some(&mut explorer)) };
    let dialogs = || {
        let (mut out, mut after) = (vec![], None);
        while let Ok(h) = unsafe { FindWindowExW(None, after, w!("#32770"), None) } {
            let mut pid = 0;
            unsafe { GetWindowThreadProcessId(h, Some(&mut pid)) };
            if pid == explorer && unsafe { IsWindowVisible(h) }.as_bool() {
                out.push(h);
            }
            after = Some(h);
        }
        out
    };
    let before = dialogs();
    if !command(bar, RUN) {
        return false;
    }
    for _ in 0..50 {
        std::thread::sleep(Duration::from_millis(20));
        if let Some(h) = dialogs().into_iter().find(|h| !before.contains(h)) {
            crate::util::foreground(h);
            return true;
        }
    }
    false
}

fn data(h: HWND) -> APPBARDATA {
    APPBARDATA { cbSize: size_of::<APPBARDATA>() as u32, hWnd: h, ..Default::default() }
}
/// The question goes through our own tray host, which hides the truth from everybody else. This shows it who asks.
pub const OURSELVES: isize = 0x536D_6F6F;
fn state() -> u32 {
    let mut d = data(HWND::default());
    d.lParam = LPARAM(OURSELVES);
    unsafe { SHAppBarMessage(ABM_GETSTATE, &mut d) as u32 }
}
/// A window that is maximised already does not ask by itself whether the taskbar still waits at the edge. To work out its
/// frame anew it has to.
pub fn look_again() {
    let flags = SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOOWNERZORDER | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS;
    for h in crate::wins::all() {
        unsafe {
            if IsZoomed(h).as_bool() {
                let _ = SetWindowPos(h, None, 0, 0, 0, 0, flags);
            }
        }
    }
}
fn set_state(state: u32) {
    if let Some(h) = explorer_bars().first() {
        let mut d = data(*h);
        d.lParam = LPARAM(state as isize);
        unsafe { SHAppBarMessage(ABM_SETSTATE, &mut d) };
    }
}

/// Whoever asks Explorer for something waits for its answer, and on some computers that takes very long. So a thread
/// of its own does the asking, one thing after the other, and the interface never stands still for it.
fn ask(what: impl FnOnce() + Send + 'static) {
    type Job = Box<dyn FnOnce() + Send>;
    static ASKER: OnceLock<Sender<Job>> = OnceLock::new();
    let asker = ASKER.get_or_init(|| {
        let (tx, rx) = channel::<Job>();
        crate::util::thread("taskbar", move || {
            for job in rx {
                job();
                let mut open = OPEN.lock().unwrap();
                *open = (open.0 - 1, Some(Instant::now()));
            }
        });
        tx
    });
    OPEN.lock().unwrap().0 += 1;
    let _ = asker.send(Box::new(what));
}
/// How many questions have no answer yet, and when the last answer came.
static OPEN: Mutex<(usize, Option<Instant>)> = Mutex::new((0, None));
/// Has Explorer done all it was asked for, and that long ago? Until then the room it keeps can still be the old one.
pub fn calm(time: Duration) -> bool {
    let open = OPEN.lock().unwrap();
    open.0 == 0 && open.1.is_none_or(|t| t.elapsed() >= time)
}
/// Wait until all that was asked so far is done, but not for longer than that.
pub fn finish(time: Duration) -> bool {
    let (tx, rx) = channel();
    ask(move || {
        let _ = tx.send(());
    });
    let since = Instant::now();
    loop {
        match rx.recv_timeout(Duration::from_millis(5)) {
            Ok(()) => return true,
            Err(RecvTimeoutError::Timeout) if since.elapsed() < time => unsafe {
                // Explorer may be waiting for one of our windows itself. This lets them answer, and nothing else.
                let _ = PeekMessageW(&mut MSG::default(), None, 0, 0, PM_NOREMOVE | PM_QS_SENDMESSAGE);
            },
            Err(_) => return false,
        }
    }
}

// Store only numeric properties on each Explorer HWND. The crash guard can read them, while destruction of
// that window automatically discards them. A replacement HWND never inherits an old screen's region or alpha.
const CLEAR: PCWSTR = w!("SmoothDesktop.Personal.Clear");
const KEY: PCWSTR = w!("SmoothDesktop.Personal.ColorKey");
const WAS_PLAIN: isize = 1;
const WAS_LAYERED: isize = 2;
const CLIP: PCWSTR = w!("SmoothDesktop.Personal.Clip");
const HIDDEN_PART: PCWSTR = w!("SmoothDesktop.Personal.HiddenPart");
const NO_REGION: isize = 1;
const HAD_RECT: isize = 2;
const BOUNDS: [PCWSTR; 4] = [w!("SmoothDesktop.Personal.L"), w!("SmoothDesktop.Personal.T"), w!("SmoothDesktop.Personal.R"), w!("SmoothDesktop.Personal.B")];

fn prop(h: HWND, name: PCWSTR) -> isize {
    unsafe { GetPropW(h, name).0 as isize }
}
fn remember(h: HWND, name: PCWSTR, n: isize) -> bool {
    unsafe { SetPropW(h, name, Some(HANDLE(n as _))).is_ok() }
}
fn forget(h: HWND, name: PCWSTR) {
    let _ = unsafe { RemovePropW(h, name) };
}
fn region(h: HWND) -> (GDI_REGION_TYPE, RECT) {
    let mut r = RECT::default();
    (unsafe { GetWindowRgnBox(h, &mut r) }, r)
}
fn set_rect(h: HWND, r: RECT) -> bool {
    unsafe {
        let rect = CreateRectRgnIndirect(&r);
        if rect.is_invalid() {
            return false;
        }
        // Ownership passes to USER32 only on success.
        if SetWindowRgn(h, Some(rect), true) != 0 {
            return true;
        }
        let _ = DeleteObject(rect.into());
        false
    }
}
fn forget_clip(h: HWND) {
    forget(h, CLIP);
    for name in BOUNDS {
        forget(h, name);
    }
}

/// Auto-hide still lets Explorer slide its window up on pointer contact. Keep that window alive for
/// Task View and keyboard layout switching, but give it no drawable or clickable pixels, even when
/// it moves back on screen. Leave nonrectangular third-party regions alone. Worker thread only.
fn clip(h: HWND) {
    let (kind, r) = region(h);
    if kind == NULLREGION {
        // Already clipped. Do not claim another program's empty region, or forget our saved bounds.
        return;
    }
    if prop(h, CLIP) != 0 {
        // Explorer supplied a fresh region, e.g. after a DPI or display change. Keep that one for exit.
        forget_clip(h);
    }
    let was = match kind {
        RGN_ERROR => NO_REGION,
        SIMPLEREGION => {
            // GDI region coordinates are signed 27-bit. Keep zero distinct from "property missing".
            for (name, value) in BOUNDS.into_iter().zip([r.left, r.top, r.right, r.bottom]) {
                if !remember(h, name, value as isize + BIAS) {
                    forget_clip(h);
                    return;
                }
            }
            HAD_RECT
        }
        _ => return,
    };
    if !remember(h, CLIP, was) || !set_rect(h, RECT::default()) {
        forget_clip(h);
    }
}
const BIAS: isize = 1 << 28;

fn unclip(h: HWND) -> bool {
    let was = prop(h, CLIP);
    if was == 0 {
        return true;
    }
    if region(h).0 == NULLREGION {
        let bounds = BOUNDS.map(|name| prop(h, name));
        let restored = if was == HAD_RECT && bounds.iter().all(|n| (1..2 * BIAS).contains(n)) {
            let [left, top, right, bottom] = bounds.map(|n| (n - BIAS) as i32);
            set_rect(h, RECT { left, top, right, bottom })
        } else {
            unsafe { SetWindowRgn(h, None, true) != 0 }
        };
        if !restored {
            return false;
        }
    }
    forget_clip(h);
    true
}

/// Out of sight: a window that is entirely see-through also lets the mouse through. To Windows it stays a window that is shown, and it has to.
/// Programs that change the keyboard layout stop working without a taskbar, and Explorer has nothing to show again.
/// Waits for Explorer.
fn clear(h: HWND) {
    unsafe {
        let style = GetWindowLongPtrW(h, GWL_EXSTYLE);
        let layered = style & WS_EX_LAYERED.0 as isize != 0;
        if prop(h, CLEAR) == 0 {
            let mut was = if layered { WAS_LAYERED } else { WAS_PLAIN };
            let (mut color, mut opacity, mut how) = (COLORREF(0), 255, LAYERED_WINDOW_ATTRIBUTES_FLAGS(0));
            if layered && GetLayeredWindowAttributes(h, Some(&mut color), Some(&mut opacity), Some(&mut how)).is_ok() {
                if how.contains(LWA_COLORKEY) && !remember(h, KEY, (color.0 & 0xffffff) as isize + 1) {
                    return;
                }
                was |= ((how.0 & 3) as isize) << 8 | (opacity as isize) << 16;
            }
            // Without the note nobody would make it solid again.
            if !remember(h, CLEAR, was) {
                forget(h, KEY);
                return;
            }
        } else if layered && alpha(h) == Some(0) {
            return;
        }
        if !layered {
            SetWindowLongPtrW(h, GWL_EXSTYLE, style | WS_EX_LAYERED.0 as isize);
        }
        if SetLayeredWindowAttributes(h, COLORREF(0), 0, LWA_ALPHA).is_err() {
            solid(h);
        }
    }
}
fn is_clear(h: HWND) -> bool {
    alpha(h) == Some(0)
}

// IsWindowVisible also tests all parents, including the bar we may just have
// hidden. Read the control's own visibility so we can restore exactly that.
fn part_visible(h: HWND) -> bool {
    unsafe { GetWindowLongW(h, GWL_STYLE) as u32 & WS_VISIBLE.0 != 0 }
}

fn part_exposed(h: HWND) -> bool {
    part_visible(h) || (prop(h, CLIP) != 0 && region(h).0 != NULLREGION)
}

fn show_part(h: HWND, show: bool) -> bool {
    // Change only visibility. Preserve the order of the XAML bridge and its input site.
    let flags = SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOOWNERZORDER | SWP_ASYNCWINDOWPOS;
    let how = if show { SWP_SHOWWINDOW } else { SWP_HIDEWINDOW };
    unsafe { SetWindowPos(h, None, 0, 0, 0, 0, flags | how) }.is_ok()
}

fn mask_part(h: HWND) {
    let visible = part_visible(h);
    // Keep Explorer's top-level window alive. Hide only its rendering surfaces,
    // without changing XAML's layering mode or taking ownership of an already
    // hidden control. The independently clipped region covers an asynchronous SHOW.
    if prop(h, HIDDEN_PART) == 0 && (!visible || !remember(h, HIDDEN_PART, 1)) {
        return;
    }
    if visible {
        show_part(h, false);
    }
    clip(h);
}

fn restore_part(h: HWND) -> bool {
    if prop(h, HIDDEN_PART) == 0 {
        return true;
    }
    let restored = unclip(h);
    // Always queue SHOW after HIDE, even if the other thread hasn't processed HIDE yet.
    if !show_part(h, true) || !restored {
        return false;
    }
    forget(h, HIDDEN_PART);
    true
}

/// Every taskbar that can be seen goes: at once, and see-through as soon as Explorer has answered. One that cannot be made so stays hidden.
fn clear_all() {
    for h in explorer_bars() {
        let fresh = unsafe { GetPropW(h, CLEAR).is_invalid() };
        cover_one(h);
        clip(h);
        clear(h);
        for part in parts(h) {
            mask_part(part);
        }
        if fresh && (is_clear(h) || region(h).0 == NULLREGION) && !unsafe { IsWindowVisible(h) }.as_bool() {
            let _ = unsafe { ShowWindowAsync(h, SW_SHOWNA) };
        }
    }
}
/// Not waiting: if Explorer hangs, the bar must not hang with it.
fn cover_one(h: HWND) -> bool {
    let clipped = region(h).0 == NULLREGION;
    let transparent = is_clear(h);
    let seen = !clipped && !transparent && unsafe { IsWindowVisible(h) }.as_bool();
    if seen {
        let _ = unsafe { ShowWindowAsync(h, SW_HIDE) };
    }
    // Either layer can be lost independently. Only retry layers previously applied successfully.
    seen || (!clipped && prop(h, CLIP) != 0) || (!transparent && prop(h, CLEAR) != 0)
}
pub(crate) fn alpha(h: HWND) -> Option<u8> {
    let (mut a, mut how) = (255, LAYERED_WINDOW_ATTRIBUTES_FLAGS(0));
    unsafe { GetLayeredWindowAttributes(h, None, Some(&mut a), Some(&mut how)) }.ok()?;
    how.contains(LWA_ALPHA).then_some(a)
}
/// Undo `clear`. What can be seen comes first and needs no answer.
fn solid(h: HWND) -> bool {
    unsafe {
        let was = prop(h, CLEAR);
        if was == 0 {
            return true;
        }
        let style = GetWindowLongPtrW(h, GWL_EXSTYLE);
        if style & WS_EX_LAYERED.0 as isize != 0 {
            let how = LAYERED_WINDOW_ATTRIBUTES_FLAGS(((was >> 8) & 3) as u32);
            let color = COLORREF(prop(h, KEY).saturating_sub(1).max(0) as u32);
            let (a, flags) = if how.0 == 0 { (255, LWA_ALPHA) } else { ((was >> 16) as u8, how) };
            if SetLayeredWindowAttributes(h, color, a, flags).is_err() && was != WAS_PLAIN && alpha(h) == Some(0) {
                return false;
            }
        }
        if was == WAS_PLAIN {
            SetWindowLongPtrW(h, GWL_EXSTYLE, style & !(WS_EX_LAYERED.0 as isize));
            if GetWindowLongPtrW(h, GWL_EXSTYLE) & WS_EX_LAYERED.0 as isize != 0 {
                return false;
            }
        }
        forget(h, CLEAR);
        forget(h, KEY);
        true
    }
}

/// It is not ours, or is being given back, so nobody may hide it again. A copy that never took it leaves it alone, even
/// if there is a note of another one.
static RETURNED: AtomicBool = AtomicBool::new(true);
static REPAIR_PENDING: AtomicBool = AtomicBool::new(false);

// Observe movement on the actual taskbar threads. SHOW and UNCLOAKED also need to
// catch a new XAML thread, so listen for those two events across its Explorer PID.
// The UI thread that registered these hooks must never wait for Explorer's layout.
type Watch = (u32, u32, u32, u32);
thread_local! {
    static WATCHES: RefCell<Vec<(Watch, HWINEVENTHOOK)>> = const { RefCell::new(Vec::new()) };
}
unsafe extern "system" fn moved(_: HWINEVENTHOOK, event: u32, h: HWND, obj: i32, child: i32, _: u32, _: u32) {
    if obj != OBJID_WINDOW.0 || child != 0 || h.is_invalid() || RETURNED.load(SeqCst) {
        return;
    }
    let class = crate::wins::class(h);
    let reveal = matches!(event, EVENT_OBJECT_SHOW | EVENT_OBJECT_UNCLOAKED);
    let check = if bar_class(&class) {
        cover_one(h) || reveal
    } else if matches!(class.as_str(), "MultitaskingViewFrame" | "XamlExplorerHostIslandWindow") {
        reveal
    } else {
        part_bar(h, &class).is_some_and(|bar| bar_class(&crate::wins::class(bar))) && part_exposed(h)
    };
    if check {
        repair();
    }
}
fn watch(on: bool) {
    let mut wanted = Vec::new();
    if on {
        for bar in explorer_bars() {
            let pid = crate::wins::pid(bar);
            if pid == 0 {
                continue;
            }
            for event in [EVENT_OBJECT_SHOW, EVENT_OBJECT_UNCLOAKED] {
                wanted.push((pid, 0, event, event));
            }
            for h in std::iter::once(bar).chain(parts(bar)) {
                let id = unsafe { GetWindowThreadProcessId(h, None) };
                if id != 0 {
                    wanted.push((pid, id, EVENT_OBJECT_STATECHANGE, EVENT_OBJECT_LOCATIONCHANGE));
                }
            }
        }
    }
    WATCHES.with_borrow_mut(|hooks| unsafe {
        hooks.retain(|(id, hook)| {
            if wanted.contains(id) {
                true
            } else {
                let _ = UnhookWinEvent(*hook);
                false
            }
        });
        for id @ (pid, tid, first, last) in wanted {
            if !hooks.iter().any(|(known, _)| *known == id) {
                let hook = SetWinEventHook(first, last, None, Some(moved), pid, tid, WINEVENT_OUTOFCONTEXT);
                if !hook.is_invalid() {
                    hooks.push((id, hook));
                }
            }
        }
    });
}
fn repair() {
    if !REPAIR_PENDING.swap(true, SeqCst) {
        ask(|| {
            // A new child can be shown while an earlier pass is still waiting
            // for Explorer. Coalesce queued requests without losing that reveal.
            REPAIR_PENDING.store(false, SeqCst);
            if !RETURNED.load(SeqCst) && hidden() {
                clear_all();
            }
        });
    }
}

pub fn hidden() -> bool {
    note().exists()
}
pub fn hide() {
    watch(true);
    ask(|| {
        let state = (!hidden()).then(state);
        if state.is_some_and(|s| smooth_core::store::write_atomic(&note(), s.to_string().as_bytes()).is_err()) {
            return;
        }
        RETURNED.store(false, SeqCst);
        // Out of sight first: that needs no answer.
        for h in explorer_bars() {
            cover_one(h);
        }
        clear_all();
        set_state(ABS_AUTOHIDE);
        clear_all();
    });
}
/// Hide what Explorer has made anew, such as the taskbar of another screen.
pub fn cover() {
    if RETURNED.load(SeqCst) || !hidden() {
        return;
    }
    if explorer_bars().into_iter().filter(|h| cover_one(*h) || parts(*h).into_iter().any(part_exposed)).count() > 0 {
        repair();
    }
}
/// After Explorer restarted: its new taskbar knows nothing of the old one.
pub fn cover_again() {
    if !RETURNED.load(SeqCst) {
        watch(true);
    }
    cover();
    ask(|| {
        if !RETURNED.load(SeqCst) && hidden() {
            clear_all();
            // Being told makes Explorer arrange its taskbars anew, and it may show one of them again over that.
            if state() & ABS_AUTOHIDE == 0 {
                set_state(ABS_AUTOHIDE);
                clear_all();
            }
        }
    });
}
/// Put everything back, without waiting for Explorer longer than that. The guard does what is not done by then.
pub fn give_back(time: Duration) {
    watch(false);
    ask(restore);
    if !time.is_zero() {
        finish(time);
    }
}
/// Put everything back. Safe to call at any time, from any process, but it waits for Explorer.
pub fn restore() {
    // An Explorer restart can leave no bars to enumerate. A later SHOW must not take them again
    // when replacement has already been disabled, even if the recovery note is still needed.
    RETURNED.store(true, SeqCst);
    crate::tray::return_tasks();
    let Ok(t) = std::fs::read_to_string(note()) else { return };
    let bars = explorer_bars();
    if bars.is_empty() {
        // Explorer is not running; it will start with a visible taskbar and the note stays for later.
        return;
    }
    let show = || {
        for h in &bars {
            unsafe {
                let _ = ShowWindowAsync(*h, SW_SHOWNA);
            }
        }
    };
    show();
    let mut restored = true;
    for &h in &bars {
        for part in parts(h) {
            restored &= restore_part(part);
        }
        // Unclip even when a layer could not be restored. Keep the recovery note for the guard to retry.
        restored &= solid(h);
        restored &= unclip(h);
    }
    let state = t.trim().parse().unwrap_or(ABS_ALWAYSONTOP);
    set_state(state);
    // Not before Explorer has answered. If it never does, there still is something for the guard to go by.
    if restored {
        let _ = std::fs::remove_file(note());
    }
    if state & ABS_AUTOHIDE != 0 {
        // It hid itself before, too, so the room is the same, but now it does wait at the edge.
        look_again();
    }
    // Another copy that is still running may have hidden it in the meantime.
    show();
}

/// A taskbar that hides itself can come back stuck in view, until the pointer passes over it.
/// Called once things have calmed down after `restore`.
pub fn settle() {
    let stuck = || unsafe {
        let mut p = POINT::default();
        let _ = GetCursorPos(&mut p);
        explorer_bars().into_iter().any(|h| {
            let mut r = RECT::default();
            let mut m = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
            let ok = IsWindowVisible(h).as_bool() && GetWindowRect(h, &mut r).is_ok() && GetMonitorInfoW(MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST), &mut m).as_bool();
            let s = m.rcMonitor;
            let inside = (r.right.min(s.right) - r.left.max(s.left)).max(0) * (r.bottom.min(s.bottom) - r.top.max(s.top)).max(0);
            // In use, or meant to be there: not stuck.
            ok && inside * 2 > (r.right - r.left) * (r.bottom - r.top) && !PtInRect(&r, p).as_bool()
        })
    };
    let state = state();
    if state & ABS_AUTOHIDE != 0 && !hidden() && stuck() {
        set_state(ABS_ALWAYSONTOP);
        set_state(state);
    }
}

/// The part of `m` along an edge, that many pixels deep.
pub fn strip_rect(m: &crate::util::Monitor, edge: Edge, deep: i32) -> RECT {
    let (d, all) = (deep.max(0), RECT { left: m.x, top: m.y, right: m.x + m.w, bottom: m.y + m.h });
    match edge {
        Edge::Bottom => RECT { top: all.bottom - d, ..all },
        Edge::Top => RECT { bottom: all.top + d, ..all },
        Edge::Left => RECT { right: all.left + d, ..all },
        Edge::Right => RECT { left: all.right - d, ..all },
    }
}

const EDGES: [Edge; 4] = [Edge::Bottom, Edge::Top, Edge::Left, Edge::Right];
pub fn uncovered(work: (i32, i32, i32, i32), m: &crate::util::Monitor, edge: Edge, deep: i32, gap: i32) -> bool {
    EDGES.iter().any(|e| strip_uncovered(work, m, *e, if *e == edge { deep } else { gap }))
}

/// Whether `work` (`left, top, right, bottom`) still overlaps the reserved edge strip.
pub fn strip_uncovered(work: (i32, i32, i32, i32), m: &crate::util::Monitor, edge: Edge, deep: i32) -> bool {
    let s = strip_rect(m, edge, deep);
    deep > 0
        && match edge {
            Edge::Bottom => work.3 > s.top,
            Edge::Top => work.1 < s.bottom,
            Edge::Left => work.0 < s.right,
            Edge::Right => work.2 > s.left,
        }
}

/// Current work area of `monitor` as `(left, top, right, bottom)`.
pub fn work_area(monitor: isize) -> Option<(i32, i32, i32, i32)> {
    let mut info = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
    unsafe { GetMonitorInfoW(HMONITOR(monitor as _), &mut info).as_bool() }.then(|| {
        let r = info.rcWork;
        (r.left, r.top, r.right, r.bottom)
    })
}

/// The room for windows on every screen.
#[derive(Clone, Debug, PartialEq)]
pub struct Rooms(Vec<(isize, Sides)>);
impl Rooms {
    pub fn now() -> Rooms {
        Rooms(crate::util::monitors().iter().filter_map(|m| work_area(m.id).map(|(l, t, r, b)| (m.id, [l, t, r, b]))).collect())
    }
    /// Take what is maximised along to the room there is now.
    pub fn follow(&mut self) {
        let old = std::mem::replace(self, Rooms::now());
        let was = |m: isize| old.0.iter().find(|x| x.0 == m);
        crate::wins::follow(&self.0.iter().filter_map(|(m, new)| Some((*m, was(*m)?.1, *new))).collect::<Vec<_>>());
    }
    /// The same at the end, when nobody is there any more to tell when the room has changed.
    pub fn follow_soon(mut self) {
        let since = Instant::now();
        while Rooms::now() == self {
            if since.elapsed() > Duration::from_millis(600) {
                return;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        // One screen after the other gets its room back.
        for _ in 0..3 {
            self.follow();
            std::thread::sleep(Duration::from_millis(60));
        }
    }
}

/// Reserves a strip along the screen edge, so maximised windows do not go under the bar.
pub struct Strip {
    hwnd: isize,
    // One invisible appbar window per other edge, only while the gap is enabled.
    sides: Vec<isize>,
}
impl Strip {
    pub fn new(hwnd: isize, message: u32) -> Strip {
        ask(move || {
            let mut d = data(crate::util::hwnd(hwnd));
            d.uCallbackMessage = message;
            unsafe { SHAppBarMessage(ABM_NEW, &mut d) };
        });
        Strip { hwnd, sides: vec![] }
    }
    pub fn set(&mut self, m: &crate::util::Monitor, edge: Edge, deep: i32, gap: i32) {
        Self::place(self.hwnd, edge, strip_rect(m, edge, deep));
        if gap <= 0 {
            return self.clear_sides();
        }
        while self.sides.len() < EDGES.len() - 1 {
            let Ok(side) = (unsafe { CreateWindowExW(WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, w!("STATIC"), None, WS_POPUP, 0, 0, 0, 0, None, None, None, None) }) else { break };
            let h = side.0 as isize;
            self.sides.push(h);
            ask(move || unsafe { SHAppBarMessage(ABM_NEW, &mut data(crate::util::hwnd(h))); });
        }
        for (&h, e) in self.sides.iter().zip(EDGES.into_iter().filter(|e| *e != edge)) {
            Self::place(h, e, strip_rect(m, e, gap));
        }
    }
    fn clear_sides(&mut self) {
        for h in self.sides.drain(..) {
            ask(move || unsafe {
                let hwnd = crate::util::hwnd(h);
                SHAppBarMessage(ABM_REMOVE, &mut data(hwnd));
                // Destruction belongs to the thread that created it.
                let _ = PostMessageW(Some(hwnd), WM_CLOSE, WPARAM(0), LPARAM(0));
            });
        }
    }
    fn place(hwnd: isize, edge: Edge, rc: RECT) {
        let edge = match edge {
            Edge::Bottom => ABE_BOTTOM,
            Edge::Top => ABE_TOP,
            Edge::Left => ABE_LEFT,
            Edge::Right => ABE_RIGHT,
        };
        ask(move || {
            let mut d = data(crate::util::hwnd(hwnd));
            d.uEdge = edge;
            d.rc = rc;
            // No ABM_QUERYPOS: the bar's place is fixed, only the reservation matters.
            unsafe { SHAppBarMessage(ABM_SETPOS, &mut d) };
        });
    }
}
impl Drop for Strip {
    fn drop(&mut self) {
        self.clear_sides();
        let h = self.hwnd;
        ask(move || {
            unsafe { SHAppBarMessage(ABM_REMOVE, &mut data(crate::util::hwnd(h))) };
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "shows the real desktop twice, run with Smooth replacing the taskbar"]
    fn show_desktop_minimizes_and_restores_a_window() {
        unsafe {
            let h = CreateWindowExW(WS_EX_APPWINDOW, w!("STATIC"), w!("Smooth test"), WS_OVERLAPPEDWINDOW | WS_VISIBLE, 80, 80, 240, 100, None, None, None, None).unwrap();
            let settle = || {
                let until = Instant::now() + Duration::from_millis(800);
                while Instant::now() < until {
                    let mut msg = MSG::default();
                    while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                        DispatchMessageW(&msg);
                    }
                    std::thread::sleep(Duration::from_millis(10));
                }
            };
            settle();
            for minimized in [true, false] {
                assert!(toggle_desktop());
                settle();
                assert_eq!(IsIconic(h).as_bool(), minimized);
            }
            DestroyWindow(h).unwrap();
        }
    }

    #[test]
    fn it_is_not_calm_before_every_question_has_its_answer() {
        let (go, wait) = channel::<()>();
        for _ in 0..2 {
            ask(|| {});
        }
        ask(move || _ = wait.recv());
        assert!(!finish(Duration::from_millis(30)) && !calm(Duration::ZERO));
        go.send(()).unwrap();
        assert!(finish(Duration::from_secs(5)));
        let until = Instant::now() + Duration::from_secs(5);
        while !calm(Duration::ZERO) {
            assert!(Instant::now() < until);
            std::thread::sleep(Duration::from_millis(1));
        }
        assert!(!calm(Duration::from_secs(600)), "only just");
    }
    #[test]
    fn a_window_made_clear_can_be_put_back() {
        unsafe {
            for ex in [WS_EX_TOOLWINDOW, WS_EX_TOOLWINDOW | WS_EX_LAYERED] {
                let h = CreateWindowExW(ex, w!("STATIC"), None, WS_POPUP, 0, 0, 10, 10, None, None, None, None).unwrap();
                let before = GetWindowLongPtrW(h, GWL_EXSTYLE);
                // Twice changes nothing, and does not forget what it was like.
                for _ in 0..2 {
                    clear(h);
                    assert_eq!(alpha(h), Some(0));
                }
                solid(h);
                assert_eq!(GetWindowLongPtrW(h, GWL_EXSTYLE), before);
                assert!(alpha(h).is_none_or(|a| a == 255) && GetPropW(h, CLEAR).is_invalid());
                DestroyWindow(h).unwrap();
            }
        }
    }
    // Use disposable windows. None of these tests touches a user's taskbar.
    #[test]
    fn edge_guard_finds_an_independent_start_surface_and_preserves_hidden_controls() {
        unsafe {
            let root = || CreateWindowExW(WS_EX_TOOLWINDOW, w!("STATIC"), None, WS_POPUP, 0, 0, 400, 50, None, None, None, None).unwrap();
            let child = |h, class, style| CreateWindowExW(WINDOW_EX_STYLE::default(), class, None, WS_CHILD | style, 0, 0, 40, 40, Some(h), None, None, None).unwrap();
            let (bar, folder) = (root(), root());
            let start = child(bar, w!("Button"), WS_VISIBLE);
            let hidden = child(bar, w!("Button"), WINDOW_STYLE::default());
            let other = child(bar, w!("STATIC"), WS_VISIBLE);
            let nested = child(other, w!("Button"), WS_VISIBLE);
            let outside = child(folder, w!("Button"), WS_VISIBLE);
            let targets = parts(bar);
            assert!(targets.contains(&start) && targets.contains(&hidden));
            assert!([other, nested, outside].iter().all(|h| !targets.contains(h)));
            assert_eq!(part_bar(nested, "Windows.UI.Composition.DesktopWindowContentBridge"), Some(bar));
            assert_eq!(part_bar(nested, "Windows.UI.Input.InputSite.WindowClass"), Some(bar));
            assert_eq!(part_bar(nested, "Windows.UI.Core.CoreWindow"), None);
            // The outer bar is hidden. The child still has its own WS_VISIBLE bit.
            assert!(!IsWindowVisible(start).as_bool() && part_visible(start));
            for h in targets {
                mask_part(h);
            }
            assert_eq!(prop(start, HIDDEN_PART), 1);
            assert_eq!(region(start).0, NULLREGION);
            assert!(!part_visible(start));
            assert_eq!(prop(hidden, HIDDEN_PART), 0);
            assert_eq!(region(hidden).0, RGN_ERROR);
            // A transition discarded just the child clip, with no change to the host.
            assert_ne!(SetWindowRgn(start, None, true), 0);
            assert!(part_exposed(start));
            mask_part(start);
            assert_eq!(region(start).0, NULLREGION);
            // A second transition explicitly shows the control without moving the parent.
            let _ = ShowWindow(start, SW_SHOWNA);
            assert!(part_exposed(start));
            mask_part(start);
            assert!(!part_visible(start));
            for h in parts(bar) {
                assert!(restore_part(h) && restore_part(h));
            }
            assert!(part_visible(start) && !part_visible(hidden));
            assert_eq!(region(start).0, RGN_ERROR);
            assert_eq!(prop(start, HIDDEN_PART), 0);
            DestroyWindow(folder).unwrap();
            DestroyWindow(bar).unwrap();
        }
    }

    #[test]
    fn edge_guard_survives_a_reveal_and_restores_the_original_window() {
        unsafe {
            let h = CreateWindowExW(WS_EX_TOOLWINDOW, w!("STATIC"), None, WS_POPUP, 0, 0, 400, 50, None, None, None, None).unwrap();
            assert_eq!(region(h).0, RGN_ERROR);
            clip(h);
            clear(h);
            assert_eq!(prop(h, CLIP), NO_REGION);
            assert_eq!(region(h).0, NULLREGION);
            // Explorer moved the window and reset its region without sending SHOW. Alpha still reads zero.
            assert_ne!(SetWindowRgn(h, None, true), 0);
            assert_eq!(alpha(h), Some(0));
            assert!(cover_one(h));
            clip(h);
            assert_eq!(region(h).0, NULLREGION);
            assert!(!cover_one(h));
            assert!(solid(h) && unclip(h));
            assert_eq!(region(h).0, RGN_ERROR);
            assert_eq!(prop(h, CLIP), 0);
            assert!(unclip(h) && solid(h));
            DestroyWindow(h).unwrap();
        }
    }
    #[test]
    fn the_guard_can_recover_rectangle_and_transparency_from_window_properties_alone() {
        unsafe {
            let h = CreateWindowExW(WS_EX_TOOLWINDOW | WS_EX_LAYERED, w!("STATIC"), None, WS_POPUP, 0, 0, 400, 50, None, None, None, None).unwrap();
            let original = RECT { left: -4, top: 0, right: 388, bottom: 42 };
            let flags = LWA_ALPHA | LWA_COLORKEY;
            SetLayeredWindowAttributes(h, COLORREF(0x123456), 177, flags).unwrap();
            assert!(set_rect(h, original));
            for _ in 0..2 {
                clip(h);
                clear(h);
                assert_eq!(region(h).0, NULLREGION);
                assert_eq!(alpha(h), Some(0));
            }
            assert!(solid(h) && unclip(h));
            let (mut color, mut opacity, mut how) = (COLORREF(0), 0, LAYERED_WINDOW_ATTRIBUTES_FLAGS(0));
            GetLayeredWindowAttributes(h, Some(&mut color), Some(&mut opacity), Some(&mut how)).unwrap();
            assert_eq!((color, opacity, how), (COLORREF(0x123456), 177, flags));
            assert_eq!(region(h), (SIMPLEREGION, original));
            assert!(BOUNDS.into_iter().chain([KEY, CLEAR, CLIP]).all(|name| prop(h, name) == 0));
            DestroyWindow(h).unwrap();
        }
    }
    #[test]
    fn no_ownership_of_an_existing_empty_or_complex_region() {
        unsafe {
            let h = CreateWindowExW(WS_EX_TOOLWINDOW, w!("STATIC"), None, WS_POPUP, 0, 0, 400, 50, None, None, None, None).unwrap();
            assert!(set_rect(h, RECT::default()));
            clip(h);
            assert!(unclip(h));
            assert_eq!(region(h).0, NULLREGION);
            let round = CreateRoundRectRgn(0, 0, 400, 50, 20, 20);
            assert_ne!(SetWindowRgn(h, Some(round), true), 0);
            assert_eq!(region(h).0, COMPLEXREGION);
            clip(h);
            assert_eq!(prop(h, CLIP), 0);
            assert!(unclip(h));
            assert_eq!(region(h).0, COMPLEXREGION);
            DestroyWindow(h).unwrap();
        }
    }
    #[test]
    fn a_strip_lies_along_its_edge_and_is_known_when_it_is_lost() {
        let m = crate::util::Monitor { id: 1, name: String::new(), x: -1920, y: 120, w: 1920, h: 1200, scale: 1.0, primary: false };
        let all = (-1920, 120, 0, 1320);
        assert!(!uncovered((-1912, 128, -8, 1260), &m, Edge::Bottom, 60, 8));
        assert!(uncovered((-1920, 128, -8, 1260), &m, Edge::Bottom, 60, 8));
        assert!(!uncovered((-1920, 120, 0, 1260), &m, Edge::Bottom, 60, 0));
        // The strip, the work area with just that taken off, and one where another bar took more.
        for (edge, strip, exact, more) in [
            (Edge::Bottom, (-1920, 1260, 0, 1320), (-1920, 120, 0, 1260), (-1920, 120, 0, 1200)),
            (Edge::Top, (-1920, 120, 0, 180), (-1920, 180, 0, 1320), (-1920, 220, 0, 1320)),
            (Edge::Left, (-1920, 120, -1860, 1320), (-1860, 120, 0, 1320), (-1800, 120, 0, 1320)),
            (Edge::Right, (-60, 120, 0, 1320), (-1920, 120, -60, 1320), (-1920, 120, -100, 1320)),
        ] {
            let r = strip_rect(&m, edge, 60);
            assert_eq!((r.left, r.top, r.right, r.bottom), strip, "{edge:?}");
            assert_eq!([all, exact, more].map(|w| strip_uncovered(w, &m, edge, 60)), [true, false, false], "{edge:?}");
            assert!(!strip_uncovered(all, &m, edge, 0), "nothing was asked for");
            // What somebody else takes at another edge does not count.
            let other = if edge.upright() { (all.0, 200, all.2, 1300) } else { (-1800, all.1, -100, all.3) };
            assert!(strip_uncovered(other, &m, edge, 60), "{edge:?}");
        }
    }
    #[test]
    #[ignore = "opens a window of Windows for a moment"]
    fn the_run_window_comes_to_the_front() {
        assert!(run_dialog());
        std::thread::sleep(Duration::from_millis(200));
        unsafe {
            let h = GetForegroundWindow();
            let mut name = [0; 20];
            let n = GetClassNameW(h, &mut name) as usize;
            assert_eq!(String::from_utf16_lossy(&name[..n]), "#32770");
            PostMessageW(Some(h), WM_CLOSE, WPARAM(0), LPARAM(0)).unwrap();
        }
    }
    #[test]
    fn nobody_waits_for_an_explorer_that_does_not_answer() {
        let (tx, rx) = channel::<()>();
        let (done, order) = channel();
        let first = done.clone();
        ask(move || {
            let _ = rx.recv();
            let _ = first.send(1);
        });
        ask(move || {
            let _ = done.send(2);
        });
        assert!(!finish(Duration::from_millis(30)), "it is still busy, and we go on");
        drop(tx);
        assert!(finish(Duration::from_secs(5)));
        assert_eq!(order.iter().collect::<Vec<_>>(), [1, 2]);
    }
}
