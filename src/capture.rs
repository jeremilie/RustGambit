use eframe::egui::{Rect, pos2};
use image::RgbImage;
fn rgb(bytes: &[u8], w: u32, h: u32) -> RgbImage {
    let mut img = RgbImage::new(w, h);
    for (p, b) in img.pixels_mut().zip(bytes.as_chunks::<4>().0) {
        p.0 = [b[2], b[1], b[0]]
    }
    img
}
#[cfg(target_os = "macos")]
mod platform {
    use super::*;
    use std::{
        ffi::{CStr, c_char},
        sync::mpsc,
        time::Duration,
    };
    type Reply = mpsc::Sender<Result<RgbImage, String>>;
    unsafe extern "C" {
        fn rg_screens(rects: *mut f64) -> i32;
        fn rg_present_overlay();
        fn rg_mouse_down() -> bool;
        fn rg_screen_access() -> bool;
        fn rg_request_screen_access() -> bool;
        fn rg_capture(
            x: f64,
            y: f64,
            token: u64,
            done: extern "C" fn(u64, *const u8, usize, usize, *const c_char),
        );
    }
    pub fn screens() -> Vec<Rect> {
        let mut r = [0.; 128];
        let n = unsafe { rg_screens(r.as_mut_ptr()) };
        r.as_chunks::<4>()
            .0
            .iter()
            .take(n as usize)
            .map(|v| {
                Rect::from_min_size(
                    pos2(v[0] as f32, v[1] as f32),
                    eframe::egui::vec2(v[2] as f32, v[3] as f32),
                )
            })
            .collect()
    }
    pub fn present() {
        unsafe { rg_present_overlay() }
    }
    pub fn access() -> bool {
        unsafe { rg_screen_access() || rg_request_screen_access() }
    }
    pub fn down() -> bool {
        unsafe { rg_mouse_down() }
    }
    extern "C" fn done(token: u64, data: *const u8, w: usize, h: usize, err: *const c_char) {
        // ScreenCaptureKit completes exactly once. Copy its borrowed bitmap before returning.
        unsafe {
            let tx = Box::from_raw(token as *mut Reply);
            let result = if data.is_null() {
                Err(CStr::from_ptr(err).to_string_lossy().into_owned())
            } else {
                Ok(rgb(
                    std::slice::from_raw_parts(data, w * h * 4),
                    w as u32,
                    h as u32,
                ))
            };
            let _ = tx.send(result);
        }
    }
    pub fn capture(screen: Rect) -> Result<RgbImage, String> {
        let (tx, rx) = mpsc::channel::<Result<RgbImage, String>>();
        let p = screen.center();
        unsafe {
            rg_capture(
                p.x as f64,
                p.y as f64,
                Box::into_raw(Box::new(tx)) as u64,
                done,
            )
        }
        rx.recv_timeout(Duration::from_secs(4))
            .map_err(|e| e.to_string())?
    }
}
#[cfg(windows)]
mod platform {
    use super::*;
    use std::ptr::null_mut;
    use windows_sys::Win32::{
        Foundation::*,
        Graphics::Gdi::*,
        UI::{Input::KeyboardAndMouse::GetAsyncKeyState, WindowsAndMessaging::*},
    };
    fn scale() -> f32 {
        unsafe { windows_sys::Win32::UI::HiDpi::GetDpiForSystem().max(96) as f32 / 96. }
    }
    pub fn screens() -> Vec<Rect> {
        unsafe extern "system" fn monitor(_: HMONITOR, _: HDC, r: *mut RECT, data: LPARAM) -> BOOL {
            unsafe {
                let r = *r;
                (*(data as *mut Vec<Rect>)).push(Rect::from_min_max(
                    pos2(r.left as f32, r.top as f32) / scale(),
                    pos2(r.right as f32, r.bottom as f32) / scale(),
                ));
            }
            1
        }
        let mut out = Vec::<Rect>::new();
        unsafe {
            EnumDisplayMonitors(
                null_mut(),
                std::ptr::null(),
                Some(monitor),
                &mut out as *mut _ as isize,
            );
        }
        out
    }
    pub fn present() {
        unsafe extern "system" fn exclude(h: HWND, _: LPARAM) -> BOOL {
            unsafe {
                let mut pid = 0;
                GetWindowThreadProcessId(h, &mut pid);
                if pid == std::process::id() {
                    SetWindowDisplayAffinity(h, WDA_EXCLUDEFROMCAPTURE);
                }
            }
            1
        }
        unsafe {
            EnumWindows(Some(exclude), 0);
        }
    }
    pub fn down() -> bool {
        unsafe { GetAsyncKeyState(1) < 0 }
    }
    pub fn access() -> bool {
        true
    }
    pub fn capture(r: Rect) -> Result<RgbImage, String> {
        let r = Rect::from_min_max((r.min * scale()).round(), (r.max * scale()).round());
        let (w, h) = (r.width() as i32, r.height() as i32);
        unsafe {
            let dc = GetDC(null_mut());
            let mem = CreateCompatibleDC(dc);
            let mut info: BITMAPINFO = std::mem::zeroed();
            info.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
            info.bmiHeader.biWidth = w;
            info.bmiHeader.biHeight = -h;
            info.bmiHeader.biPlanes = 1;
            info.bmiHeader.biBitCount = 32;
            let mut data = null_mut();
            let bitmap = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut data, null_mut(), 0);
            let old = SelectObject(mem, bitmap);
            let result = if !data.is_null()
                && !old.is_null()
                && BitBlt(mem, 0, 0, w, h, dc, r.min.x as i32, r.min.y as i32, SRCCOPY) != 0
            {
                GdiFlush();
                Ok(rgb(
                    std::slice::from_raw_parts(data as *const u8, w as usize * h as usize * 4),
                    w as u32,
                    h as u32,
                ))
            } else {
                Err("Desktop capture failed".into())
            };
            SelectObject(mem, old);
            DeleteObject(bitmap);
            DeleteDC(mem);
            ReleaseDC(null_mut(), dc);
            result
        }
    }
}
pub use platform::*;
