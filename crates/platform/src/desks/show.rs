//! Show the desktop without asking a hidden Explorer taskbar to raise the shell.
//! Only normal application windows take part. Never move or hide the desktop itself.
use crate::{util, wins};
use std::collections::HashMap;
use std::sync::{mpsc, OnceLock};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED};
use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_INPROC_SERVER};
use windows::Win32::UI::Input::KeyboardAndMouse::IsWindowEnabled;
use windows::Win32::UI::Shell::{IVirtualDesktopManager, VirtualDesktopManager};
use windows::Win32::UI::WindowsAndMessaging::*;

/// Serialize fast presses, including presses from the bar. The UI and the key hook
/// never wait for another process to handle a minimize or restore.
pub fn toggle(desks: &super::Desks, allow_restore: bool) -> bool {
    static WORK: OnceLock<mpsc::Sender<(String, bool)>> = OnceLock::new();
    let tx = WORK.get_or_init(|| {
        let (tx, rx) = mpsc::channel::<(String, bool)>();
        util::thread("show-desktop", move || {
            let mut history = HashMap::<String, Batch>::new();
            for (requested, restore) in rx {
                let now = super::read();
                history.retain(|id, _| now.all.iter().any(|d| &d.id == id));
                let here = &now.all[now.shown].id;
                // A shortcut queued before a desktop switch must not minimize the new desktop.
                if !requested.is_empty() && &requested != here {
                    continue;
                }
                let desktop = Desktop { own_pid: std::process::id(), manager: unsafe { CoCreateInstance(&VirtualDesktopManager, None, CLSCTX_INPROC_SERVER) }.ok() };
                history.entry(here.clone()).or_default().press(&desktop, wins::all(), restore);
            }
        });
        tx
    });
    tx.send((desks.all[desks.shown].id.clone(), allow_restore)).is_ok()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Window {
    handle: isize,
    pid: u32,
    thread: u32,
}

impl Window {
    fn identify(h: HWND) -> Self {
        let mut pid = 0;
        let thread = unsafe { GetWindowThreadProcessId(h, Some(&mut pid)) };
        Self { handle: util::id(h), pid, thread }
    }

    fn hwnd(self) -> HWND {
        util::hwnd(self.handle)
    }

    fn iconic(self) -> bool {
        unsafe { IsIconic(self.hwnd()).as_bool() }
    }
}

struct Desktop {
    own_pid: u32,
    manager: Option<IVirtualDesktopManager>,
}

fn ordinary(style: WINDOW_STYLE, ex: WINDOW_EX_STYLE) -> bool {
    // In particular, a named, borderless wallpaper or desktop organizer can
    // look like a taskbar app. Require the window to advertise minimization.
    style.contains(WS_MINIMIZEBOX) && !style.contains(WS_CHILD) && !ex.contains(WS_EX_TOOLWINDOW) && !ex.contains(WS_EX_NOACTIVATE) && !ex.contains(WS_EX_TRANSPARENT)
}

impl Desktop {
    fn eligible(&self, w: Window) -> bool {
        let h = w.hwnd();
        unsafe {
            if w.pid == 0 || w.pid == self.own_pid || h == GetShellWindow() || h == GetDesktopWindow() || !IsWindowVisible(h).as_bool() {
                return false;
            }
            let style = WINDOW_STYLE(GetWindowLongW(h, GWL_STYLE) as u32);
            let ex = WINDOW_EX_STYLE(GetWindowLongW(h, GWL_EXSTYLE) as u32);
            if !ordinary(style, ex) || !IsWindowEnabled(h).as_bool() || IsHungAppWindow(h).as_bool() {
                return false;
            }
            // Do not use the user's "show windows from every desktop" taskbar preference here.
            let mut cloak = 0u32;
            if DwmGetWindowAttribute(h, DWMWA_CLOAKED, &mut cloak as *mut _ as _, 4).is_err() || cloak != 0 {
                return false;
            }
            if self.manager.as_ref().is_some_and(|d| !d.IsWindowOnCurrentVirtualDesktop(h).is_ok_and(|here| here.as_bool())) {
                return false;
            }
            wins::stays(w.handle) && !wins::shell_overlay(w.handle) && GetWindowTextLengthW(h) > 0 && Window::identify(h) == w
        }
    }

    fn change(&self, w: Window, cmd: SHOW_WINDOW_CMD) -> bool {
        // Recheck ownership, desktop, tray visibility and state immediately before dispatch.
        let restore = cmd != SW_MINIMIZE;
        if !self.eligible(w) || w.iconic() != restore {
            return false;
        }
        unsafe {
            if ShowWindowAsync(w.hwnd(), cmd).as_bool() {
                return true;
            }
            let sc = if restore { SC_RESTORE } else { SC_MINIMIZE };
            PostMessageW(Some(w.hwnd()), WM_SYSCOMMAND, WPARAM(sc as usize), LPARAM(0)).is_ok()
        }
    }
}

#[derive(Default)]
struct Batch {
    // Foreground first, and whether it was maximized before minimizing.
    hidden: Vec<(Window, bool)>,
    stayed: Vec<Window>,
}

impl Batch {
    fn restoring(&self, open: &[Window]) -> bool {
        !self.hidden.is_empty() && open.iter().all(|w| self.stayed.contains(w))
    }

    fn press(&mut self, desktop: &Desktop, windows: Vec<HWND>, allow_restore: bool) {
        let open: Vec<_> = windows.into_iter().map(Window::identify).filter(|w| !w.iconic() && desktop.eligible(*w)).collect();
        if self.restoring(&open) {
            // Hovering the edge while dragging a file only ever reveals the desktop.
            if !allow_restore {
                return;
            }
            // Back to front. Never resurrect an app that was minimized before Win+D.
            let mut back = Vec::new();
            for (w, maximized) in self.hidden.drain(..).rev() {
                if desktop.change(w, if maximized { SW_SHOWMAXIMIZED } else { SW_RESTORE }) {
                    back.push(w);
                }
            }
            settle(back.iter().copied(), false);
            self.stayed.clear();
            return;
        }
        self.hidden.clear();
        self.stayed.clear();
        for &w in &open {
            let maximized = unsafe { IsZoomed(w.hwnd()).as_bool() };
            if desktop.change(w, SW_MINIMIZE) {
                self.hidden.push((w, maximized));
            }
        }
        settle(self.hidden.iter().map(|&(w, _)| w), true);
        self.hidden.retain(|(w, _)| w.iconic() && Window::identify(w.hwnd()) == *w);
        // If one app refuses minimization it must not prevent restoring the others.
        self.stayed = open.into_iter().filter(|w| !w.iconic()).collect();
    }
}

/// One deadline for all windows, never a timeout per app.
fn settle(windows: impl Iterator<Item = Window> + Clone, iconic: bool) {
    let until = Instant::now() + Duration::from_millis(180);
    while Instant::now() < until && windows.clone().any(|w| w.iconic() != iconic && Window::identify(w.hwnd()) == w) {
        // In the isolated Windows test our thread also owns the test windows.
        #[cfg(test)]
        unsafe {
            let mut msg = MSG::default();
            while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                DispatchMessageW(&msg);
            }
        }
        std::thread::sleep(Duration::from_millis(8));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::core::w;

    #[test]
    fn leave_wallpaper_tool_windows_and_click_through_overlays_alone() {
        assert!(ordinary(WS_OVERLAPPEDWINDOW, WS_EX_APPWINDOW));
        assert!(!ordinary(WS_POPUP | WS_VISIBLE, WS_EX_APPWINDOW));
        assert!(!ordinary(WS_OVERLAPPEDWINDOW | WS_CHILD, WS_EX_APPWINDOW));
        for ex in [WS_EX_TOOLWINDOW, WS_EX_NOACTIVATE, WS_EX_LAYERED | WS_EX_TRANSPARENT] {
            assert!(!ordinary(WS_OVERLAPPEDWINDOW, ex | WS_EX_APPWINDOW));
        }
    }

    #[test]
    fn a_stubborn_window_does_not_block_restore_but_a_new_window_starts_a_new_batch() {
        let first = Window { handle: 77, pid: 5, thread: 15 };
        let stayed = Window { handle: 88, ..first };
        let batch = Batch { hidden: vec![(first, true)], stayed: vec![stayed] };
        assert!(batch.restoring(&[]));
        assert!(batch.restoring(&[stayed]));
        assert!(!batch.restoring(&[first, stayed]));
        assert!(!batch.restoring(&[Window { pid: 7, ..stayed }]));
        assert!(!batch.restoring(&[Window { thread: 30, ..stayed }]));
        assert!(!Batch::default().restoring(&[]));
    }

    #[test]
    fn only_restore_windows_minimized_by_this_press() {
        // Restrict the entire test to these private HWNDs. Never enumerate the runner's desktop.
        unsafe {
            let make = |ex| CreateWindowExW(ex, w!("STATIC"), w!("Desktop test"), WS_OVERLAPPEDWINDOW | WS_VISIBLE, -2000, -2000, 220, 140, None, None, None, None).unwrap();
            let (app, old, tool) = (make(WS_EX_APPWINDOW), make(WS_EX_APPWINDOW), make(WS_EX_TOOLWINDOW));
            let _ = ShowWindow(old, SW_MINIMIZE);
            let own = Desktop { own_pid: std::process::id(), manager: None };
            assert!(!own.eligible(Window::identify(app)));
            let test = Desktop { own_pid: 0, manager: None };
            let windows = || vec![app, old, tool];
            let mut batch = Batch::default();
            batch.press(&test, windows(), true);
            assert!(IsIconic(app).as_bool() && IsIconic(old).as_bool() && !IsIconic(tool).as_bool());
            assert_eq!(batch.hidden.len(), 1);
            let saved = batch.hidden[0].0;
            assert!(!test.change(Window { pid: u32::MAX, ..saved }, SW_RESTORE));
            batch.press(&test, windows(), false);
            assert!(IsIconic(app).as_bool());
            batch.press(&test, windows(), true);
            assert!(!IsIconic(app).as_bool() && IsIconic(old).as_bool() && !IsIconic(tool).as_bool());
            batch.press(&test, windows(), true);
            let _ = ShowWindow(app, SW_HIDE);
            batch.press(&test, windows(), true);
            assert!(!IsWindowVisible(app).as_bool());
            for h in windows() {
                DestroyWindow(h).unwrap();
            }
        }
    }
}
