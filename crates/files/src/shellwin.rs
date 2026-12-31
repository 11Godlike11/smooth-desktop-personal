//! Makes the file manager findable as a shell window, so `SHOpenFolderAndSelectItems` ("Show in folder" in browsers, chat apps...)
//! selects the file in it. Explorer finds the window in `IShellWindows` by folder, then asks it for `Document`, the folder-view
//! service, and calls `IShellView::SelectItem`. Everything else the shell might ask for answers "not implemented".
//!
//! Only a window that already exists when the app calls is found: when there is none, Windows starts the folder's handler and
//! waits 20 s for a window of its own that never comes. The bar can therefore register stand-ins for
//! the common folders (Downloads...); their `SelectItem` opens a real window on the file.
use std::{cell::RefCell, ffi::c_void, os::windows::ffi::OsStrExt, path::{Path, PathBuf}, sync::Mutex};
use windows::{core::*, Win32::{Foundation::*, System::{Com::*, Ole::*, Variant::*}, UI::{Controls::*, Shell::{Common::ITEMIDLIST, *}, WindowsAndMessaging::*}}};

struct Reg { sw: IShellWindows, cookie: i32, live: bool, desktop_pidl: bool } // live: the window whose folder changes (not a stand-in)
thread_local! { static REG: RefCell<Vec<Reg>> = const { RefCell::new(Vec::new()) }; }
static DIR: Mutex<String> = Mutex::new(String::new());

fn nope<T>() -> Result<T> { Err(E_NOTIMPL.into()) }
fn url(dir: &str) -> String { format!("file:///{}", cur(dir).replace('\\', "/")) }
/// The folder an entry stands for: its own, or (empty) the one the live window shows now.
fn cur(dir: &str) -> String { if dir.is_empty() { DIR.lock().unwrap().clone() } else { dir.to_string() } }
fn wide(s: &std::ffi::OsStr) -> Vec<u16> { s.encode_wide().chain([0]).collect() }

pub(crate) fn norm_dir_key(s: &str) -> String {
    let low = s.replace('/', "\\").to_ascii_lowercase();
    let trimmed = low.trim_end_matches('\\');
    if trimmed.len() == 2 && trimmed.as_bytes()[1] == b':' { format!("{trimmed}\\") }
    else if trimmed.is_empty() && !low.is_empty() { "\\".into() }
    else { trimmed.to_string() }
}

fn pidl_variant(dir: &Path, desktop_pidl: bool) -> Option<VARIANT> {
    unsafe {
        let mut pidl = std::ptr::null_mut();
        if desktop_pidl {
            // Chromium parses folder names with a trailing separator through the desktop IShellFolder.
            // Windows can give that spelling a different PIDL from SHParseDisplayName's canonical one.
            let mut path = dir.to_path_buf();
            path.push("");
            let mut name = wide(path.as_os_str());
            SHGetDesktopFolder().ok()?.ParseDisplayName(
                HWND::default(), None::<&IBindCtx>, PWSTR(name.as_mut_ptr()), None, &mut pidl, std::ptr::null_mut(),
            ).ok()?;
        } else {
            let name = wide(dir.as_os_str());
            SHParseDisplayName(PCWSTR(name.as_ptr()), None, &mut pidl, 0, None).ok()?;
        }
        let variant = InitVariantFromBuffer(pidl as *const c_void, ILGetSize(Some(pidl))).ok();
        CoTaskMemFree(Some(pidl as *const c_void));
        variant
    }
}

pub(super) fn add(hwnd: isize, dir: &Path, resident: bool, desktop_pidl: bool) -> Result<()> {
    unsafe {
        let location = pidl_variant(dir, desktop_pidl).ok_or(E_INVALIDARG)?;
        let sw: IShellWindows = CoCreateInstance(&ShellWindows, None, CLSCTX_ALL)?;
        let me: IWebBrowser2 = Browser { hwnd, dir: if resident { dir.to_string_lossy().into_owned() } else { String::new() }, resident }.into();
        let cookie = sw.Register(&me.cast::<IDispatch>()?, hwnd as i32, SWC_BROWSER)?;
        if let Err(err) = sw.OnNavigate(cookie, &location) {
            let _ = sw.Revoke(cookie);
            return Err(err);
        }
        REG.with_borrow_mut(|r| r.push(Reg { sw, cookie, live: !resident, desktop_pidl }));
    }
    Ok(())
}

