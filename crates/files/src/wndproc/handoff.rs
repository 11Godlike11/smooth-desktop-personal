//! A posted tab request only promises delivery. The shell separately asks whether
//! the requested folder and selection are now on screen before retiring its window.
use super::*;
use windows_sys::Win32::System::DataExchange::COPYDATASTRUCT;

use winrust_common::CONFIRM_FOLDER as CONFIRM;
pub(super) const MOVE_TAB: wm::Msg<(usize, PathBuf)> = wm::Msg::new(WM_TAB_MOVE);

pub(super) unsafe fn receive(h: HWND, lp: LPARAM) -> LRESULT {
    let Some(c) = (unsafe { (lp as *const COPYDATASTRUCT).as_ref() }) else { return 0 };
    if !matches!(c.dwData, TAB_MAGIC | TAB_MOVE_MAGIC | CONFIRM) || c.lpData.is_null()
        || c.cbData == 0 || c.cbData > 2 * 65536 || c.cbData % 2 != 0 { return 0; }
    // COPYDATA's buffer need not be aligned and is valid only until we return.
    let bytes = unsafe { std::slice::from_raw_parts(c.lpData.cast::<u8>(), c.cbData as usize) };
    let wide: Vec<_> = bytes.as_chunks::<2>().0.iter().copied().map(u16::from_le_bytes).collect();
    let Ok(s) = String::from_utf16(&wide) else { return 0 };
    let posted = match c.dwData {
        // A probe must never reopen a hidden window or enqueue navigation.
        CONFIRM => return confirmed(h, &s) as LRESULT,
        TAB_MOVE_MAGIC => parse_tab_move(&s).is_some_and(|tab| MOVE_TAB.post(h as isize, tab).is_ok()),
        TAB_MAGIC => wm::TAB.post(h as isize, s).is_ok(),
        _ => return 0,
    };
    if posted { keep_open(h); }
    posted as LRESULT
}

fn valid_target(dir: &Path, name: &str) -> bool {
    use std::path::{Component, Prefix};
    if dir.as_os_str() == THIS_PC || dir.as_os_str() == NETWORK { return name.is_empty(); }
    let mut parts = dir.components();
    let Some(Component::Prefix(root)) = parts.next() else { return false };
    matches!(root.kind(), Prefix::Disk(_) | Prefix::UNC(..) | Prefix::VerbatimDisk(_) | Prefix::VerbatimUNC(..))
        && dir.is_absolute() && !parts.any(|c| c == Component::ParentDir)
        && !matches!(name, "." | "..") && !name.contains(['\0', '\\', '/', ':'])
}

fn request(s: &str) -> Option<(&Path, &str)> {
    let (dir, name) = s.strip_suffix('\0')?.split_once('\0')?;
    let dir = Path::new(dir);
    valid_target(dir, name).then_some((dir, name))
}

fn active(st: &State, dir: &Path) -> bool {
    st.dir == dir && st.tabs.get(st.active).is_some_and(|tab| tab.dir == dir)
}

// WM_COPYDATA is synchronous and may re-enter while navigation is replacing rows.
fn current<T>(dir: &Path, read: impl FnOnce(&State) -> T) -> Option<T> {
    if ondesk::on() || listing::loading() || ui::asking()
        || !ui::SEARCHING.with(|q| q.try_borrow().is_ok_and(|v| v.is_none())) { return None; }
    ST.with(|cell| {
        let st = cell.try_borrow().ok()?;
        active(&st, dir).then(|| read(&st))
    })
}

pub(super) fn can_reuse(dir: &Path, name: &str) -> bool {
    // A new download may not be listed yet. In that case retain the normal fresh read.
    !name.is_empty() && valid_target(dir, name) && current(dir, |st| {
        st.rows.iter().find(|row| row.name.eq_ignore_ascii_case(name))
            .is_some_and(|row| !row.hdr && row.name == name)
    }) == Some(true)
}

