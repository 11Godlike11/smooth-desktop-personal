//! Reading and writing the clipboard. Anything a password manager marks as secret is ignored.
use crate::image::Pixels;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Mutex, MutexGuard, TryLockError};
use windows::Win32::System::Diagnostics::Debug::ReadProcessMemory;
use windows::Win32::System::Threading::GetCurrentProcess;
#[path = "clipboard_read.rs"]
mod clipboard_read;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::DataExchange::*;
use windows::Win32::System::Memory::*;
use windows::Win32::System::Ole::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

#[derive(Clone, Debug, PartialEq)]
pub enum Clip {
    Text(String),
    Files(Vec<String>),
    Image(Pixels),
    /// A picture as a PNG file has it, with whatever is transparent in it.
    Png(Vec<u8>),
}

/// One thread of ours at a time. Windows lets a program in twice, and what one thread was still
/// reading was gone as soon as the other put something new in.
static OURS: Mutex<()> = Mutex::new(());

struct Open {
    /// A window only to open it with. Without one, everybody else without one gets in too.
    window: Option<HWND>,
    _ours: MutexGuard<'static, ()>,
}
impl Open {
    fn new(owner: isize) -> Option<Open> {
        Self::within(owner, 8)
    }
    fn within(owner: isize, attempts: u32) -> Option<Open> {
        let mut tries = 1..attempts;
        // Another program may be holding it for a moment.
        let mut again = || {
            std::thread::sleep(std::time::Duration::from_millis(5));
            tries.next().is_some()
        };
        let ours = loop {
            match OURS.try_lock() {
                Ok(g) => break g,
                Err(TryLockError::Poisoned(g)) => break g.into_inner(),
                Err(TryLockError::WouldBlock) if again() => {}
                Err(TryLockError::WouldBlock) => return None,
            }
        };
        let window = match owner {
            0 => Some(unsafe { CreateWindowExW(Default::default(), w!("STATIC"), None, Default::default(), 0, 0, 0, 0, Some(HWND_MESSAGE), None, None, None) }.ok()?),
            _ => None,
        };
        let with = window.unwrap_or_else(|| crate::util::hwnd(owner));
        loop {
            if unsafe { OpenClipboard(Some(with)) }.is_ok() {
                return Some(Open { window, _ours: ours });
            }
            if !again() {
                if let Some(w) = window { let _ = unsafe { DestroyWindow(w) }; }
                return None;
            }
        }
    }
}
impl Drop for Open {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseClipboard();
            if let Some(w) = self.window { let _ = DestroyWindow(w); }
        }
    }
}

/// The window that last put something in.
pub fn owner() -> isize {
    unsafe { GetClipboardOwner() }.map_or(0, crate::util::id)
}
/// The program that window belongs to, if it can be told.
pub fn owner_program() -> Option<String> {
    let h = unsafe { GetClipboardOwner() }.ok()?;
    crate::util::process_path(crate::wins::pid(h))
}
/// Wait until nothing has changed for a moment, without opening the clipboard: whoever still works on it would find us in
/// the way. Two seconds at most.
pub fn settle() {
    settled(|| unsafe { GetClipboardSequenceNumber() }, || std::thread::sleep(std::time::Duration::from_millis(50)));
}
fn settled(sequence: impl Fn() -> u32, mut rest: impl FnMut()) {
    let (mut last, mut still) = (sequence(), 0);
    for _ in 0..40 {
        rest();
        let now = sequence();
        still = if now == last { still + 1 } else { 0 };
        last = now;
        if still == 6 {
            return;
        }
    }
}
/// Ask to be told, through `WM_CLIPBOARDUPDATE`, when the clipboard changes.
pub fn watch(h: isize) {
    unsafe {
        let _ = AddClipboardFormatListener(crate::util::hwnd(h));
    }
}

/// More than this is not something to keep a note of.
const LONGEST: usize = 200_000;
/// Nor are more files than this. A part of them would look like all, and long lists take Windows ever longer.
const MOST_FILES: u32 = 2_000;
/// The name under which programs leave a picture as a PNG file.
const PNG: PCWSTR = w!("PNG");

