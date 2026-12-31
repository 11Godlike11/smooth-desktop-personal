//! Native Windows Precision Touchpad multi-finger gesture reader via Raw Input HID.
//! Runs on its own message-only window thread; costs zero CPU while the touchpad is idle.
use crate::Post;
use smooth_core::gesture::{Frames, Gesture, Recognizer};
use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};
use windows::core::w;
use windows::Win32::Devices::HumanInterfaceDevice::*;
use windows::Win32::Foundation::*;
use windows::Win32::System::SystemInformation::GetTickCount64;
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::Input::*;
use windows::Win32::UI::WindowsAndMessaging::*;

pub static ENABLED: AtomicBool = AtomicBool::new(false);
static THREAD: AtomicU32 = AtomicU32::new(0);

const USAGE_PAGE_GENERIC: u16 = 0x01;
const USAGE_PAGE_DIGITIZER: u16 = 0x0D;
const USAGE_TOUCHPAD: u16 = 0x05;
const USAGE_X: u16 = 0x30;
const USAGE_Y: u16 = 0x31;
const USAGE_TIP_SWITCH: u16 = 0x42;
const USAGE_CONTACT_COUNT: u16 = 0x54;

struct ContactCap {
    collection: u16,
    min_x: i32,
    max_x: i32,
    min_y: i32,
    max_y: i32,
}

struct DeviceCaps {
    preparsed: Vec<u8>,
    count_collection: u16,
    contacts: Vec<ContactCap>,
}

impl DeviceCaps {
    unsafe fn load(device: HANDLE) -> Option<Self> {
        let mut size = 0u32;
        if GetRawInputDeviceInfoW(Some(device), RIDI_PREPARSEDDATA, None, &mut size) != 0 || size == 0 {
            return None;
        }
        let mut preparsed = vec![0u8; size as usize];
        if GetRawInputDeviceInfoW(Some(device), RIDI_PREPARSEDDATA, Some(preparsed.as_mut_ptr() as _), &mut size) == u32::MAX {
            return None;
        }
        let pp = PHIDP_PREPARSED_DATA(preparsed.as_mut_ptr() as _);
        let mut caps = HIDP_CAPS::default();
        if HidP_GetCaps(pp, &mut caps) != HIDP_STATUS_SUCCESS {
            return None;
        }
        let mut num = caps.NumberInputValueCaps;
        if num == 0 {
            return None;
        }
        let mut vcaps = vec![HIDP_VALUE_CAPS::default(); num as usize];
        if HidP_GetValueCaps(HidP_Input, vcaps.as_mut_ptr(), &mut num, pp) != HIDP_STATUS_SUCCESS {
            return None;
        }
        vcaps.truncate(num as usize);

        let mut count_collection = 0u16;
        let mut xs: HashMap<u16, (i32, i32)> = HashMap::new();
        let mut ys: HashMap<u16, (i32, i32)> = HashMap::new();

        for vc in &vcaps {
            let (u_min, u_max) = if vc.IsRange {
                (vc.Anonymous.Range.UsageMin, vc.Anonymous.Range.UsageMax)
            } else {
                (vc.Anonymous.NotRange.Usage, vc.Anonymous.NotRange.Usage)
            };
            let lo = vc.LogicalMin;
            let hi = vc.LogicalMax.max(lo.saturating_add(1));
            if vc.UsagePage == USAGE_PAGE_DIGITIZER && u_min <= USAGE_CONTACT_COUNT && USAGE_CONTACT_COUNT <= u_max {
                count_collection = vc.LinkCollection;
            } else if vc.UsagePage == USAGE_PAGE_GENERIC && vc.LinkCollection > 0 {
                if u_min <= USAGE_X && USAGE_X <= u_max {
                    xs.insert(vc.LinkCollection, (lo, hi));
                }
                if u_min <= USAGE_Y && USAGE_Y <= u_max {
                    ys.insert(vc.LinkCollection, (lo, hi));
                }
            }
        }

        let mut collections: Vec<u16> = xs.keys().copied().filter(|k| ys.contains_key(k)).collect();
        collections.sort_unstable();
        if collections.is_empty() {
            return None;
        }
        let contacts = collections
            .into_iter()
            .map(|c| {
                let (min_x, max_x) = xs[&c];
                let (min_y, max_y) = ys[&c];
                ContactCap { collection: c, min_x, max_x, min_y, max_y }
            })
            .collect();
        Some(Self { preparsed, count_collection, contacts })
    }

