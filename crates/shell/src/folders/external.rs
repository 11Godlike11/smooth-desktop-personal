//! Some callers open explorer.exe directly, bypassing folder verbs. Watch only new Explorer
//! frames, never navigation in an existing window. Do not hide the source while WinRust loads.
use super::{special, Place, BIN};
use smooth_platform::{util::{self, hwnd, id}, wins};
use std::{collections::HashSet, path::Path, sync::{atomic::{AtomicUsize, Ordering::SeqCst}, Mutex}, time::{Duration, Instant}};
use windows::core::{w, Interface};
use windows::Win32::{
    Foundation::{HWND, LPARAM, WPARAM},
    System::{Com::{CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, IServiceProvider, CLSCTX_ALL, COINIT_MULTITHREADED}, DataExchange::COPYDATASTRUCT, Variant::VARIANT},
    UI::{Input::KeyboardAndMouse::{GetAsyncKeyState, IsWindowEnabled, VK_SHIFT}, Shell::*, WindowsAndMessaging::*},
};

// A setting change invalidates pending transfers, including an off/on cycle.
static EPOCH: AtomicUsize = AtomicUsize::new(0);
static EXISTING: Mutex<Option<HashSet<isize>>> = Mutex::new(None);
static BUSY: AtomicUsize = AtomicUsize::new(0);

pub fn enable(on: bool) {
    let mut known = EXISTING.lock().unwrap_or_else(|e| e.into_inner());
    if on == known.is_some() { return; }
    EPOCH.fetch_add(1, SeqCst);
    *known = on.then(|| {
        let mut set = HashSet::new();
        let mut last = None;
        while let Ok(h) = unsafe { FindWindowExW(None, last, w!("CabinetWClass"), None) } {
            if !set.insert(id(h)) { break; }
            last = Some(h);
        }
        set
    });
}

pub fn opened(window: isize) {
    let token = EPOCH.load(SeqCst);
    if token % 2 == 0 || window == 0 || wins::class(hwnd(window)) != "CabinetWClass" { return; }
    {
        let mut known = EXISTING.lock().unwrap_or_else(|e| e.into_inner());
        let Some(set) = known.as_mut() else { return };
        set.retain(|&h| wins::exists(h));
        if !set.insert(window) { return; }
    }
    // Don't pile up background threads if a shell extension stops answering.
    if unsafe { GetAsyncKeyState(VK_SHIFT.0 as i32) } < 0 { return; }
    if BUSY.fetch_update(SeqCst, SeqCst, |n| (n < 4).then_some(n + 1)).is_err() { return; }
    struct Slot;
    impl Drop for Slot {
        fn drop(&mut self) { BUSY.fetch_sub(1, SeqCst); }
    }
    let slot = Slot;
    let started = Instant::now();
    let pid = wins::pid(hwnd(window));
    let _ = std::thread::Builder::new().name("folder handoff".into()).spawn(move || {
        let _slot = slot;
        if unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.is_err() { return; }
        transfer(window, pid, token, started);
        unsafe { CoUninitialize(); }
    });
}

fn usable(h: HWND, pid: u32) -> bool {
    unsafe {
        if wins::pid(h) != pid || wins::class(h) != "CabinetWClass" || GetAncestor(h, GA_ROOT) != h
            || !IsWindowVisible(h).as_bool() || !IsWindowEnabled(h).as_bool() || IsIconic(h).as_bool()
            || GetWindow(h, GW_OWNER).is_ok() || wins::hung(id(h)) {
            return false;
        }
        // Also catch a tab that has appeared before it registers with IShellWindows.
        if let Ok(tab) = FindWindowExW(Some(h), None, w!("ShellTabWindowClass"), None) {
            if FindWindowExW(Some(h), Some(tab), w!("ShellTabWindowClass"), None).is_ok() { return false; }
        }
        let mut info = GUITHREADINFO { cbSize: size_of::<GUITHREADINFO>() as u32, ..Default::default() };
        if GetGUIThreadInfo(GetWindowThreadProcessId(h, None), &mut info).is_err() { return false; }
        let busy = GUI_INMENUMODE | GUI_POPUPMENUMODE | GUI_INMOVESIZE;
        (info.flags & busy).0 == 0 && !wins::class(info.hwndFocus).eq_ignore_ascii_case("Edit")
    }
}

/// Use the view's PIDL, not a title, localized breadcrumb or decoded URL.
fn view_place(view: &IFolderView2) -> Option<Place> {
    unsafe {
        let folder: IPersistFolder2 = view.GetFolder().ok()?;
        let pidl = folder.GetCurFolder().ok()?;
        if pidl.is_null() { return None; }
        let dir = SHGetNameFromIDList(pidl, SIGDN_FILESYSPATH).ok().map(util::take).filter(|s| !s.is_empty())
            .or_else(|| special(&util::take(SHGetNameFromIDList(pidl, SIGDN_DESKTOPABSOLUTEPARSING).ok()?)).map(String::from));
        CoTaskMemFree(Some(pidl.cast()));
        let dir = dir?;
        let count = view.ItemCount(SVGIO_SELECTION).ok()?;
        if count == 0 && special(&dir).is_some() { return Some(Place::at(dir)); }
        if !Path::new(&dir).is_absolute() || !Path::new(&dir).is_dir() { return None; }
        match count {
            0 => Some(Place::at(dir)),
            1 => {
                let items: IShellItemArray = view.Items(SVGIO_SELECTION).ok()?;
                if items.GetCount().ok()? != 1 { return None; }
                let selected = util::take(items.GetItemAt(0).ok()?.GetDisplayName(SIGDN_FILESYSPATH).ok()?);
                let place = Place::selected(&selected)?;
                place.folder.eq_ignore_ascii_case(&dir).then_some(place)
            }
            _ => None, // no representation for a multi-selection
        }
    }
}

