//! Region capture adapted from Smooth Desktop b4948f0. Only the frozen original
//! is copied, never the composited shade, toolbar or selection. No file is saved.
use smooth_platform::clipboard;
use std::{
    ptr::{null, null_mut},
    sync::atomic::{AtomicBool, Ordering},
};
use windows_sys::{
    w,
    Win32::{
        Foundation::*,
        Graphics::Gdi::*,
        UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
    },
};

use crate::ui::{g, Ui};
use smooth_compose::{Align, Bitmap, Gfx, Layer, Painter};
use smooth_core::{
    color::{rgb, Palette},
    i18n::tr,
    rect,
};
use std::rc::Rc;
use windows::core::{h, Interface};
use windows::Win32::System::WinRT::{Composition::ICompositorDesktopInterop, CreateDispatcherQueueController, DispatcherQueueOptions, DQTAT_COM_NONE, DQTYPE_THREAD_CURRENT};
use windows::UI::Composition::{CompositionObject, ContainerVisual, Desktop::DesktopWindowTarget, SpriteVisual};
use windows_numerics::{Vector2, Vector3};

static ACTIVE: AtomicBool = AtomicBool::new(false);
const W: f32 = 368.;
const H: f32 = 76.;
pub(crate) fn draw(p: &Painter, c: &Palette, hover: i32) {
    let a = rect(10., 10., 348., 56.);
    for i in 1..=8 {
        let d = i as f32;
        p.fill(rect(a.x - d, a.y + 2. - d, a.w + 2. * d, a.h + 2. * d), 22. + d, rgb(0).alpha(0.026));
    }
    let alpha = 0.94;
    p.fill_gradient(a, 22., &[(0., c.tint.0.alpha(alpha)), (1., c.tint.1.alpha(alpha + 0.04))], false);
    p.stroke(a.inset(0.5, 0.5), 21.5, 1., c.text.alpha(0.17));
    let area = rect(18., 18., 154., 40.);
    let gap = 5.;
    let full = rect(area.right() + gap, area.y, 128., area.h);
    let close = rect(full.right() + gap, area.y, 40., area.h);
    // Match the five-unit space on either side of the close separator.
    let selected = rect(area.x + 3., area.y + 3., area.w - 3., area.h - 6.);
    p.fill(selected, 12., c.accent.alpha(0.23));
    p.stroke(selected.inset(0.5, 0.5), 11.5, 1., c.accent.alpha(0.42));
    if hover == 1 {
        p.fill(rect(full.x, full.y + 3., full.w - 3., full.h - 6.), 12., c.glow);
    }
    if hover == 2 {
        p.fill(close.inset(3., 3.), 12., c.glow);
    }
    for (r, icon, label, ink) in [(area, '\u{E8C6}', tr("Drag to capture"), c.accent), (full, g::SCREEN, tr("Full screen"), c.text)] {
        p.icon(icon, rect(r.x + 11., r.y, 19., r.h), 15., ink);
        p.text(label, rect(r.x + 34., r.y, r.w - 42., r.h), Ui::style(13., 600, c.text, Align::Center));
    }
    p.fill(rect(full.right() + (gap - 1.) / 2., 28., 1., 20.), 0.5, c.line);
    p.icon(g::CLOSE, close, 12., c.text);
}
struct Toolbar {
    left: i32,
    top: i32,
    w: i32,
    h: i32,
    k: f32,
    looks: Vec<Vec<u8>>,
}
thread_local! {
    /// Where the buttons are on the screen, while they are there.
    static BUTTONS: std::cell::Cell<Option<RECT>> = const { std::cell::Cell::new(None) };
}
/// A cross where something can be selected, the usual arrow over the buttons.
unsafe fn point() {
    unsafe {
        let mut p = POINT::default();
        let over = GetCursorPos(&mut p) != 0 && BUTTONS.get().is_some_and(|r| (r.left..r.right).contains(&p.x) && (r.top..r.bottom).contains(&p.y));
        SetCursor(LoadCursorW(null_mut(), if over { IDC_ARROW } else { IDC_CROSS }));
    }
}
impl Toolbar {
    /// The panel with the buttons, on the screen.
    fn area(&self) -> RECT {
        let at = |v: f32| (v * self.k).round() as i32;
        RECT { left: self.left + at(10.), top: self.top + at(10.), right: self.left + at(358.), bottom: self.top + at(66.) }
    }
    fn hit(&self, x: i32, y: i32) -> i32 {
        let (x, y) = (x as f32 / self.k, y as f32 / self.k);
        if !(10.0..66.0).contains(&y) || !(10.0..358.0).contains(&x) {
            -1
        } else if x >= 307.5 {
            2
        } else if x >= 174.5 {
            1
        } else {
            0
        }
    }
}
fn toolbar(app: &crate::app::App) -> Option<Toolbar> {
    let s = app.screen(app.here())?;
    let k = s.m.scale.min(s.m.w as f32 / W).min(s.m.h as f32 / (H + 14.));
    if !k.is_finite() || k < 0.5 {
        return None;
    }
    let (w, h) = ((W * k).round() as i32, (H * k).round() as i32);
    let left = s.m.x + (s.m.w - w) / 2;
    let top = s.m.y + (14. * k).round() as i32;
    let looks = (0..3).map(|i| app.gfx.offscreen(w as u32, h as u32, k, |p| draw(p, &app.st.pal, i)).ok()).collect::<Option<Vec<_>>>()?;
    Some(Toolbar { left, top, w, h, k, looks })
}

