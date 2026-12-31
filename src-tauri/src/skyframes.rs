// The pictures of the screen the safety check compares ("read" and "picture" of its Controls).
// The size follows Opensky (app/screen-sample.js), MIT, see THIRD_PARTY.md. The pictures stay in memory only.
#![allow(dead_code)] // not used by the engine yet

use crate::skyguard::Rect; // a place on the screen
use crate::skypatch::Picture; // size plus 4 numbers per dot
use std::cell::Cell; // a number that can change while only being looked at
use std::sync::Arc; // one picture shared by several numbers
use windows::Win32::Graphics::Gdi::{
    CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, GdiFlush, GetDC, ReleaseDC, SelectObject, SetBrushOrgEx, SetStretchBltMode,
    StretchBlt, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, CAPTUREBLT, DIB_RGB_COLORS, HALFTONE, HGDIOBJ, ROP_CODE, SRCCOPY,
}; // copying the screen

const SIDE: f64 = 1440.0; // the longest side of a picture, in dots
const KEPT: usize = 24; // how many numbers are remembered at most

// How big the picture of a screen is: shrunk so the long side fits, never enlarged.
fn size(width: f64, height: f64) -> (i32, i32) {
    let scale = (SIDE / width.max(height)).min(1.0); // 1 = as it is
    (((width * scale).round() as i32).max(1), ((height * scale).round() as i32).max(1))
}

// Copy the screen rectangle, shrunk smoothly. None = Windows refused (locked screen, no memory).
fn grab(screen: Rect) -> Option<Picture> {
    let (width, height) = size(screen.w, screen.h);
    unsafe {
        let from = GetDC(None); // the whole screen
        let dc = CreateCompatibleDC(Some(from)); // our own surface
        let info = BITMAPINFO {
            // a minus height means the top row comes first
            bmiHeader: BITMAPINFOHEADER { biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32, biWidth: width, biHeight: -height, biPlanes: 1, biBitCount: 32, biCompression: BI_RGB.0, ..Default::default() },
            ..Default::default()
        };
        let mut bits: *mut core::ffi::c_void = std::ptr::null_mut(); // where the dots will be
        let mut picture = None;
        if let Ok(bitmap) = CreateDIBSection(Some(dc), &info, DIB_RGB_COLORS, &mut bits, None, 0) {
            let old = SelectObject(dc, HGDIOBJ(bitmap.0)); // draw into the bitmap
            SetStretchBltMode(dc, HALFTONE); // average the dots while shrinking
            let _ = SetBrushOrgEx(dc, 0, 0, None); // Windows asks for this after HALFTONE
            let copied = StretchBlt(dc, 0, 0, width, height, Some(from), screen.x as i32, screen.y as i32, screen.w as i32, screen.h as i32, ROP_CODE(SRCCOPY.0 | CAPTUREBLT.0)).as_bool();
            let _ = GdiFlush(); // finish drawing before reading
            if copied && !bits.is_null() {
                let pixels = std::slice::from_raw_parts(bits as *const u8, width as usize * height as usize * 4).to_vec();
                picture = Some(Picture { width: width as u32, height: height as u32, pixels });
            }
            SelectObject(dc, old); // put the old one back
            let _ = DeleteObject(HGDIOBJ(bitmap.0));
        }
        let _ = DeleteDC(dc);
        ReleaseDC(None, from);
        picture
    }
}

// One remembered picture.
struct Kept {
    frame: u64,            // its number
    picture: Arc<Picture>, // the dots
    seen: Cell<u64>,       // when it was last looked at
}

// The pictures of one request. When full, the one not looked at for longest is forgotten.
#[derive(Default)] // starts empty
pub struct Frames {
    kept: Vec<Kept>,  // what is remembered
    last: u64,        // the newest number given out
    clock: Cell<u64>, // counts every look
}

impl Frames {
    // The next tick of the clock.
    fn tick(&self) -> u64 {
        self.clock.set(self.clock.get() + 1);
        self.clock.get()
    }

    // Keep a picture and give it a number.
    fn keep(&mut self, picture: Picture) -> u64 {
        // A still screen gives the same dots again: then store them only once.
        let same = self.kept.iter().find(|k| *k.picture == picture).map(|k| k.picture.clone());
        if self.kept.len() >= KEPT {
            if let Some(oldest) = (0..self.kept.len()).min_by_key(|i| self.kept[*i].seen.get()) {
                self.kept.remove(oldest);
            }
        }
        self.last += 1;
        let seen = Cell::new(self.tick());
        self.kept.push(Kept { frame: self.last, picture: same.unwrap_or_else(|| Arc::new(picture)), seen });
        self.last
    }

    // Take a new picture of the shared screen.
    pub fn read(&mut self, screen: Rect) -> Option<u64> {
        grab(screen).map(|picture| self.keep(picture))
    }

    // The dots of a picture. None = it was never taken or is forgotten.
    pub fn picture(&self, frame: u64) -> Option<&Picture> {
        let found = self.kept.iter().find(|k| k.frame == frame)?;
        found.seen.set(self.tick()); // still wanted
        Some(&found.picture)
    }
}

// Checks run by "cargo test skyframes".
#[cfg(test)]
mod tests {
    use super::*;

    // A tiny picture of one colour.
    fn dot(colour: u8) -> Picture {
        Picture { width: 1, height: 1, pixels: vec![colour; 4] }
    }

    #[test]
    fn shrinks_only_big_screens() {
        assert_eq!(size(1920.0, 1080.0), (1440, 810));
        assert_eq!(size(1080.0, 1920.0), (810, 1440));
        assert_eq!(size(800.0, 600.0), (800, 600));
    }

    #[test]
    fn keeps_what_is_still_looked_at() {
        let mut frames = Frames::default();
        let first = frames.keep(dot(1));
        let second = frames.keep(dot(2));
        for colour in 0..KEPT as u8 {
            assert!(frames.picture(first).is_some()); // the step is compared with this one again and again
            frames.keep(dot(colour + 10));
        }
        assert!(frames.picture(first).is_some() && frames.picture(second).is_none());
        assert_eq!(frames.kept.len(), KEPT);
    }

    // Live check of the real screen (prints only sizes and yes / no): cargo test skyframes -- --ignored --nocapture
    #[test]
    #[ignore]
    fn takes_a_real_picture() {
        let mut frames = Frames::default();
        let started = std::time::Instant::now();
        let frame = frames.read(Rect { x: 0.0, y: 0.0, w: 1920.0, h: 1080.0 });
        let took = started.elapsed().as_millis();
        let picture = frame.and_then(|f| frames.picture(f));
        let drawn = picture.is_some_and(|p| p.pixels.iter().any(|v| *v != 0 && *v != 255));
        println!("size: {:?}, has colours: {drawn}, took {took} ms", picture.map(|p| (p.width, p.height)));
    }
}