/// Registers the window with the folder it shows, on the UI thread.
fn register(hwnd: isize) {
    let dir = DIR.lock().unwrap().clone();
    // Keep the canonical ID for other shell callers, and the desktop-parsed ID for Chromium.
    for desktop_pidl in [false, true] {
        let _ = add(hwnd, Path::new(&dir), false, desktop_pidl);
    }
}

/// Keep the STA and its message pump off the bar's UI thread. An auto-reset event
/// survives nested COM message loops and coalesces notifications from Explorer.
mod resident {
    use super::*;
    use std::{ptr, sync::Arc, thread::{self, JoinHandle}};
    use windows_sys::Win32::{Foundation::CloseHandle, System::Threading::{CreateEventW, SetEvent}, UI::WindowsAndMessaging as wm};

    struct Wake(isize);
    impl Wake {
        fn new() -> Option<Self> {
            let h = unsafe { CreateEventW(ptr::null(), 0, 0, ptr::null()) };
            (!h.is_null()).then(|| Self(h as isize))
        }
        fn signal(&self) { unsafe { SetEvent(self.0 as _); } }
    }
    impl Drop for Wake {
        fn drop(&mut self) { unsafe { CloseHandle(self.0 as _); } }
    }

    thread_local! { static READY: std::cell::Cell<isize> = const { std::cell::Cell::new(0) }; }
    struct Service { wake: Arc<Wake>, worker: JoinHandle<()> }
    static SERVICE: Mutex<Option<Service>> = Mutex::new(None);

    /// Only the active apartment may launch a selection. A slow old registration
    /// can finish after the user turned this off and even back on.
    fn current() -> bool {
        SERVICE.lock().unwrap_or_else(|e| e.into_inner()).as_ref().is_some_and(|s| s.worker.thread().id() == thread::current().id())
    }

    pub(super) fn change(enabled: Option<bool>) {
        let mut service = SERVICE.lock().unwrap_or_else(|e| e.into_inner());
        if enabled == Some(false) {
            if let Some(old) = service.take() { old.wake.signal(); }
            return;
        }
        if let Some(s) = service.as_ref() {
            if !s.worker.is_finished() {
                if enabled.is_none() { s.wake.signal(); }
                return;
            }
        } else if enabled.is_none() {
            return; // Explorer restarted while the setting was off.
        }
        let Some(wake) = Wake::new().map(Arc::new) else { return };
        let signal = wake.clone();
        if let Ok(worker) = thread::Builder::new().name("folder selection".into()).spawn(move || serve(signal)) {
            *service = Some(Service { wake, worker });
        }
    }

    fn local(path: &Path) -> bool {
        use std::path::{Component, Prefix};
        path.is_absolute() && matches!(path.components().next(), Some(Component::Prefix(p)) if matches!(p.kind(), Prefix::Disk(_)))
    }

    fn folders() -> Vec<PathBuf> {
        let mut seen = std::collections::HashSet::new();
        [&FOLDERID_Desktop, &FOLDERID_Downloads, &FOLDERID_Documents, &FOLDERID_Pictures, &FOLDERID_Music, &FOLDERID_Videos]
            .into_iter().filter_map(crate::sh::known_dir)
            .filter(|p| local(p) && seen.insert(norm_dir_key(&p.to_string_lossy()))).collect()
    }