/// Text in a block of memory that another program filled, with or without a zero at its end.
/// # Safety
/// `g` must be a live handle.
pub unsafe fn text_in(g: HGLOBAL) -> Option<String> {
    text_bytes(&unsafe { copy(g) }?)
}
fn text_bytes(b: &[u8]) -> Option<String> {
    let t = crate::util::text(&b.as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes(*c)).collect::<Vec<_>>());
    (!t.trim().is_empty() && t.len() < LONGEST).then_some(t)
}
fn bytes(format: u32) -> Option<Vec<u8>> {
    unsafe { copy(HGLOBAL(GetClipboardData(format).ok()?.0)) }
}
unsafe fn read_own(p: *const u8, to: &mut [u8]) -> bool {
    to.is_empty() || unsafe { ReadProcessMemory(GetCurrentProcess(), p as _, to.as_mut_ptr() as _, to.len(), None) }.is_ok()
}
unsafe fn copy(g: HGLOBAL) -> Option<Vec<u8>> {
    unsafe {
        let p = GlobalLock(g) as *const u8;
        if p.is_null() {
            return None;
        }
        // Whoever filled it may take it back at any time. Read like this, that is no answer instead of a crash.
        let mut v = vec![0u8; GlobalSize(g)];
        let whole = read_own(p, &mut v);
        let _ = GlobalUnlock(g);
        whole.then_some(v)
    }
}

/// Only the text, for a field of ours. Whoever pastes means it, so secrets are read too, and a picture is not even looked at.
pub fn read_text(owner: isize) -> Option<String> {
    let _open = Open::new(owner)?;
    unsafe { text_in(HGLOBAL(GetClipboardData(CF_UNICODETEXT.0 as u32).ok()?.0)) }
}

/// A window for a thread to read with. Windows lets everyone in who names the same window, or none at
/// all, and whoever closes the clipboard first closes it for the others too.
pub fn reader() -> isize {
    unsafe { CreateWindowExW(Default::default(), w!("STATIC"), None, Default::default(), 0, 0, 0, 0, Some(HWND_MESSAGE), None, None, None) }.map_or(0, crate::util::id)
}

/// For keeping, so secrets are left out.
/// Several notifications may refer to the same clipboard contents. Check while
/// open, before copying or decoding a potentially large bitmap. Zero is unknown.
/// Nobody tells twice, so this waits up to two seconds for its turn: not for the thread with the windows.
pub fn read_changed(owner: isize, last: &mut u32) -> Option<Clip> {
    clipboard_read::changed(
        last,
        || unsafe { GetClipboardSequenceNumber() },
        || Open::within(owner, 400),
        || {
            if secret() {
                None
            } else {
                read_open()
            }
        },
        Reading::finish,
    )
}

fn has(format: u32) -> bool {
    unsafe { IsClipboardFormatAvailable(format) }.is_ok()
}
fn secret() -> bool {
    let named = |name| Some(unsafe { RegisterClipboardFormatW(name) }).filter(|f| has(*f));
    named(w!("ExcludeClipboardContentFromMonitorProcessing")).is_some()
        || named(w!("Clipboard Viewer Ignore")).is_some()
        || named(w!("CanIncludeInClipboardHistory")).and_then(bytes).is_some_and(|b| b.first() == Some(&0))
        // A page cannot mark anything as secret, but Chrome, Edge and the like leave its address.
        || named(w!("Chromium internal source URL")).and_then(bytes).is_some_and(|b| from_passwords(&b))
}
/// Whether an address is a page of Google Password Manager.
fn from_passwords(url: &[u8]) -> bool {
    url.starts_with(b"https://passwords.google.com/")
}

/// The clipboard bytes we own. Decoding text or a DIB needs no clipboard access.
enum Reading {
    Ready(Clip),
    Text(Vec<u8>),
    Dib(Vec<u8>),
}
impl Reading {
    fn finish(self) -> Option<Clip> {
        match self {
            Self::Ready(clip) => Some(clip),
            Self::Text(bytes) => text_bytes(&bytes).map(Clip::Text),
            Self::Dib(bytes) => dib(&bytes).map(Clip::Image),
        }
    }
}
fn read_open() -> Option<Reading> {
    unsafe {
        if has(CF_HDROP.0 as u32) {
            let d = HDROP(GetClipboardData(CF_HDROP.0 as u32).ok()?.0);
            return Some(Clip::Files(dropped(d))).filter(|c| *c != Clip::Files(vec![])).map(Reading::Ready);
        }
        if has(CF_UNICODETEXT.0 as u32) {
            return bytes(CF_UNICODETEXT.0 as u32).map(Reading::Text);
        }
        // The usual bitmap knows nothing of transparency.
        let png = RegisterClipboardFormatW(PNG);
        if let Some(b) = has(png).then(|| bytes(png)).flatten().filter(|b| b.starts_with(b"\x89PNG\r\n\x1a\n")) {
            return Some(Reading::Ready(Clip::Png(b)));
        }
        if has(CF_DIB.0 as u32) {
            return bytes(CF_DIB.0 as u32).map(Reading::Dib);
        }
        None
    }
}