struct Session;
impl Drop for Session {
    fn drop(&mut self) {
        ACTIVE.store(false, Ordering::Release);
    }
}

pub fn start(app: &mut crate::app::App) {
    if ACTIVE.swap(true, Ordering::AcqRel) {
        return;
    }
    let session = Session;
    let tool = toolbar(app);
    let worker = std::thread::Builder::new().name("capture".into()).spawn(move || {
        let _session = session;
        unsafe {
            use windows::Win32::System::WinRT::{RoInitialize, RoUninitialize, RO_INIT_MULTITHREADED};
            if RoInitialize(RO_INIT_MULTITHREADED).is_err() {
                smooth_platform::util::open("ms-screenclip:");
                return;
            }
            if !tool.is_some_and(|bar| run(bar)) {
                smooth_platform::util::open("ms-screenclip:");
            }
            RoUninitialize();
        }
    });
    if worker.is_err() {
        smooth_platform::util::open("ms-screenclip:");
    }
}

fn selection(a: (i32, i32), b: (i32, i32)) -> RECT {
    RECT { left: a.0.min(b.0), top: a.1.min(b.1), right: a.0.max(b.0), bottom: a.1.max(b.1) }
}

/// What lies around `r` in a picture as large as `all`: above, below, left and right of it.
fn around(all: RECT, r: RECT) -> [RECT; 4] {
    [RECT { bottom: r.top, ..all }, RECT { top: r.bottom, ..all }, RECT { top: r.top, bottom: r.bottom, right: r.left, ..all }, RECT { top: r.top, bottom: r.bottom, left: r.right, ..all }]
}
/// Its outline, `line` wide and inside of it.
fn outline(r: RECT, line: i32) -> [RECT; 4] {
    let line = line.min(r.right - r.left).min(r.bottom - r.top).max(0);
    [RECT { bottom: r.top + line, ..r }, RECT { top: r.bottom - line, ..r }, RECT { right: r.left + line, ..r }, RECT { left: r.right - line, ..r }]
}

