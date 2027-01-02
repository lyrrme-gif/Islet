// skyoneview.rs: the picture for "One window only". The window draws itself (PrintWindow), so whatever lies over it or
// beside it is never in the picture. It keeps its place on the screen and all the rest is black, so the model's
// coordinates mean the same as with the whole screen.

use crate::skyguard::Rect; // a place on the screen
use crate::skypatch::Picture; // size plus 4 numbers per dot
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::Graphics::Gdi::{CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, GdiFlush, GetDC, ReleaseDC, SelectObject, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS, HGDIOBJ};
use windows::Win32::Storage::Xps::{PrintWindow, PRINT_WINDOW_FLAGS};
use windows::Win32::UI::WindowsAndMessaging::GetWindowRect;

// Where the window is, in screen dots.
pub fn place(window: HWND) -> Option<Rect> {
    let mut r = RECT::default();
    unsafe { GetWindowRect(window, &mut r) }.ok()?;
    let found = Rect { x: r.left as f64, y: r.top as f64, w: (r.right - r.left) as f64, h: (r.bottom - r.top) as f64 };
    (found.w >= 1.0 && found.h >= 1.0 && found.w <= 10_000.0 && found.h <= 10_000.0).then_some(found)
}

// The window's own drawing, dot for dot. None = it would not draw itself.
fn own_dots(window: HWND, width: i32, height: i32) -> Option<Vec<u8>> {
    unsafe {
        let screen = GetDC(None);
        let dc = CreateCompatibleDC(Some(screen));
        let info = BITMAPINFO {
            // a minus height means the top row comes first
            bmiHeader: BITMAPINFOHEADER { biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32, biWidth: width, biHeight: -height, biPlanes: 1, biBitCount: 32, biCompression: BI_RGB.0, ..Default::default() },
            ..Default::default()
        };
        let mut bits: *mut core::ffi::c_void = std::ptr::null_mut();
        let mut dots = None;
        if let Ok(bitmap) = CreateDIBSection(Some(dc), &info, DIB_RGB_COLORS, &mut bits, None, 0) {
            let old = SelectObject(dc, HGDIOBJ(bitmap.0));
            let drawn = PrintWindow(window, dc, PRINT_WINDOW_FLAGS(2)).as_bool(); // 2 = the full content
            let _ = GdiFlush();
            if drawn && !bits.is_null() {
                dots = Some(std::slice::from_raw_parts(bits as *const u8, width as usize * height as usize * 4).to_vec());
            }
            SelectObject(dc, old);
            let _ = DeleteObject(HGDIOBJ(bitmap.0));
        }
        let _ = DeleteDC(dc);
        ReleaseDC(None, screen);
        dots
    }
}

// The part `area` of the screen at `width` x `height`, showing only the window's dots. The rest is black.
fn compose(dots: &[u8], window: Rect, area: Rect, width: u32, height: u32) -> Picture {
    let mut pixels = vec![0; width as usize * height as usize * 4];
    let across = window.w as usize;
    for y in 0..height {
        let sy = (area.y + (y as f64 + 0.5) * area.h / height as f64 - window.y).floor();
        for x in 0..width {
            let sx = (area.x + (x as f64 + 0.5) * area.w / width as f64 - window.x).floor();
            if sx >= 0.0 && sy >= 0.0 && sx < window.w && sy < window.h {
                let from = (sy as usize * across + sx as usize) * 4;
                let to = (y as usize * width as usize + x as usize) * 4;
                pixels[to..to + 4].copy_from_slice(&dots[from..from + 4]);
            }
        }
    }
    Picture { width, height, pixels }
}

pub fn picture(window: HWND, area: Rect, width: u32, height: u32) -> Option<Picture> {
    let at = place(window)?;
    Some(compose(&own_dots(window, at.w as i32, at.h as i32)?, at, area, width, height))
}

#[cfg(test)]
mod tests {
    use super::*;

    // Only the window's place holds its dots.
    #[test]
    fn all_outside_the_window_is_black() {
        let window = Rect { x: 2.0, y: 1.0, w: 2.0, h: 2.0 };
        let screen = Rect { x: 0.0, y: 0.0, w: 6.0, h: 4.0 };
        let shown = compose(&[9; 16], window, screen, 6, 4);
        let dot = |x: usize, y: usize| shown.pixels[(y * 6 + x) * 4];
        assert_eq!((dot(2, 1), dot(3, 2)), (9, 9));
        assert_eq!((dot(1, 1), dot(4, 1), dot(2, 0), dot(2, 3)), (0, 0, 0, 0));
    }
}
