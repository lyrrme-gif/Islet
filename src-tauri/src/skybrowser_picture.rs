// The small picture of a browser control for the question "allow this?", and the check that the
// page still looks the same afterwards. Ported from app/browser/index.js (MIT). Not used yet.
#![allow(dead_code)] // nothing calls it yet

use crate::skybrowser::{preview, Preview}; // where to cut
use crate::skypatch::{patch_matches, small_change, Picture}; // comparing pictures
use base64::Engine; // text back into bytes
use serde_json::{json, Value}; // messages are JSON
use tauri::WebviewWindow; // the private browser

pub struct Shot {
    pub data: String,     // the PNG as base64 text, for the card
    pub place: Preview,   // where the control is in it
    pub picture: Picture, // its dots
}

// PNG bytes to 4 numbers per dot.
fn decode(bytes: &[u8]) -> Option<Picture> {
    let mut decoder = png::Decoder::new(std::io::Cursor::new(bytes)); // a PNG reader
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16); // always 8 bit colour
    let mut reader = decoder.read_info().ok()?; // the header
    let mut raw = vec![0; reader.output_buffer_size()?]; // room for the dots
    let info = reader.next_frame(&mut raw).ok()?; // read them
    let step = match info.color_type { png::ColorType::Rgb => 3, png::ColorType::Rgba => 4, _ => return None }; // numbers per dot
    let pixels = raw[..info.buffer_size()].chunks_exact(step).flat_map(|d| [d[0], d[1], d[2], 255]).collect(); // always 4
    Some(Picture { width: info.width, height: info.height, pixels })
}

/// Take the picture around a control. `control` and `page` are in page units.
pub fn take(window: &WebviewWindow, control: (f64, f64, f64, f64), page: (f64, f64)) -> Result<Shot, String> {
    let place = preview(control, page, page); // cut in page units
    let (x, y, width, height) = place.area; // the cut-out
    let ask = json!({ "format": "png", "clip": { "x": x, "y": y, "width": width, "height": height, "scale": 1 } });
    let answer = crate::skybrowser_window::devtools(window, "Page.captureScreenshot", &ask.to_string())?; // DevTools takes it
    let answer: Value = serde_json::from_str(&answer).map_err(|e| e.to_string())?; // read the reply
    let data = answer["data"].as_str().ok_or("changed")?.to_string(); // no picture: the page changed
    let bytes = base64::engine::general_purpose::STANDARD.decode(&data).map_err(|e| e.to_string())?;
    let picture = decode(&bytes).ok_or("changed")?; // must be readable
    Ok(Shot { data, place, picture })
}

// A copy with the control (and a little around it, for its shadow) painted white.
fn hidden(picture: &Picture, place: &Preview) -> Picture {
    let mut copy = picture.clone(); // leave the original
    let (width, height) = (copy.width as f64, copy.height as f64);
    let edge = 6.0 * width / width.min(240.0); // its ring is a little outside
    let spot = |middle: i64, size: i64, whole: f64, side: f64| ((middle as f64 + side * size as f64 / 2.0) * whole / 1000.0 + side * edge).clamp(0.0, whole);
    let (left, right) = (spot(place.x, place.w, width, -1.0).floor() as usize, spot(place.x, place.w, width, 1.0).ceil() as usize);
    let (top, bottom) = (spot(place.y, place.h, height, -1.0).floor() as usize, spot(place.y, place.h, height, 1.0).ceil() as usize);
    for row in top..bottom {
        let start = row * copy.width as usize; // first dot of the row
        copy.pixels[(start + left) * 4..(start + right) * 4].fill(255); // white
    }
    copy
}

/// The control itself may look different (the mouse left it); everything around it may not.
pub fn looks_same(old: &Shot, new: &Shot) -> bool {
    if old.data == new.data { return true } // exactly the same
    let (before, after) = (hidden(&old.picture, &old.place), hidden(&new.picture, &new.place));
    patch_matches(&before, &after, None, None, None) && !small_change(&before, &after, None, None)
}

#[cfg(test)]
mod tests {
    use super::*; // the code above

    // A grey picture with a dark square at this place.
    fn shot(data: &str, left: usize, top: usize) -> Shot {
        let mut pixels = vec![200u8; 240 * 108 * 4];
        for row in top..top + 20 {
            pixels[(row * 240 + left) * 4..(row * 240 + left + 20) * 4].fill(0);
        }
        let place = Preview { area: (0.0, 0.0, 240.0, 108.0), x: 500, y: 500, w: 250, h: 370 };
        Shot { data: data.into(), place, picture: Picture { width: 240, height: 108, pixels } }
    }

    #[test]
    fn only_the_control_may_change() {
        assert!(looks_same(&shot("a", 100, 40), &shot("b", 120, 50))); // inside the control
        assert!(!looks_same(&shot("a", 100, 40), &shot("b", 5, 5))); // somewhere else
    }
}