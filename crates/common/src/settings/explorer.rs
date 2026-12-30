use crate::proc;
use windows_sys::Win32::{Foundation::HWND, UI::WindowsAndMessaging::{GetShellWindow, GetWindowThreadProcessId}};

pub(super) fn w(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

fn pid_of(h: HWND) -> u32 {
    let mut p = 0;
    unsafe { GetWindowThreadProcessId(h, &mut p) };
    p
}

fn shell_pid() -> Option<u32> {
    let h = unsafe { GetShellWindow() };
    (!h.is_null()).then(|| pid_of(h))
}

pub fn explorer_shell() -> bool {
    shell_is("explorer.exe")
}

fn shell_is(exe: &str) -> bool {
    shell_pid().is_some_and(|p| proc::list().iter().any(|(i, n)| *i == p && n.eq_ignore_ascii_case(exe)))
}

/// Marks this session's autostart as done, the way Explorer did itself on older builds: an Explorer started as the shell
/// runs the Run keys and the Startup folder again otherwise (a second Chrome window each time Settings opened). The keys
/// are volatile: they go with the session.
pub fn mark_autostart_done() {
    suppress(&["RunStuffHasBeenRun", "StartupHasBeenRun"]);
}
fn suppress(names: &[&str]) {
    use windows_sys::Win32::System::{Registry::*, RemoteDesktop::ProcessIdToSessionId};
    let mut sid = 0u32;
    unsafe { ProcessIdToSessionId(std::process::id(), &mut sid) };
    for name in names {
        let key = w(&format!(r"Software\Microsoft\Windows\CurrentVersion\Explorer\SessionInfo\{sid}\{name}"));
        let mut h: HKEY = std::ptr::null_mut();
        if unsafe { RegCreateKeyExW(HKEY_CURRENT_USER, key.as_ptr(), 0, std::ptr::null(), REG_OPTION_VOLATILE, KEY_WRITE, std::ptr::null(), &mut h, std::ptr::null_mut()) } == 0 {
            unsafe { RegCloseKey(h) };
        }
    }
}

/// Whether Windows starts Explorer as this user's shell (HKCU Winlogon\Shell overrides HKLM; rs-shell's user mode sets it).
fn explorer_is_configured_shell() -> bool {
    const WL: &str = r"Software\Microsoft\Windows NT\CurrentVersion\Winlogon";
    let shell = crate::reg::get_text(&format!(r"HKCU\{WL}"), "Shell").or_else(|| crate::reg::get_text(&format!(r"HKLM\{WL}"), "Shell"));
    shell.is_none_or(|s| s.trim().is_empty() || s.to_ascii_lowercase().trim_matches('"').ends_with("explorer.exe"))
}

/// Windows starts Explorer as the shell: at sign-in, and again at once when it crashes or is killed (Winlogon restarts it),
/// unless rs-shell replaces it (ReplaceExplorer) or another shell is configured.
pub fn explorer_comes() -> bool {
    (crate::reg::get_dword(r"HKCU\Software\rs-shell", "ReplaceExplorer") != Some(1) || crate::reg::get_dword(r"HKCU\Software\rs-shell", "NativeDesktop") == Some(1))
        && explorer_is_configured_shell()
}