    unsafe fn parse_report(&self, report: &mut [u8]) -> (usize, Vec<Option<(f32, f32)>>) {
        let pp = PHIDP_PREPARSED_DATA(self.preparsed.as_ptr() as _);
        let mut count_val = 0u32;
        let _ = HidP_GetUsageValue(HidP_Input, USAGE_PAGE_DIGITIZER, Some(self.count_collection), USAGE_CONTACT_COUNT, &mut count_val, pp, report);

        let mut pts = Vec::with_capacity(self.contacts.len());
        let mut usages = [0u16; 16];
        for c in &self.contacts {
            let mut n = usages.len() as u32;
            let tip = HidP_GetUsages(HidP_Input, USAGE_PAGE_DIGITIZER, Some(c.collection), usages.as_mut_ptr(), &mut n, pp, report) == HIDP_STATUS_SUCCESS
                && usages[..n as usize].contains(&USAGE_TIP_SWITCH);
            if !tip {
                pts.push(None);
                continue;
            }
            let (mut rx, mut ry) = (0u32, 0u32);
            if HidP_GetUsageValue(HidP_Input, USAGE_PAGE_GENERIC, Some(c.collection), USAGE_X, &mut rx, pp, report) == HIDP_STATUS_SUCCESS
                && HidP_GetUsageValue(HidP_Input, USAGE_PAGE_GENERIC, Some(c.collection), USAGE_Y, &mut ry, pp, report) == HIDP_STATUS_SUCCESS
            {
                let nx = (((rx as i32).saturating_sub(c.min_x)) as f32 / (c.max_x.saturating_sub(c.min_x)).max(1) as f32).clamp(0.0, 1.0);
                let ny = (((ry as i32).saturating_sub(c.min_y)) as f32 / (c.max_y.saturating_sub(c.min_y)).max(1) as f32).clamp(0.0, 1.0);
                pts.push(Some((nx, ny)));
            } else {
                pts.push(None);
            }
        }
        (count_val as usize, pts)
    }
}

#[derive(Default)]
struct State {
    post: Option<Post<Gesture>>,
    devices: HashMap<isize, Option<DeviceCaps>>,
    buf: Vec<u64>,
    recognizer: Recognizer,
    frames: Frames,
}

thread_local! {
    static STATE: RefCell<State> = RefCell::new(State::default());
}

unsafe extern "system" fn wnd_proc(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    if msg == WM_INPUT && ENABLED.load(Relaxed) {
        handle_input(HRAWINPUT(l.0 as _));
        // DefWindowProc releases foreground raw input resources.
    }
    DefWindowProcW(hwnd, msg, w, l)
}