    fn serve(signal: Arc<Wake>) {
        if unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }.is_err() { return; }
        let event = signal.0 as windows_sys::Win32::Foundation::HANDLE;
        while current() {
            let Some(window) = stand_ins(&folders()) else { break };
            READY.set(window.0 as isize);
            let refresh = loop {
                if !current() { break false; }
                match unsafe { wm::MsgWaitForMultipleObjectsEx(1, &event, u32::MAX, wm::QS_ALLINPUT, wm::MWMO_INPUTAVAILABLE) } {
                    0 => break true,
                    1 => unsafe {
                        let mut m: wm::MSG = std::mem::zeroed();
                        if wm::PeekMessageW(&mut m, ptr::null_mut(), 0, 0, wm::PM_REMOVE) != 0 {
                            if m.message == wm::WM_QUIT { break false; }
                            wm::DispatchMessageW(&m);
                        }
                    },
                    _ => break false,
                }
            };
            READY.set(0);
            revoke();
            unsafe { let _ = DestroyWindow(window); }
            if !refresh { break; }
        }
        unsafe { CoUninitialize(); }
    }

    // Accept a single filesystem child of the registered directory. No shell
    // namespaces, device paths, alternate streams or paths outside that folder.
    fn child(path: &Path, dir: &str) -> bool {
        local(path) && path.parent().is_some_and(|parent| norm_dir_key(&parent.to_string_lossy()) == norm_dir_key(dir))
            && path.file_name().and_then(|n| n.to_str()).is_some_and(|s| !s.contains(['"', ':', '\0']))
    }

    pub(super) fn select(hwnd: isize, path: &Path, dir: &str) -> Result<()> {
        if hwnd == 0 || READY.get() != hwnd || !current() || !child(path, dir) { return Err(E_INVALIDARG.into()); }
        // This process is the bar, so launch::own() would lack the --files switch.
        // Pass the path as data in its own argument, never through the shell.
        let exe = std::env::current_exe().map_err(|_| E_FAIL)?;
        std::process::Command::new(exe).args(["--files", "--select"]).arg(path).spawn().map_err(|_| E_FAIL)?;
        Ok(())
    }

    #[test]
    fn resident_selection_is_a_child_not_a_command() {
        let ok = |s: &str| child(Path::new(s), r"C:\Downloads\");
        assert!(ok(r"c:\downloads\中文, & --new-window.txt") && ok(r"C:\Downloads\--bin"));
        for bad in [r"\\server\share\file", r"\\?\C:\Downloads\file", r"C:\Downloads\..\evil", r"C:\Downloads\sub\x",
                    r"C:\Downloads\file:stream", r#"C:\Downloads\evil" --tasks"#, r"shell:AppsFolder", "--desktop", ""] {
            assert!(!ok(bad), "{bad}");
        }
    }

    #[test]
    fn resident_updates_are_coalesced() {
        use windows_sys::Win32::{Foundation::{WAIT_OBJECT_0, WAIT_TIMEOUT}, System::Threading::WaitForSingleObject};
        let wake = Wake::new().unwrap();
        let wait = || unsafe { WaitForSingleObject(wake.0 as _, 0) };
        assert_eq!(wait(), WAIT_TIMEOUT);
        wake.signal();
        wake.signal();
        assert_eq!(wait(), WAIT_OBJECT_0);
        assert_eq!(wait(), WAIT_TIMEOUT);
    }
}

/// Enable or revoke common-folder registrations without replacing the Windows desktop.
pub fn resident_folders(enable: bool) { resident::change(Some(enable)); }
/// The new Explorer instance needs its own cookies.
pub fn refresh_resident_folders() { resident::change(None); }

pub fn register_resident(dirs: &[PathBuf]) { let _ = stand_ins(dirs); }
fn stand_ins(dirs: &[PathBuf]) -> Option<HWND> {
    let h = unsafe { CreateWindowExW(WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, w!("STATIC"), w!(""), WS_POPUP | WS_DISABLED, 0, 0, 0, 0, None, None, None, None) }.ok()?;
    for dir in dirs {
        for desktop_pidl in [false, true] {
            let _ = add(h.0 as isize, dir, true, desktop_pidl);
        }
    }
    Some(h)
}