fn confirmed(h: HWND, s: &str) -> bool {
    let Some((dir, name)) = request(s) else { return false };
    let Some(list) = current(dir, |st| st.list) else { return false };
    if list.is_null() || unsafe { IsIconic(h) != 0 || IsWindowEnabled(h) == 0
        || IsChild(h, list) == 0 || IsWindowVisible(list) == 0 } { return false; }
    // Don't hold a State borrow across list-view messages. Recheck the active
    // directory and row count before interpreting the selected index.
    let count = put(list, LVM_GETITEMCOUNT, 0, 0);
    let index = if name.is_empty() { None } else {
        if put(list, LVM_GETSELECTEDCOUNT, 0, 0) != 1 { return false; }
        Some(put(list, LVM_GETNEXTITEM, usize::MAX, LVNI_SELECTED as isize) as usize)
    };
    current(dir, |st| {
        st.list == list && st.rows.len() as isize == count
            && index.is_none_or(|i| st.rows.get(i).is_some_and(|r| !r.hdr && r.name == name))
    }) == Some(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn confirmation_requires_a_complete_specific_target() {
        assert_eq!(request("C:\\资料\0报告.pdf\0"), Some((Path::new(r"C:\资料"), "报告.pdf")));
        for dir in [THIS_PC, NETWORK, r"\\server\share", r"C:\"] {
            assert!(request(&format!("{dir}\0\0")).is_some());
        }
        for bad in ["", "\0\0", "relative\0\0", "C:\\x\0", "C:\\x\0a\0b\0", "C:\\x\0..\0",
            "C:\\x\0sub\\a\0", "C:\\x\0D:x\0", "shell:Downloads\0\0", "::{unknown}\0\0",
            "\\\\.\\pipe\\x\0\0", "C:\\x\\..\0\0", "C:relative\0\0"] {
            assert!(request(bad).is_none(), "{bad:?}");
        }
        for dir in [THIS_PC, NETWORK] { assert!(request(&format!("{dir}\0a\0")).is_none()); }
    }

    #[test]
    fn reuse_only_for_an_existing_row_in_the_active_view() {
        let dir = Path::new(r"C:\资料");
        let mut st = navigate::sample_state(r"C:\资料", &["报告.pdf", "header"]).into_inner();
        st.tabs.push(Tab::new(st.dir.clone()));
        st.rows[1].hdr = true;
        let old = ST.replace(st);
        assert!(can_reuse(dir, "报告.pdf"));
        assert!(!can_reuse(dir, "header"));
        assert!(!can_reuse(dir, "new.zip"));
        assert!(!can_reuse(dir, ""));
        assert!(!can_reuse(Path::new(r"C:\other"), "报告.pdf"));
        ST.with_borrow_mut(|_| assert!(!can_reuse(dir, "报告.pdf")));
        ui::SEARCHING.with_borrow_mut(|_| assert!(!can_reuse(dir, "报告.pdf")));
        ui::set_search(Some("query".into()));
        assert!(!can_reuse(dir, "报告.pdf"));
        ui::set_search(None);
        ST.with_borrow_mut(|st| st.active = 1);
        assert!(!can_reuse(dir, "报告.pdf"));
        ST.set(old);
    }

    #[test]
    fn failed_posts_and_bad_packets_never_acknowledge() {
        let wide = w("C:\\资料\0报告.pdf");
        let mut c = COPYDATASTRUCT { dwData: TAB_MAGIC, cbData: (wide.len() * 2) as u32, lpData: wide.as_ptr() as *mut _ };
        let send = |c: &COPYDATASTRUCT| unsafe { receive(ptr::null_mut(), c as *const _ as isize) };
        assert_eq!(send(&c), 0);
        c.dwData = CONFIRM;
        assert_eq!(send(&c), 0);
        c.cbData -= 1;
        assert_eq!(send(&c), 0);
        assert_eq!(unsafe { receive(ptr::null_mut(), 0) }, 0);
    }
}