/// Paths carried by a drag or a file copy; none if there are too many.
pub fn dropped(d: HDROP) -> Vec<String> {
    unsafe {
        let n = DragQueryFileW(d, u32::MAX, None);
        if n > MOST_FILES {
            return vec![];
        }
        (0..n)
            .map(|i| {
                let mut b = vec![0u16; DragQueryFileW(d, i, None) as usize + 1];
                DragQueryFileW(d, i, Some(&mut b));
                crate::util::text(&b)
            })
            .collect()
    }
}

/// A device-independent bitmap. GDI converts every variant for us.
fn dib(b: &[u8]) -> Option<Pixels> {
    unsafe {
        if b.len() < size_of::<BITMAPINFOHEADER>() {
            return None;
        }
        let h = std::ptr::read_unaligned(b.as_ptr() as *const BITMAPINFOHEADER);
        let (w, rows) = (h.biWidth, h.biHeight.unsigned_abs());
        if h.biSize < 40 || w <= 0 || rows == 0 || w > 20_000 || rows > 20_000 || w as usize * rows as usize > crate::image::MOST_PIXELS || !matches!(h.biBitCount, 8 | 16 | 24 | 32) {
            return None;
        }
        let colors = if h.biBitCount <= 8 {
            if h.biClrUsed > 0 {
                h.biClrUsed.min(256)
            } else {
                1 << h.biBitCount
            }
        } else {
            h.biClrUsed.min(256)
        };
        let masks = if h.biCompression == BI_BITFIELDS.0 && h.biSize == 40 { 12 } else { 0 };
        let start = h.biSize as usize + masks + colors as usize * 4;
        let stride = (w as usize * h.biBitCount as usize).div_ceil(32) * 4;
        if b.len() < start + stride * rows as usize {
            return None;
        }
        let dc = GetDC(None);
        let bmp = CreateDIBitmap(dc, Some(&h), CBM_INIT as u32, Some(b.as_ptr().add(start) as _), Some(b.as_ptr() as *const BITMAPINFO), DIB_RGB_COLORS);
        ReleaseDC(None, dc);
        let p = crate::image::from_hbitmap(bmp);
        let _ = DeleteObject(bmp.into());
        let mut p = p?;
        p.bgra.as_chunks_mut::<4>().0.iter_mut().for_each(|q| q[3] = 255);
        Some(p)
    }
}

/// The picture on white paper, from the bottom row up.
fn as_dib(p: &Pixels) -> Vec<u8> {
    let h = BITMAPINFOHEADER { biSize: 40, biWidth: p.w as i32, biHeight: p.h as i32, biPlanes: 1, biBitCount: 32, ..Default::default() };
    let mut b = Vec::with_capacity(40 + p.bgra.len());
    b.extend_from_slice(unsafe { std::slice::from_raw_parts(&h as *const _ as *const u8, 40) });
    for row in p.bgra.chunks_exact(p.w as usize * 4).rev() {
        b.extend(row.as_chunks::<4>().0.iter().flat_map(|q| {
            let rest = 255 - q[3];
            [q[0].saturating_add(rest), q[1].saturating_add(rest), q[2].saturating_add(rest), 255]
        }));
    }
    b
}
// The temporary capture window may be gone when the listener asks who copied
// the picture. Match the exact clipboard change, not a time window after PrtSc.
static CAPTURE: AtomicU32 = AtomicU32::new(0);

pub fn is_capture(sequence: u32) -> bool {
    sequence != 0 && CAPTURE.load(Ordering::Acquire) == sequence
}

// BitBlt does not define alpha. Store the crop as an opaque bottom-up CF_DIB,
// leaving out the pixels on either side of each selected row.
fn crop_rows(dst: &mut [u8], src: &[u8], stride: usize, width: usize) {
    for (to, from) in dst.chunks_exact_mut(width).rev().zip(src.chunks(stride)) {
        to.copy_from_slice(&from[..width]);
        for a in to[3..].iter_mut().step_by(4) {
            *a = 255;
        }
    }
}