unsafe fn handle_input(handle: HRAWINPUT) {
    STATE.with_borrow_mut(|st| {
        let mut size = 0u32;
        if GetRawInputData(handle, RID_INPUT, None, &mut size, size_of::<RAWINPUTHEADER>() as u32) != 0 || size == 0 {
            return;
        }
        // GetRawInputData requires aligned storage. Read the fixed fields before borrowing the reports.
        let words = (size as usize).div_ceil(8);
        if st.buf.len() < words {
            st.buf.resize(words, 0);
        }
        let got = GetRawInputData(handle, RID_INPUT, Some(st.buf.as_mut_ptr() as _), &mut size, size_of::<RAWINPUTHEADER>() as u32);
        let offset = std::mem::offset_of!(RAWINPUT, data) + std::mem::offset_of!(RAWHID, bRawData);
        if got == u32::MAX || got as usize <= offset || got as usize > st.buf.len() * 8 {
            return;
        }
        let ptr = st.buf.as_mut_ptr().cast::<RAWINPUT>();
        let header = std::ptr::addr_of!((*ptr).header).read();
        if header.dwType != RIM_TYPEHID.0 {
            return;
        }
        let caps = st.devices.entry(header.hDevice.0 as isize).or_insert_with(|| DeviceCaps::load(header.hDevice));
        let Some(caps) = caps.as_ref() else { return };
        let stride = std::ptr::addr_of!((*ptr).data.hid.dwSizeHid).read() as usize;
        let count = std::ptr::addr_of!((*ptr).data.hid.dwCount).read() as usize;
        let Some(len) = stride.checked_mul(count).filter(|&n| n > 0 && n <= got as usize - offset) else { return };
        let reports = std::slice::from_raw_parts_mut(ptr.cast::<u8>().add(offset), len);
        let now = GetTickCount64();
        for report in reports.chunks_exact_mut(stride) {
            let (count, places) = caps.parse_report(report);
            if let Some(g) = st.frames.report(count, &places).and_then(|(n, x, y)| st.recognizer.feed(n, x, y, now)) {
                if let Some(post) = &st.post {
                    post(g);
                }
            }
        }
    });
}

/// Start listening for Precision Touchpad Raw Input. No-op if already started.
pub fn start(post: Post<Gesture>) {
    if THREAD.load(Relaxed) != 0 {
        return;
    }
    let (tx, rx) = std::sync::mpsc::channel();
    crate::util::thread("touchpad", move || unsafe {
        let class_name = w!("SmoothTouchpadRawInput");
        let wc = WNDCLASSW {
            lpfnWndProc: Some(wnd_proc),
            lpszClassName: class_name,
            ..Default::default()
        };
        let _ = RegisterClassW(&wc);
        let hwnd = match CreateWindowExW(WINDOW_EX_STYLE(0), class_name, w!(""), WINDOW_STYLE(0), 0, 0, 0, 0, Some(HWND_MESSAGE), None, None, None) {
            Ok(h) => h,
            Err(_) => {
                let _ = tx.send(());
                return;
            }
        };
        let rid = [RAWINPUTDEVICE {
            usUsagePage: USAGE_PAGE_DIGITIZER,
            usUsage: USAGE_TOUCHPAD,
            dwFlags: RIDEV_INPUTSINK,
            hwndTarget: hwnd,
        }];
        if RegisterRawInputDevices(&rid, size_of::<RAWINPUTDEVICE>() as u32).is_err() {
            let _ = DestroyWindow(hwnd);
            let _ = tx.send(());
            return;
        }
        STATE.with_borrow_mut(|st| st.post = Some(post));
        THREAD.store(GetCurrentThreadId(), Relaxed);
        let _ = tx.send(());
        let mut m = MSG::default();
        while GetMessageW(&mut m, None, 0, 0).0 > 0 {
            let _ = TranslateMessage(&m);
            DispatchMessageW(&m);
        }
        let remove = [RAWINPUTDEVICE { dwFlags: RIDEV_REMOVE, hwndTarget: HWND::default(), ..rid[0] }];
        let _ = RegisterRawInputDevices(&remove, size_of::<RAWINPUTDEVICE>() as u32);
        let _ = DestroyWindow(hwnd);
        STATE.with_borrow_mut(|st| *st = State::default());
        THREAD.store(0, Relaxed);
    });
    let _ = rx.recv_timeout(std::time::Duration::from_secs(2));
}

/// Stop the touchpad Raw Input thread.
pub fn stop() {
    ENABLED.store(false, Relaxed);
    let t = THREAD.load(Relaxed);
    if t != 0 {
        unsafe {
            let _ = PostThreadMessageW(t, WM_QUIT, WPARAM(0), LPARAM(0));
        }
        for _ in 0..50 {
            if THREAD.load(Relaxed) == 0 {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
    }
}