/// Two registered tabs can have the same HWND. Never close a frame on the strength of its active tab alone.
fn snapshot(sw: &IShellWindows, frame: isize) -> Option<Place> {
    unsafe {
        let mut found = None;
        let n = sw.Count().ok()?;
        for i in 0..n {
            let Ok(entry) = sw.Item(&VARIANT::from(i)) else { continue };
            let Ok(browser) = entry.cast::<IWebBrowser2>() else { continue };
            if browser.HWND().ok().map(|v| v.0) != Some(frame) { continue; }
            if found.is_some() || browser.Busy().ok()?.0 != 0 { return None; }
            let shell: IShellBrowser = entry.cast::<IServiceProvider>().ok()?.QueryService(&SID_STopLevelBrowser).ok()?;
            let view = shell.QueryActiveShellView().ok()?;
            if GetAncestor(view.GetWindow().ok()?, GA_ROOT) != hwnd(frame) { return None; }
            found = Some(view_place(&view.cast().ok()?)?);
        }
        if sw.Count().ok()? != n { return None; }
        found
    }
}

fn verified_destination(target: &Place) -> bool {
    let front = wins::foreground();
    let h = hwnd(front);
    let bin = target.folder == BIN;
    if front == 0 || wins::class(h) != (if bin { "RxBin" } else { "RustExplorer" }) { return false; }
    let Some(path) = util::process_path(wins::pid(h)) else { return false };
    if !std::env::current_exe().is_ok_and(|exe| exe.as_os_str().eq_ignore_ascii_case(Path::new(&path).as_os_str())) { return false; }
    let s = format!("{}\0{}\0", target.folder, target.child.as_deref().unwrap_or_default());
    let text: Vec<_> = s.encode_utf16().collect();
    let packet = COPYDATASTRUCT { dwData: winrust_common::CONFIRM_FOLDER, cbData: (text.len() * 2) as u32, lpData: text.as_ptr().cast_mut().cast() };
    let mut answer = 0;
    let sent = unsafe { SendMessageTimeoutW(h, WM_COPYDATA, WPARAM(0), LPARAM(&packet as *const _ as isize),
        SMTO_ABORTIFHUNG | SMTO_ERRORONEXIT, 180, Some(&mut answer)) };
    sent.0 != 0 && answer == 1 && wins::foreground() == front
}

fn unchanged(token: usize, current: usize, expected: &Place, actual: Option<&Place>, confirmed: bool) -> bool {
    token == current && token % 2 == 1 && confirmed && actual == Some(expected)
}

fn transfer(frame: isize, pid: u32, token: usize, start: Instant) {
    if pid == 0 || !util::process_path(pid).is_some_and(|p| p.eq_ignore_ascii_case(&util::explorer())) { return; }
    let Ok(sw) = (unsafe { CoCreateInstance::<_, IShellWindows>(&ShellWindows, None, CLSCTX_ALL) }) else { return };
    let valid = || EPOCH.load(SeqCst) == token && start.elapsed() < Duration::from_secs(4) && wins::exists(frame);
    let source = || valid() && usable(hwnd(frame), pid);
    let mut previous: Option<Place> = None;
    // Shell registration is asynchronous. Give /select time to arrive before treating it as just a directory.
    while valid() && start.elapsed() < Duration::from_millis(1600) {
        std::thread::sleep(Duration::from_millis(100));
        if !source() || wins::foreground() != frame {
            if previous.is_some() { return; }
            continue;
        }
        let Some(place) = snapshot(&sw, frame) else { previous = None; continue };
        let Some(first) = previous.as_ref() else { previous = Some(place); continue };
        if first.folder != place.folder { return; }
        if *first != place { previous = Some(place); continue; }
        if !source() || wins::foreground() != frame || !place.built_in() { return; }
        while valid() {
            std::thread::sleep(Duration::from_millis(65));
            if !verified_destination(&place) { continue; }
            let same = snapshot(&sw, frame);
            // WM_COPYDATA can block. Check tabs and the original PID again afterwards.
            if unchanged(token, EPOCH.load(SeqCst), &place, same.as_ref(), verified_destination(&place)) && source() && valid() {
                wins::close(frame);
            }
            return;
        }
        return;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn native_window_waits_for_a_verified_unchanged_destination() {
        let mut file = Place::at(r"C:\Downloads".into());
        let other = Place::at(r"C:\Other".into());
        let plain = file.clone();
        file.child = Some("my file.txt".into());
        assert!(unchanged(1, 1, &file, Some(&file), true));
        assert!(!unchanged(1, 1, &file, Some(&file), false));
        for target in [None, Some(&plain), Some(&other)] {
            assert!(!unchanged(1, 1, &file, target, true));
        }
        assert!(!unchanged(1, 2, &file, Some(&file), true));
        assert!(!unchanged(1, 3, &file, Some(&file), true));
        assert!(!unchanged(2, 2, &file, Some(&file), true));
    }
}