/// Copy a rectangle from a top-down BGRA frame, starting at its first selected pixel.
/// Prepare the image before locking the clipboard so a large crop cannot block readers.
pub fn write_crop(owner: isize, source: &[u8], stride: usize, w: u32, h: u32) -> bool {
    if w == 0 || h == 0 || w > 20_000 || h > 20_000 || w as usize * h as usize > crate::image::MOST_PIXELS {
        return false;
    }
    let width = w as usize * 4;
    if stride < width || stride.checked_mul(h as usize - 1).and_then(|n| n.checked_add(width)).is_none_or(|n| n > source.len()) {
        return false;
    }
    let header = BITMAPINFOHEADER { biSize: 40, biWidth: w as i32, biHeight: h as i32, biPlanes: 1, biBitCount: 32, ..Default::default() };
    let len = width * h as usize;
    unsafe {
        let Ok(g) = GlobalAlloc(GMEM_MOVEABLE | GMEM_ZEROINIT, len + 40) else { return false };
        let ptr = GlobalLock(g).cast::<u8>();
        if !ptr.is_null() {
            ptr.cast::<BITMAPINFOHEADER>().write_unaligned(header);
            crop_rows(std::slice::from_raw_parts_mut(ptr.add(40), len), source, stride, width);
            let _ = GlobalUnlock(g);
            if let Some(_open) = Open::within(owner, 100) {
                if EmptyClipboard().is_ok() && SetClipboardData(CF_DIB.0 as u32, Some(HANDLE(g.0))).is_ok() {
                    CAPTURE.store(GetClipboardSequenceNumber(), Ordering::Release);
                    return true;
                }
            }
        }
        let _ = GlobalFree(Some(g));
        false
    }
}

#[test]
fn capture_rows_reverse_and_skip_padding() {
    let mut dst = [0; 8];
    crop_rows(&mut dst, &[1, 2, 3, 0, 9, 9, 9, 9, 4, 5, 6, 0], 8, 4);
    assert_eq!(dst, [4, 5, 6, 255, 1, 2, 3, 255]);
    assert!(!is_capture(0));
    assert!(!write_crop(0, &dst, 8, 1, 2));
    assert!(!write_crop(0, &dst, usize::MAX, 1, 2));
    assert!(!write_crop(0, &dst, 3, 1, 1));
}