/// The shade, the selection and the toolbar, over the picture of the screens. Windows moves them: all of them in the same
/// frame, at the rate of the screen, and nothing is painted while the mouse moves.
struct Sheet {
    _target: DesktopWindowTarget,
    shade: [SpriteVisual; 4],
    line: [SpriteVisual; 4],
    thick: i32,
    all: RECT,
    bar: ContainerVisual,
    faces: Vec<Layer>,
    gfx: Rc<Gfx>,
}
impl Sheet {
    fn new(over: HWND, all: RECT, tool: &mut Toolbar, at: (i32, i32)) -> windows::core::Result<Sheet> {
        let gfx = Gfx::new()?;
        let c = &gfx.compositor;
        let target = unsafe { c.cast::<ICompositorDesktopInterop>()?.CreateDesktopWindowTarget(windows::Win32::Foundation::HWND(over), false)? };
        let root = c.CreateContainerVisual()?;
        target.SetRoot(&root)?;
        let flat = |r, g, b, a| -> windows::core::Result<[SpriteVisual; 4]> {
            let brush = c.CreateColorBrushWithColor(windows::UI::Color { A: a, R: r, G: g, B: b })?;
            let one = || -> windows::core::Result<SpriteVisual> {
                let v = c.CreateSpriteVisual()?;
                v.SetBrush(&brush)?;
                root.Children()?.InsertAtTop(&v)?;
                Ok(v)
            };
            Ok([one()?, one()?, one()?, one()?])
        };
        let (shade, line) = (flat(0x08, 0x0c, 0x14, 99)?, flat(0x86, 0xd7, 0xff, 255)?);
        // Its three looks, one for each button under the pointer.
        let bar = c.CreateContainerVisual()?;
        root.Children()?.InsertAtTop(&bar)?;
        let size = (tool.w as f32, tool.h as f32);
        let faces = std::mem::take(&mut tool.looks)
            .into_iter()
            .map(|look| {
                let b = Bitmap::new(tool.w as u32, tool.h as u32, look);
                let face = gfx.layer()?;
                face.paint(size.0, size.1, 1.0, |p| p.image(&b, rect(0.0, 0.0, size.0, size.1), 0.0, 1.0))?;
                face.visual.SetOpacity(0.0)?;
                bar.Children()?.InsertAtTop(&face.visual)?;
                Ok(face)
            })
            .collect::<windows::core::Result<Vec<_>>>()?;
        let place = |y: f32| Vector3 { X: at.0 as f32, Y: at.1 as f32 + y, Z: 0.0 };
        bar.SetOffset(place(0.0))?;
        let ease = c.CreateCubicBezierEasingFunction(Vector2 { X: 0.2, Y: 0.8 }, Vector2 { X: 0.2, Y: 1.0 })?;
        let time = std::time::Duration::from_millis(220);
        let slide = c.CreateVector3KeyFrameAnimation()?;
        slide.InsertKeyFrame(0.0, place(-12.0 * tool.k))?;
        slide.InsertKeyFrameWithEasingFunction(1.0, place(0.0), &ease)?;
        slide.SetDuration(time.into())?;
        bar.StartAnimation(h!("Offset"), &slide)?;
        let show = |v: &windows::core::IInspectable, time: std::time::Duration| -> windows::core::Result<()> {
            let a = c.CreateScalarKeyFrameAnimation()?;
            a.InsertKeyFrame(0.0, 0.0)?;
            a.InsertKeyFrameWithEasingFunction(1.0, 1.0, &ease)?;
            a.SetDuration(time.into())?;
            v.cast::<CompositionObject>()?.StartAnimation(h!("Opacity"), &a)
        };
        show(&bar.cast()?, time)?;
        for s in &shade {
            show(&s.cast()?, std::time::Duration::from_millis(90))?;
        }
        let sheet = Sheet { _target: target, shade, line, thick: tool.k.round().max(1.0) as i32, all, bar, faces, gfx };
        sheet.select(RECT::default())?;
        sheet.point(0)?;
        Ok(sheet)
    }
    fn select(&self, r: RECT) -> windows::core::Result<()> {
        let put = |v: &SpriteVisual, r: RECT| -> windows::core::Result<()> {
            v.SetOffset(Vector3 { X: r.left as f32, Y: r.top as f32, Z: 0.0 })?;
            v.SetSize(Vector2 { X: (r.right - r.left).max(0) as f32, Y: (r.bottom - r.top).max(0) as f32 })
        };
        for (v, r) in self.shade.iter().zip(around(self.all, r)).chain(self.line.iter().zip(outline(r, self.thick))) {
            put(v, r)?;
        }
        Ok(())
    }
    /// The button under the pointer looks like it.
    fn point(&self, at: i32) -> windows::core::Result<()> {
        for (i, f) in self.faces.iter().enumerate() {
            f.visual.SetOpacity((i as i32 == at) as i32 as f32)?;
        }
        Ok(())
    }
}
impl Drop for Sheet {
    fn drop(&mut self) {
        let _ = self.gfx.compositor.Close();
    }
}

/// The cross all the time, and never an empty background.
unsafe extern "system" fn proc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        match m {
            WM_SETCURSOR => {
                point();
                1
            }
            WM_ERASEBKGND => 1,
            // The snapshot no longer fits if the screen arrangement changes.
            WM_DISPLAYCHANGE | WM_CLOSE => {
                PostQuitMessage(0);
                0
            }
            _ => DefWindowProcW(h, m, wp, lp),
        }
    }
}