/// The window now shows `dir`: the shell matches later requests against it.
pub fn navigated(hwnd: isize, dir: &Path) {
    *DIR.lock().unwrap() = dir.to_string_lossy().into_owned();
    if !crate::desk() && hwnd != 0 && REG.with_borrow(|rs| rs.is_empty()) { return register(hwnd); } // its first folder
    REG.with_borrow(|rs| {
        for r in rs.iter().filter(|r| r.live) {
            if let Some(location) = pidl_variant(dir, r.desktop_pidl) {
                unsafe { let _ = r.sw.OnNavigate(r.cookie, &location); }
            }
        }
    });
}

/// Tells the shell which folder the window with these numbers shows now.
fn tell(known: &[(i32, bool)]) {
    static ONE: Mutex<()> = Mutex::new(());
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let dir = DIR.lock().unwrap().clone(); // the latest, also when several of these waited for each other
    unsafe {
        if CoInitializeEx(None, COINIT_MULTITHREADED).is_err() { return; }
        if let Ok(sw) = CoCreateInstance::<_, IShellWindows>(&ShellWindows, None, CLSCTX_ALL) {
            for &(cookie, desktop_pidl) in known {
                if let Some(location) = pidl_variant(Path::new(&dir), desktop_pidl) { let _ = sw.OnNavigate(cookie, &location); }
            }
        }
        CoUninitialize();
    }
}

/// `navigated`, once the folder has come in: Windows takes up to 30 ms for it, which would hold up the picture.
pub fn navigated_soon(hwnd: isize, dir: &Path) {
    use windows::Win32::UI::WindowsAndMessaging::{KillTimer, SetTimer};
    *DIR.lock().unwrap() = dir.to_string_lossy().into_owned();
    unsafe extern "system" fn now(h: HWND, _: u32, id: usize, _: u32) {
        unsafe { let _ = KillTimer(Some(h), id); }
        let dir = DIR.lock().unwrap().clone();
        let known: Vec<(i32, bool)> = REG.with_borrow(|rs| rs.iter().filter(|r| r.live).map(|r| (r.cookie, r.desktop_pidl)).collect());
        // The first time the window has to be made known here; later only its folder changes, which any thread can say.
        if known.is_empty() || std::thread::Builder::new().spawn(move || tell(&known)).is_err() { navigated(h.0 as isize, Path::new(&dir)); }
    }
    if unsafe { SetTimer(Some(HWND(hwnd as *mut c_void)), 0x5357, 350, Some(now)) } == 0 { navigated(hwnd, dir); }
}

pub(super) fn revoke() {
    for r in REG.take() { unsafe { let _ = r.sw.Revoke(r.cookie); } }
}

#[implement(IWebBrowser2, IServiceProvider)]
struct Browser { hwnd: isize, dir: String, resident: bool }
impl IServiceProvider_Impl for Browser_Impl {
    fn QueryService(&self, _svc: *const GUID, riid: *const GUID, out: *mut *mut c_void) -> Result<()> {
        if unsafe { *riid == IShellBrowser::IID } {
            let sb: IShellBrowser = ShellBrowser { hwnd: self.hwnd, dir: self.dir.clone(), resident: self.resident }.into();
            return unsafe { sb.query(&*riid, out).ok() };
        }
        let v: IShellView = View { hwnd: self.hwnd, dir: self.dir.clone(), resident: self.resident }.into();
        unsafe { v.query(&*riid, out).ok() }
    }
}
impl IDispatch_Impl for Browser_Impl {
    fn GetTypeInfoCount(&self) -> Result<u32> { Ok(0) }
    fn GetTypeInfo(&self, _: u32, _: u32) -> Result<ITypeInfo> { nope() }
    fn GetIDsOfNames(&self, _: *const GUID, _: *const PCWSTR, _: u32, _: u32, _: *mut i32) -> Result<()> { nope() }
    fn Invoke(&self, _: i32, _: *const GUID, _: u32, _: DISPATCH_FLAGS, _: *const DISPPARAMS, _: *mut VARIANT, _: *mut EXCEPINFO, _: *mut u32) -> Result<()> { nope() }
}