fn put(format: u32, data: &[u8]) -> bool {
    unsafe {
        let Ok(g) = GlobalAlloc(GMEM_MOVEABLE, data.len()) else { return false };
        let p = GlobalLock(g) as *mut u8;
        if p.is_null() {
            let _ = GlobalFree(Some(g));
            return false;
        }
        std::ptr::copy_nonoverlapping(data.as_ptr(), p, data.len());
        let _ = GlobalUnlock(g);
        if SetClipboardData(format, Some(HANDLE(g.0))).is_ok() {
            true
        } else {
            let _ = GlobalFree(Some(g));
            false
        }
    }
}
pub fn write(owner: isize, c: &Clip) -> bool {
    write_as(owner, c, false)
}
/// The same for a login code or a password: it can be pasted, but Windows is asked not to keep it in its clipboard history
/// or send it to other devices, and other programs that keep what is copied are asked to leave it out.
pub fn write_secret(owner: isize, t: &str) -> bool {
    write_as(owner, &Clip::Text(t.into()), true)
}
fn write_as(owner: isize, c: &Clip, secret: bool) -> bool {
    unsafe {
        let Some(_open) = Open::new(owner) else { return false };
        let _ = EmptyClipboard();
        if secret {
            for name in [w!("ExcludeClipboardContentFromMonitorProcessing"), w!("CanIncludeInClipboardHistory"), w!("CanUploadToCloudClipboard")] {
                // Better not copied than kept where nobody expects it.
                if !put(RegisterClipboardFormatW(name), &0u32.to_le_bytes()) {
                    return false;
                }
            }
        }
        match c {
            Clip::Text(t) => put(CF_UNICODETEXT.0 as u32, &t.encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect::<Vec<_>>()),
            Clip::Files(f) => {
                // DROPFILES: offset 20, unicode names, a double zero at the end.
                let mut b = vec![0u8; 20];
                b[0] = 20;
                b[16] = 1;
                b.extend(f.iter().flat_map(|f| f.encode_utf16().chain([0])).chain([0]).flat_map(u16::to_le_bytes));
                put(CF_HDROP.0 as u32, &b)
            }
            Clip::Image(p) => put(CF_DIB.0 as u32, &as_dib(p)),
            // Both, because half of all programs know only one of them.
            Clip::Png(b) => {
                let plain = crate::image::decode(b, 0).is_ok_and(|p| put(CF_DIB.0 as u32, &as_dib(&p)));
                put(RegisterClipboardFormatW(PNG), b) || plain
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn it_waits_until_the_clipboard_is_left_alone() {
        let rests = |changes: &dyn Fn(u32) -> u32| {
            let n = std::cell::Cell::new(0);
            settled(|| changes(n.get()), || n.set(n.get() + 1));
            n.get()
        };
        assert_eq!(rests(&|_| 7), 6, "nobody is at it");
        assert_eq!(rests(&|n| n.min(4)), 10, "from the last change on");
        assert_eq!(rests(&|n| n), 40, "not forever");
    }
    #[test]
    fn pages_with_passwords_are_told_apart() {
        assert!(from_passwords(b"https://passwords.google.com/entry/1?x=2\0"));
        for other in ["https://www.google.com/search?q=passwords.google.com", "https://passwords.google.com.example.com/", "https://example.com/https://passwords.google.com/", ""] {
            assert!(!from_passwords(other.as_bytes()), "{other}");
        }
    }
    #[test]
    fn captured_text_keeps_its_existing_rules() {
        let bytes = |s: &str| s.encode_utf16().flat_map(u16::to_le_bytes).collect::<Vec<_>>();
        assert_eq!(Reading::Text(bytes("Việt Nam\0discarded")).finish(), Some(Clip::Text("Việt Nam".into())));
        assert_eq!(Reading::Text(bytes("   \0")).finish(), None);
        assert_eq!(Reading::Text(bytes(&"a".repeat(LONGEST))).finish(), None);
    }

    #[test]
    fn transparent_pictures_lie_on_white() {
        // Clear, half red (premultiplied), solid blue, above a row of black.
        let top = [[0, 0, 0, 0], [0, 0, 128, 128], [255, 0, 0, 255]];
        let p = Pixels { w: 3, h: 2, bgra: top.into_iter().chain([[0, 0, 0, 255]; 3]).flatten().collect() };
        let back = dib(&as_dib(&p)).unwrap();
        let want = [[255, 255, 255, 255], [127, 127, 255, 255], [255, 0, 0, 255]];
        assert_eq!((back.w, back.h), (3, 2));
        assert_eq!(back.bgra, want.into_iter().chain([[0, 0, 0, 255]; 3]).flatten().collect::<Vec<u8>>());
    }
    /// A copy is taken while the memory goes away and comes back: an answer or none, never a crash.
    #[test]
    fn memory_that_goes_away_is_no_crash() {
        use windows::Win32::System::Memory::{VirtualAlloc, VirtualFree, MEM_COMMIT, MEM_RELEASE, MEM_RESERVE, PAGE_READWRITE};
        let n = 4 << 20;
        unsafe {
            let p = VirtualAlloc(None, n, MEM_COMMIT | MEM_RESERVE, PAGE_READWRITE);
            let mut v = vec![0u8; n];
            assert!(read_own(p as _, &mut v));
            VirtualFree(p, 0, MEM_RELEASE).unwrap();
            assert!(!read_own(p as _, &mut v));
        }
    }
    #[test]
    fn one_thread_of_ours_at_a_time() {
        // Not the clipboard itself: that is the user's.
        let a = OURS.lock().unwrap_or_else(|e| e.into_inner());
        let t = std::thread::spawn(|| Open::new(0).is_none());
        assert!(t.join().unwrap());
        drop(a);
    }
    #[test]
    fn many_files_are_kept_whole_or_not_at_all() {
        let kept = |n: u32| {
            let paths: Vec<String> = (0..n).map(|i| format!(r"C:\Trip\{i}.jpg")).collect();
            // DROPFILES, as in `write`.
            let mut b = vec![0u8; 20];
            b[0] = 20;
            b[16] = 1;
            b.extend(paths.iter().flat_map(|p| p.encode_utf16().chain([0])).chain([0]).flat_map(u16::to_le_bytes));
            unsafe {
                let g = GlobalAlloc(GMEM_FIXED, b.len()).unwrap();
                std::ptr::copy_nonoverlapping(b.as_ptr(), g.0 as *mut u8, b.len());
                let v = dropped(HDROP(g.0));
                let _ = GlobalFree(Some(g));
                (v == paths, v.len())
            }
        };
        assert_eq!(kept(800), (true, 800));
        assert_eq!(kept(MOST_FILES), (true, 2000));
        assert_eq!(kept(MOST_FILES + 1), (false, 0));
    }
}