/// Is the button that selects held down? Asked of the mouse itself, whatever windows were told.
fn pressed() -> bool {
    unsafe { GetAsyncKeyState(if GetSystemMetrics(SM_SWAPBUTTON) != 0 { VK_RBUTTON } else { VK_LBUTTON } as i32) < 0 }
}
/// Ends the selection when its button is up, though nobody said so.
const LOOK: usize = 2;

// Return false only for setup failure. Cancellation and focus loss must never
// start a second capture tool or replace the user's clipboard.
unsafe fn run(mut bar: Toolbar) -> bool {
    unsafe {
        let (x, y, w, h) = (GetSystemMetrics(SM_XVIRTUALSCREEN), GetSystemMetrics(SM_YVIRTUALSCREEN), GetSystemMetrics(SM_CXVIRTUALSCREEN), GetSystemMetrics(SM_CYVIRTUALSCREEN));
        if w <= 0 || h <= 0 || w > 20_000 || h > 20_000 || w as usize * h as usize > (128 << 20) {
            return false;
        }
        let Ok(module) = windows::Win32::System::LibraryLoader::GetModuleHandleW(None) else { return false };
        let screen = GetDC(null_mut());
        if screen.is_null() {
            return false;
        }
        let mem = CreateCompatibleDC(screen);
        let mut info = BITMAPINFO::default();
        info.bmiHeader = BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, ..Default::default() };
        let mut bits = null_mut();
        let bmp = CreateDIBSection(screen, &info, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
        let old = SelectObject(mem, bmp);
        let ok = !mem.is_null() && !bmp.is_null() && !old.is_null() && !bits.is_null() && BitBlt(mem, 0, 0, w, h, screen, x, y, SRCCOPY | CAPTUREBLT) != 0 && GdiFlush() != 0;
        ReleaseDC(null_mut(), screen);
        let mut handled = false;
        let mut failed_copy = false;
        let options = DispatcherQueueOptions { dwSize: size_of::<DispatcherQueueOptions>() as u32, threadType: DQTYPE_THREAD_CURRENT, apartmentType: DQTAT_COM_NONE };
        if let Some(queue) = ok.then(|| CreateDispatcherQueueController(options).ok()).flatten() {
            // The one below shows the picture of the screens and hears the mouse; the one above lets it through.
            let class = w!("SmoothPersonalCapture");
            RegisterClassW(&WNDCLASSW { hInstance: module.0, lpfnWndProc: Some(proc), lpszClassName: class, ..Default::default() });
            let window =
                |ex: u32| CreateWindowExW(ex | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_LAYERED, class, w!("Smooth Screenshot"), WS_POPUP, x, y, w, h, null_mut(), null_mut(), module.0, null());
            let hwnd = window(0);
            let over = window(WS_EX_NOREDIRECTIONBITMAP | WS_EX_TRANSPARENT | WS_EX_NOACTIVATE);
            let (left, top) = (bar.left - x, bar.top - y);
            let whole = selection((0, 0), (w, h));
            let sheet = if hwnd.is_null() || over.is_null() { None } else { Sheet::new(over, whole, &mut bar, (left, top)).ok() };
            if let Some(sheet) = sheet {
                let previous = GetForegroundWindow();
                let picture = |dc: HDC| BitBlt(dc, 0, 0, w, h, mem, 0, 0, SRCCOPY);
                // Nobody sees the empty window before the picture is in it.
                SetLayeredWindowAttributes(hwnd, 0, 0, LWA_ALPHA);
                SetLayeredWindowAttributes(over, 0, 255, LWA_ALPHA);
                ShowWindow(hwnd, SW_SHOW);
                if GetForegroundWindow() != hwnd && SetForegroundWindow(hwnd) == 0 {
                    smooth_platform::util::foreground(windows::Win32::Foundation::HWND(hwnd));
                }
                SetFocus(hwnd);
                UpdateWindow(hwnd);
                let dc = GetDC(hwnd);
                let ready = !dc.is_null() && picture(dc) != 0 && GdiFlush() != 0;
                let ready =
                    ready && SetLayeredWindowAttributes(hwnd, 0, 255, LWA_ALPHA) != 0 && SetWindowPos(over, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW) != 0;
                BUTTONS.set(Some(bar.area()));
                point();
                let intro = std::time::Instant::now();
                let mut origin = None;
                let mut held = false;
                let mut last = RECT::default();
                let mut hover = 0;
                handled = ready && SetTimer(hwnd, 1, 250, None) != 0 && GetForegroundWindow() == hwnd;
                let mut msg = MSG::default();
                let mut escaped = false;
                let chosen = loop {
                    if !handled || GetMessageW(&mut msg, null_mut(), 0, 0) <= 0 || (origin.is_none() && GetForegroundWindow() != hwnd) {
                        break None;
                    }
                    if msg.hwnd != hwnd {
                        DispatchMessageW(&msg);
                        continue;
                    }
                    match msg.message {
                        WM_TIMER if msg.wParam == LOOK => {
                            let Some(a) = origin else { continue };
                            if GetAsyncKeyState(VK_ESCAPE as i32) < 0 { escaped = true; break None; }
                            let down = pressed();
                            if !down && !held { break None; }
                            let mut p = POINT::default();
                            if GetCursorPos(&mut p) == 0 { break None; }
                            let r = selection(a, ((p.x - x).clamp(0, w), (p.y - y).clamp(0, h)));
                            if !down {
                                break (r.right > r.left && r.bottom > r.top).then_some(r);
                            }
                            held = true;
                            if (r.left, r.top, r.right, r.bottom) != (last.left, last.top, last.right, last.bottom) {
                                let _ = sheet.select(r);
                                last = r;
                            }
                        }
                        WM_TIMER if intro.elapsed().as_secs() < 90 => continue,
                        WM_TIMER | WM_RBUTTONDOWN | WM_CLOSE => break None,
                        WM_KEYDOWN if msg.wParam == VK_ESCAPE as usize => { escaped = true; break None; }
                        WM_KEYDOWN if msg.wParam == VK_RETURN as usize && origin.is_none() => break Some(whole),
                        WM_LBUTTONDOWN | WM_MOUSEMOVE | WM_LBUTTONUP => {
                            // Skip stale mouse samples without pulling a move past button-up.
                            if msg.message == WM_MOUSEMOVE {
                                let mut next = MSG::default();
                                while PeekMessageW(&mut next, hwnd, WM_MOUSEFIRST, WM_MOUSELAST, PM_NOREMOVE) != 0 && next.message == WM_MOUSEMOVE {
                                    if PeekMessageW(&mut msg, hwnd, WM_MOUSEMOVE, WM_MOUSEMOVE, PM_REMOVE) == 0 {
                                        break;
                                    }
                                }
                            }
                            let pos = ((msg.lParam as i16 as i32).clamp(0, w), ((msg.lParam >> 16) as i16 as i32).clamp(0, h));
                            let hit = bar.hit(pos.0 - left, pos.1 - top);
                            if origin.is_none() && msg.message == WM_MOUSEMOVE && hover != hit.max(0) {
                                hover = hit.max(0);
                                let _ = sheet.point(hover);
                            }
                            if msg.message == WM_LBUTTONDOWN {
                                match hit {
                                    2 => break None,
                                    1 => break Some(whole),
                                    0 => continue,
                                    _ => {}
                                }
                                origin = Some(pos);
                                held = pressed();
                                SetTimer(hwnd, LOOK, 60, None);
                                BUTTONS.set(None);
                                SetCapture(hwnd);
                                let _ = sheet.bar.SetIsVisible(false);
                            }
                            if let Some(a) = origin {
                                let r = selection(a, pos);
                                if msg.message == WM_LBUTTONUP {
                                    break (r.right > r.left && r.bottom > r.top).then_some(r);
                                }
                                if (r.left, r.top, r.right, r.bottom) != (last.left, last.top, last.right, last.bottom) {
                                    let _ = sheet.select(r);
                                    last = r;
                                }
                            }
                        }
                        WM_PAINT => {
                            ValidateRect(hwnd, null());
                            picture(dc);
                        }
                        _ => {
                            DispatchMessageW(&msg);
                        }
                    }
                };
                KillTimer(hwnd, LOOK);
                KillTimer(hwnd, 1);
                ReleaseCapture();
                ReleaseDC(hwnd, dc);
                if escaped {
                    ShowWindow(over, SW_HIDE);
                    SetLayeredWindowAttributes(hwnd, 0, 0, LWA_ALPHA);
                    while GetForegroundWindow() == hwnd && smooth_platform::util::escape_down() {
                        while PeekMessageW(&mut msg, hwnd, WM_KEYFIRST, WM_KEYLAST, PM_REMOVE) != 0 {}
                        std::thread::sleep(std::time::Duration::from_millis(8));
                    }
                }
                if GetForegroundWindow() == hwnd && !previous.is_null() && IsWindowVisible(previous) != 0 && IsIconic(previous) == 0 {
                    SetForegroundWindow(previous);
                }
                ShowWindow(over, SW_HIDE);
                ShowWindow(hwnd, SW_HIDE);
                if let Some(r) = chosen {
                    GdiFlush();
                    let stride = w as usize * 4;
                    let data = std::slice::from_raw_parts(bits as *const u8, stride * h as usize);
                    let start = r.top as usize * stride + r.left as usize * 4;
                    failed_copy = !clipboard::write_crop(hwnd as isize, &data[start..], stride, (r.right - r.left) as u32, (r.bottom - r.top) as u32);
                }
            }
            for h in [over, hwnd] {
                if !h.is_null() {
                    DestroyWindow(h);
                }
            }
            UnregisterClassW(class, module.0);
            let _ = queue.ShutdownQueueAsync();
        }
        if !old.is_null() {
            SelectObject(mem, old);
        }
        if !bmp.is_null() {
            DeleteObject(bmp);
        }
        if !mem.is_null() {
            DeleteDC(mem);
        }
        if failed_copy {
            let message: Vec<u16> = tr("Could not copy the screenshot. Try again.").encode_utf16().chain([0]).collect();
            MessageBoxW(null_mut(), message.as_ptr(), w!("Smooth Desktop Personal"), MB_OK | MB_ICONWARNING);
        }
        handled
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// How often each pixel of a small screen is covered.
    fn covered(parts: &[RECT]) -> Vec<u8> {
        let mut v = vec![0; 20 * 12];
        for r in parts {
            for y in r.top..r.bottom {
                for x in r.left..r.right {
                    v[(y * 20 + x) as usize] += 1;
                }
            }
        }
        v
    }
    #[test]
    fn the_shade_leaves_out_the_selection_and_nothing_twice() {
        let all = selection((0, 0), (20, 12));
        for r in [selection((3, 4), (9, 10)), selection((0, 0), (20, 12)), selection((5, 5), (5, 5)), selection((0, 3), (20, 4)), selection((19, 11), (20, 12)), RECT::default()] {
            let mut parts = around(all, r).to_vec();
            parts.push(r);
            assert!(covered(&parts).iter().all(|n| *n == 1), "{:?}", (r.left, r.top, r.right, r.bottom));
        }
    }
    #[test]
    fn the_outline_stays_inside_the_selection() {
        for r in [selection((3, 4), (9, 10)), selection((3, 4), (4, 10)), selection((3, 4), (3, 9)), selection((3, 4), (5, 6))] {
            for line in 1..4 {
                for q in outline(r, line) {
                    assert!(q.left >= r.left && q.right <= r.right && q.top >= r.top && q.bottom <= r.bottom);
                }
            }
        }
    }
    #[test]
    fn toolbar_follows_a_secondary_display_above_and_left_of_primary() {
        let bar = Toolbar { left: -1600, top: -970, w: 552, h: 114, k: 1.5, looks: vec![] };
        let r = bar.area();
        assert_eq!((r.left, r.top), (-1585, -955));
        for (x, expected) in [(0, -1), (60, 0), (270, 1), (498, 2), (550, -1)] {
            assert_eq!(bar.hit(x, 60), expected);
        }
    }
    #[test]
    fn crop_in_any_direction() {
        for (a, b) in [((3, 4), (30, 40)), ((30, 4), (3, 40)), ((30, 40), (3, 4)), ((3, 40), (30, 4))] {
            let r = selection(a, b);
            assert_eq!((r.left, r.top, r.right, r.bottom), (3, 4, 30, 40));
        }
    }
}