#[implement(IShellBrowser)]
struct ShellBrowser { hwnd: isize, dir: String, resident: bool }
impl IOleWindow_Impl for ShellBrowser_Impl {
    fn GetWindow(&self) -> Result<HWND> { Ok(HWND(self.hwnd as *mut c_void)) }
    fn ContextSensitiveHelp(&self, _: BOOL) -> Result<()> { Ok(()) }
}
impl IShellBrowser_Impl for ShellBrowser_Impl {
    fn InsertMenusSB(&self, _: HMENU, _: *mut OLEMENUGROUPWIDTHS) -> Result<()> { nope() }
    fn SetMenuSB(&self, _: HMENU, _: isize, _: HWND) -> Result<()> { Ok(()) }
    fn RemoveMenusSB(&self, _: HMENU) -> Result<()> { Ok(()) }
    fn SetStatusTextSB(&self, _: &PCWSTR) -> Result<()> { Ok(()) }
    fn EnableModelessSB(&self, _: BOOL) -> Result<()> { Ok(()) }
    fn TranslateAcceleratorSB(&self, _: *const MSG, _: u16) -> Result<()> { nope() }
    fn BrowseObject(&self, _: *const ITEMIDLIST, _: u32) -> Result<()> { nope() }
    fn GetViewStateStream(&self, _: u32) -> Result<IStream> { nope() }
    fn GetControlWindow(&self, _: u32) -> Result<HWND> { nope() }
    fn SendControlMsg(&self, _: u32, _: u32, _: WPARAM, _: LPARAM, _: *mut LRESULT) -> Result<()> { nope() }
    fn QueryActiveShellView(&self) -> Result<IShellView> {
        Ok(View { hwnd: self.hwnd, dir: self.dir.clone(), resident: self.resident }.into())
    }
    fn OnViewWindowActive(&self, _: Ref<'_, IShellView>) -> Result<()> { Ok(()) }
    fn SetToolbarItems(&self, _: *const TBBUTTON, _: u32, _: u32) -> Result<()> { Ok(()) }
}

/// What `Document` returns: only the folder-view service is answered.
#[implement(IDispatch, IServiceProvider)]
struct Doc { hwnd: isize, dir: String, resident: bool }
impl IDispatch_Impl for Doc_Impl {
    fn GetTypeInfoCount(&self) -> Result<u32> { Ok(0) }
    fn GetTypeInfo(&self, _: u32, _: u32) -> Result<ITypeInfo> { nope() }
    fn GetIDsOfNames(&self, _: *const GUID, _: *const PCWSTR, _: u32, _: u32, _: *mut i32) -> Result<()> { nope() }
    fn Invoke(&self, _: i32, _: *const GUID, _: u32, _: DISPATCH_FLAGS, _: *const DISPPARAMS, _: *mut VARIANT, _: *mut EXCEPINFO, _: *mut u32) -> Result<()> { nope() }
}
impl IServiceProvider_Impl for Doc_Impl {
    fn QueryService(&self, _svc: *const GUID, riid: *const GUID, out: *mut *mut c_void) -> Result<()> {
       
        let v: IShellView = View { hwnd: self.hwnd, dir: self.dir.clone(), resident: self.resident }.into();
        unsafe { v.query(&*riid, out).ok() }
    }
}

#[implement(IShellView)]
struct View { hwnd: isize, dir: String, resident: bool }
impl IOleWindow_Impl for View_Impl {
    fn GetWindow(&self) -> Result<HWND> { Ok(HWND(self.hwnd as *mut c_void)) }
    fn ContextSensitiveHelp(&self, _: BOOL) -> Result<()> { Ok(()) }
}
impl IShellView_Impl for View_Impl {
    fn TranslateAccelerator(&self, _: *const MSG) -> HRESULT { E_NOTIMPL }
    fn EnableModeless(&self, _: BOOL) -> Result<()> { Ok(()) }
    fn UIActivate(&self, _: u32) -> Result<()> { Ok(()) }
    fn Refresh(&self) -> Result<()> { Ok(()) }
    fn CreateViewWindow(&self, _: Ref<IShellView>, _: *const FOLDERSETTINGS, _: Ref<IShellBrowser>, _: *const RECT) -> Result<HWND> { nope() }
    fn DestroyViewWindow(&self) -> Result<()> { Ok(()) }
    fn GetCurrentInfo(&self) -> Result<FOLDERSETTINGS> { nope() }
    fn AddPropertySheetPages(&self, _: u32, _: LPFNSVADDPROPSHEETPAGE, _: LPARAM) -> Result<()> { nope() }
    fn SaveViewState(&self) -> Result<()> { Ok(()) }
    fn SelectItem(&self, pidl: *const ITEMIDLIST, _flags: u32) -> Result<()> {
        if pidl.is_null() { return Err(E_INVALIDARG.into()); }
        // Resolving the PIDL can pump COM messages. Don't recursively open a second window.
        thread_local! { static PICKING: RefCell<()> = const { RefCell::new(()) }; }
        PICKING.with(|picking| {
            let _guard = picking.try_borrow_mut().map_err(|_| E_FAIL)?;
            let dir = cur(&self.dir);
            let host = self.resident && winrust_common::launch::mode().is_none();
            let path = item_path(pidl, &dir, host).ok_or(E_FAIL)?;
            if host { resident::select(self.hwnd, &path, &dir) }
            else if self.resident { crate::startup::on_resident_select(&path, &dir) }
            else { crate::wm::SHELL_SELECT.post(self.hwnd, path).map_err(|_| E_FAIL.into()) }
        })
    }
    fn GetItemObject(&self, _: &_SVGIO, _: *const GUID, _: *mut *mut c_void) -> Result<()> { nope() }
}

/// The file system path of the item the shell sent: relative to the folder we showed (or absolute).
fn item_path(pidl: *const ITEMIDLIST, dir: &str, strict: bool) -> Option<PathBuf> {
    let name = |p: *const ITEMIDLIST| unsafe {
        let s = SHGetNameFromIDList(p, SIGDN_FILESYSPATH).ok()?;
        let r = s.to_string().ok();
        CoTaskMemFree(Some(s.0 as *const c_void));
        r.map(PathBuf::from)
    };
    let dir_key = norm_dir_key(dir);
    if let Some(abs) = name(pidl)
        && abs.parent().is_some_and(|d| norm_dir_key(&d.to_string_lossy()) == dir_key)
    {
        return Some(abs);
    }
    let w = wide(std::ffi::OsStr::new(dir));
    let joined = unsafe {
        let mut base = std::ptr::null_mut();
        SHParseDisplayName(PCWSTR(w.as_ptr()), None, &mut base, 0, None).ok().and_then(|_| {
            let abs = ILCombine(Some(base), Some(pidl));
            let p = (!abs.is_null()).then(|| name(abs)).flatten();
            ILFree(Some(abs));
            CoTaskMemFree(Some(base as *const c_void));
            p
        })
    };
    if strict { return joined; }
    joined
        .filter(|p| p.parent().is_some_and(|d| norm_dir_key(&d.to_string_lossy()) == dir_key) || p.exists())
        .or_else(|| name(pidl))
}

// the rest of the browser interface: nothing to offer
impl IWebBrowser_Impl for Browser_Impl {
    fn GoBack(&self) -> Result<()> { nope() }
    fn GoForward(&self) -> Result<()> { nope() }
    fn GoHome(&self) -> Result<()> { nope() }
    fn GoSearch(&self) -> Result<()> { nope() }
    fn Navigate(&self, _url: &BSTR, _flags: *const windows::Win32::System::Variant::VARIANT, _targetframename: *const windows::Win32::System::Variant::VARIANT, _postdata: *const windows::Win32::System::Variant::VARIANT, _headers: *const windows::Win32::System::Variant::VARIANT) -> Result<()> { nope() }
    fn Refresh(&self) -> Result<()> { nope() }
    fn Refresh2(&self, _level: *const windows::Win32::System::Variant::VARIANT) -> Result<()> { nope() }
    fn Stop(&self) -> Result<()> { nope() }
    fn Application(&self) -> Result<windows::Win32::System::Com::IDispatch> { nope() }
    fn Parent(&self) -> Result<windows::Win32::System::Com::IDispatch> { nope() }
    fn Container(&self) -> Result<windows::Win32::System::Com::IDispatch> { nope() }
    fn Document(&self) -> Result<windows::Win32::System::Com::IDispatch> { Ok(Doc { hwnd: self.hwnd, dir: self.dir.clone(), resident: self.resident }.into()) }
    fn TopLevelContainer(&self) -> Result<windows::Win32::Foundation::VARIANT_BOOL> { nope() }
    fn Type(&self) -> Result<BSTR> { nope() }
    fn Left(&self) -> Result<i32> { nope() }
    fn SetLeft(&self, _left: i32) -> Result<()> { nope() }
    fn Top(&self) -> Result<i32> { nope() }
    fn SetTop(&self, _top: i32) -> Result<()> { nope() }
    fn Width(&self) -> Result<i32> { nope() }
    fn SetWidth(&self, _width: i32) -> Result<()> { nope() }
    fn Height(&self) -> Result<i32> { nope() }
    fn SetHeight(&self, _height: i32) -> Result<()> { nope() }
    fn LocationName(&self) -> Result<BSTR> { Ok(BSTR::from(url(&self.dir))) }
    fn LocationURL(&self) -> Result<BSTR> { Ok(BSTR::from(url(&self.dir))) }
    fn Busy(&self) -> Result<windows::Win32::Foundation::VARIANT_BOOL> { nope() }
}
impl IWebBrowserApp_Impl for Browser_Impl {
    fn Quit(&self) -> Result<()> { nope() }
    fn ClientToWindow(&self, _pcx: *mut i32, _pcy: *mut i32) -> Result<()> { nope() }
    fn PutProperty(&self, _property: &BSTR, _vtvalue: &windows::Win32::System::Variant::VARIANT) -> Result<()> { nope() }
    fn GetProperty(&self, _property: &BSTR) -> Result<windows::Win32::System::Variant::VARIANT> { nope() }
    fn Name(&self) -> Result<BSTR> { nope() }
    fn HWND(&self) -> Result<windows::Win32::Foundation::SHANDLE_PTR> { Ok(SHANDLE_PTR(self.hwnd)) }
    fn FullName(&self) -> Result<BSTR> { nope() }
    fn Path(&self) -> Result<BSTR> { nope() }
    fn Visible(&self) -> Result<windows::Win32::Foundation::VARIANT_BOOL> { Ok(VARIANT_TRUE) }
    fn SetVisible(&self, _value: windows::Win32::Foundation::VARIANT_BOOL) -> Result<()> { nope() }
    fn StatusBar(&self) -> Result<windows::Win32::Foundation::VARIANT_BOOL> { nope() }
    fn SetStatusBar(&self, _value: windows::Win32::Foundation::VARIANT_BOOL) -> Result<()> { nope() }
    fn StatusText(&self) -> Result<BSTR> { nope() }
    fn SetStatusText(&self, _statustext: &BSTR) -> Result<()> { nope() }
    fn ToolBar(&self) -> Result<i32> { nope() }
    fn SetToolBar(&self, _value: i32) -> Result<()> { nope() }
    fn MenuBar(&self) -> Result<windows::Win32::Foundation::VARIANT_BOOL> { nope() }
    fn SetMenuBar(&self, _value: windows::Win32::Foundation::VARIANT_BOOL) -> Result<()> { nope() }
    fn FullScreen(&self) -> Result<windows::Win32::Foundation::VARIANT_BOOL> { nope() }
    fn SetFullScreen(&self, _bfullscreen: windows::Win32::Foundation::VARIANT_BOOL) -> Result<()> { nope() }
}
impl IWebBrowser2_Impl for Browser_Impl {
    fn Navigate2(&self, _url: *const windows::Win32::System::Variant::VARIANT, _flags: *const windows::Win32::System::Variant::VARIANT, _targetframename: *const windows::Win32::System::Variant::VARIANT, _postdata: *const windows::Win32::System::Variant::VARIANT, _headers: *const windows::Win32::System::Variant::VARIANT) -> Result<()> { nope() }
    fn QueryStatusWB(&self, _cmdid: windows::Win32::System::Ole::OLECMDID) -> Result<windows::Win32::System::Ole::OLECMDF> { nope() }
    fn ExecWB(&self, _cmdid: windows::Win32::System::Ole::OLECMDID, _cmdexecopt: windows::Win32::System::Ole::OLECMDEXECOPT, _pvain: *const windows::Win32::System::Variant::VARIANT, _pvaout: *mut windows::Win32::System::Variant::VARIANT) -> Result<()> { nope() }
    fn ShowBrowserBar(&self, _pvaclsid: *const windows::Win32::System::Variant::VARIANT, _pvarshow: *const windows::Win32::System::Variant::VARIANT, _pvarsize: *const windows::Win32::System::Variant::VARIANT) -> Result<()> { nope() }
    fn ReadyState(&self) -> Result<windows::Win32::System::Ole::READYSTATE> { nope() }
    fn Offline(&self) -> Result<windows::Win32::Foundation::VARIANT_BOOL> { nope() }
    fn SetOffline(&self, _boffline: windows::Win32::Foundation::VARIANT_BOOL) -> Result<()> { nope() }
    fn Silent(&self) -> Result<windows::Win32::Foundation::VARIANT_BOOL> { nope() }
    fn SetSilent(&self, _bsilent: windows::Win32::Foundation::VARIANT_BOOL) -> Result<()> { nope() }
    fn RegisterAsBrowser(&self) -> Result<windows::Win32::Foundation::VARIANT_BOOL> { nope() }
    fn SetRegisterAsBrowser(&self, _bregister: windows::Win32::Foundation::VARIANT_BOOL) -> Result<()> { nope() }
    fn RegisterAsDropTarget(&self) -> Result<windows::Win32::Foundation::VARIANT_BOOL> { nope() }
    fn SetRegisterAsDropTarget(&self, _bregister: windows::Win32::Foundation::VARIANT_BOOL) -> Result<()> { nope() }
    fn TheaterMode(&self) -> Result<windows::Win32::Foundation::VARIANT_BOOL> { nope() }
    fn SetTheaterMode(&self, _bregister: windows::Win32::Foundation::VARIANT_BOOL) -> Result<()> { nope() }
    fn AddressBar(&self) -> Result<windows::Win32::Foundation::VARIANT_BOOL> { nope() }
    fn SetAddressBar(&self, _value: windows::Win32::Foundation::VARIANT_BOOL) -> Result<()> { nope() }
    fn Resizable(&self) -> Result<windows::Win32::Foundation::VARIANT_BOOL> { nope() }
    fn SetResizable(&self, _value: windows::Win32::Foundation::VARIANT_BOOL) -> Result<()> { nope() }
}

#[cfg(test)]
mod tests {
    use super::norm_dir_key;

    #[test]
    fn dir_keys_ignore_trailing_slashes_except_drive_root() {
        assert_eq!(norm_dir_key(r"C:\"), r"c:\");
        assert_eq!(norm_dir_key(r"c:/"), r"c:\");
        assert_eq!(norm_dir_key(r"D:\Games\"), r"d:\games");
        assert_eq!(norm_dir_key(r"d:/games"), r"d:\games");
    }
}
