// Compares two pictures of the screen, ported from Opensky (app/controls/review.js, MIT licence, see THIRD_PARTY.md).
// It answers: did the target move, did typing leave something, did anything small change, is the screen always moving.
// It only does arithmetic on pixels. Taking the pictures is someone else's job. Nothing uses this file yet.

use crate::skyguard::Rect; // a place in thousandths of the screen
use crate::skymap::CLICK_PATCH; // the size of the patch looked at around a click
use std::collections::HashSet; // a list without repeats

const EDGE: f64 = 4.0; // extra dots around a box, where a ring or a warning would be drawn
const FEW: usize = 78; // how many dots may differ in a text box
const BESIDE: (f64, f64) = (360.0, 108.0); // about a button and what lights up around it
const SMALL: (u32, u32) = (32, 16); // what is right at the pointer
const BLOCK: usize = 8; // moving places are remembered in squares of 8 dots

// One picture: its size and 4 numbers (3 colours and one unused) for every dot, row by row.
#[derive(Clone, PartialEq)] // may be copied and compared
pub struct Picture {
    pub width: u32,      // dots across
    pub height: u32,     // dots down
    pub pixels: Vec<u8>, // the colours
}

// A click: the point in thousandths, and the longest side of the real screen if known.
#[derive(Clone, Copy)] // small, so copied freely
pub struct Click {
    pub x: f64,               // across
    pub y: f64,               // down
    pub longest: Option<f64>, // dots
}

// A piece of a picture, in dots.
#[derive(Clone, Copy, Debug, PartialEq)] // copied, printed and compared
struct Place {
    x: u32,      // left
    y: u32,      // top
    width: u32,  // across
    height: u32, // down
}

impl Picture {
    // Whether the picture has a size and exactly the colours that size needs.
    fn whole(&self) -> bool {
        let needed = self.width as usize * self.height as usize * 4; // 4 numbers per dot
        needed > 0 && self.pixels.len() == needed
    }

    // Cuts a piece out. A piece that reaches outside is shortened.
    fn crop(&self, place: Place) -> Picture {
        let width = place.width.min(self.width.saturating_sub(place.x)); // never past the right edge
        let height = place.height.min(self.height.saturating_sub(place.y)); // never past the bottom
        let mut pixels = Vec::with_capacity(width as usize * height as usize * 4); // room for the piece
        for row in place.y..place.y + height {
            let start = (row as usize * self.width as usize + place.x as usize) * 4; // first dot of this row
            pixels.extend_from_slice(&self.pixels[start..start + width as usize * 4]); // copy the row
        }
        Picture { width, height, pixels }
    }
}

// A patch of this size with the point in its middle, as far as the edges allow.
fn around((width, height): (u32, u32), x: f64, y: f64, patch: (u32, u32)) -> Place {
    let (w, h) = (patch.0.min(width), patch.1.min(height)); // not bigger than the picture
    let at = |middle: f64, length: u32, most: u32| ((middle - length as f64 / 2.0).round().max(0.0) as u32).min(most - length); // start of one side
    Place { x: at(x * width as f64 / 1000.0, w, width), y: at(y * height as f64 / 1000.0, h, height), width: w, height: h }
}

// Which piece to compare: the box that gets the keys, else around the click, else nothing (= everything).
fn place_of((width, height): (u32, u32), click: Option<Click>, area: Option<Rect>) -> Option<Place> {
    let Some(area) = area else { return click.map(|c| around((width, height), c.x, c.y, CLICK_PATCH)) };
    let (w, h) = (width as f64, height as f64); // as fractions
    let left = ((area.x * w / 1000.0).floor() - EDGE).max(0.0); // box edges, plus the extra dots
    let top = ((area.y * h / 1000.0).floor() - EDGE).max(0.0);
    let right = (((area.x + area.w) * w / 1000.0).ceil() + EDGE).min(w);
    let bottom = (((area.y + area.h) * h / 1000.0).ceil() + EDGE).min(h);
    Some(Place { x: left as u32, y: top as u32, width: (right - left).max(0.0) as u32, height: (bottom - top).max(0.0) as u32 })
}

// The piece of a picture to compare.
fn region(picture: &Picture, click: Option<Click>, area: Option<Rect>) -> Option<Picture> {
    if !picture.whole() {
        return None; // a broken picture proves nothing
    }
    Some(match place_of((picture.width, picture.height), click, area) {
        Some(place) => picture.crop(place), // only that piece
        None => picture.clone(),            // all of it
    })
}

// The place where a button can light up under the mouse. Smaller in the picture of a big screen.
fn lit_up(size: (u32, u32), click: Click) -> Place {
    let longest = size.0.max(size.1) as f64; // the picture's longest side
    let scale = (longest / click.longest.filter(|l| *l > 0.0).unwrap_or(1.0)).min(1.0); // never enlarged
    around(size, click.x, click.y, ((BESIDE.0 * scale).round() as u32, (BESIDE.1 * scale).round() as u32))
}

// Whether a dot lies inside a piece.
fn holds(place: Place, x: u32, y: u32) -> bool {
    x >= place.x && y >= place.y && x < place.x + place.width && y < place.y + place.height
}

// How far apart the colours of dot number i are in two pieces.
fn apart(a: &[u8], b: &[u8], i: usize) -> u32 {
    (0..3).map(|c| a[i * 4 + c].abs_diff(b[i * 4 + c]) as u32).sum() // the 3 colours added up
}

// Far enough apart to count. Small picture noise stays below this.
fn differs(a: &[u8], b: &[u8], i: usize) -> bool {
    apart(a, b, i) > 84
}

// Whether the same place looks the same in both pictures. Ignores noise and a blinking cursor, not a new button.
// With `except`, what is around that click does not count.
pub fn patch_matches(old: &Picture, current: &Picture, click: Option<Click>, area: Option<Rect>, except: Option<Click>) -> bool {
    let (Some(a), Some(b)) = (region(old, click, area), region(current, click, area)) else { return false };
    if (a.width, a.height) != (b.width, b.height) || a.pixels.is_empty() {
        return false; // nothing to compare
    }
    let dots = a.pixels.len() / 4; // how many dots
    let share = (dots as f64 * 0.003).ceil() as usize; // 3 in a thousand
    let limit = share.max(if area.is_some() { FEW } else { 0 }).min(320); // how many may differ
    let own = except.map(|c| lit_up((a.width, a.height), c)); // the lit up place
    let width = a.width as usize; // to turn a dot number into across and down
    let different = (0..dots)
        .filter(|&i| differs(&a.pixels, &b.pixels, i))
        .filter(|&i| !own.is_some_and(|o| holds(o, (i % width) as u32, (i / width) as u32))) // not the lit up place
        .take(limit + 1) // stop as soon as it is too many
        .count();
    different <= limit
}

// Whether typing left something in this box. A short word in a large box changes fewer dots than
// patch_matches lets through, but it is wider than the cursor and at least two dots high.
pub fn left_text(old: &Picture, current: &Picture, area: Rect, text: &str) -> bool {
    if old == current {
        return false; // nothing changed at all
    }
    let thin = !text.chars().any(char::is_alphanumeric); // signs such as a dash are as thin as a line
    if thin && old.whole() && current.whole() && !patch_matches(old, current, None, Some(area), None) {
        return true;
    }
    let (Some(a), Some(b)) = (region(old, None, Some(area)), region(current, None, Some(area))) else { return false };
    if (a.width, a.height) != (b.width, b.height) {
        return false; // different sizes
    }
    let Some(place) = place_of((old.width, old.height), None, Some(area)) else { return false };
    let y = area.y * old.height as f64 / 1000.0 - place.y as f64; // the box's top inside the piece
    let h = area.h * old.height as f64 / 1000.0; // the box's height
    let trim = if thin { -EDGE } else { (h * 0.15).floor().min(3.0) }; // skip the edges, where a focus line is drawn
    let top = (y.floor() + trim).max(0.0) as usize; // first row to look at
    let bottom = ((y + h).ceil() - trim).min(a.height as f64).max(0.0) as usize; // row to stop at
    let letters = text.chars().filter(|c| !c.is_whitespace()).count() as f64; // letters without spaces
    let wide = (letters * 1.5).min(40.0).min(a.width as f64 / 2.0).max(4.0); // how wide the change must be
    let width = a.width as usize; // dots in a row
    let (mut columns, mut rows) = (HashSet::new(), HashSet::new()); // where something changed
    for i in top * width..bottom * width {
        if differs(&a.pixels, &b.pixels, i) {
            columns.insert(i % width);
            rows.insert(i / width);
            if columns.len() as f64 >= wide && (thin || rows.len() > 1) {
                return true; // wide and high enough to be text
            }
        }
    }
    false
}

// Whether anything changed that patch_matches lets through, such as one digit on a calculator.
// A blinking cursor does not count: it is tall and thin.
pub fn small_change(old: &Picture, current: &Picture, area: Option<Rect>, except: Option<Click>) -> bool {
    if old == current {
        return false; // nothing changed at all
    }
    let (Some(a), Some(b)) = (region(old, None, area), region(current, None, area)) else { return false };
    if (a.width, a.height) != (b.width, b.height) {
        return false; // different sizes
    }
    let size = (old.width, old.height); // the full picture
    let (left, top) = place_of(size, None, area).map_or((0, 0), |p| (p.x, p.y)); // where the piece starts
    let own = except.map(|c| lit_up(size, c)); // the lit up place, in the full picture
    let width = a.width as usize; // dots in a row
    let (mut columns, mut rows) = (HashSet::new(), HashSet::new()); // where something changed
    for i in 0..a.pixels.len() / 4 {
        let (x, y) = (i % width, i / width); // this dot inside the piece
        let spared = own.is_some_and(|o| holds(o, left + x as u32, top + y as u32)); // lit up by the mouse
        if differs(&a.pixels, &b.pixels, i) && !spared {
            columns.insert(x);
            rows.insert(y);
        }
    }
    columns.len() > 3 && rows.len() > 1 && columns.len() * 4 >= rows.len()
}

// What watching a place has shown so far.
#[derive(Debug, PartialEq)] // printed and compared in tests
pub enum Watch {
    More,                    // give it another picture
    Rested,                  // it came to rest, or nothing can be said
    Lively { itself: bool }, // it never stands still; itself = the control moves too
}

// The layout fixed by the first picture.
struct Layout {
    size: (u32, u32),   // the full picture
    place: Place,       // the piece being watched
    spot: (f64, f64, f64, f64), // left, top, right, bottom of the control itself
    limit: usize,       // how many dots of the spot may differ
}

// Watches one place over several pictures. A game or a video never stands still, so its picture can't
// stay the same: this finds which parts can still be compared.
pub struct Movement {
    click: Option<Click>,        // where the click goes, if the step is a click
    point: (f64, f64),           // the step's point in thousandths
    area: Option<Rect>,          // the text box, if the step types
    control: Option<Rect>,       // the control's box, if known
    layout: Option<Layout>,      // set by the first picture
    first: Option<Vec<u8>>,      // first picture of a round
    second: Option<Vec<u8>>,     // second picture of a round
    rounds: u32,                 // rounds finished
    lively: u32,                 // rounds with a lot of movement
    itself: bool,                // the spot moved too
    moved: HashSet<(usize, usize)>, // squares that moved
}

impl Movement {
    // Starts watching.
    pub fn new(click: Option<Click>, point: (f64, f64), area: Option<Rect>, control: Option<Rect>) -> Movement {
        Movement { click, point, area, control, layout: None, first: None, second: None, rounds: 0, lively: 0, itself: false, moved: HashSet::new() }
    }

    // Works out the piece and the spot from the first picture.
    fn lay_out(&self, size: (u32, u32)) -> Option<Layout> {
        let place = place_of(size, self.click, self.area)?; // no place: nothing to watch
        let spot = match self.control {
            // the inside of the control, without its edge and round corners
            Some(b) => {
                let (w, h) = (b.w * size.0 as f64 / 1000.0, b.h * size.1 as f64 / 1000.0); // its size in dots
                let trim = w.min(h) * 0.15; // the part to leave out
                let (x, y) = (b.x * size.0 as f64 / 1000.0 + trim, b.y * size.1 as f64 / 1000.0 + trim); // inner corner
                (x, y, x + w - 2.0 * trim, y + h - 2.0 * trim)
            }
            // else what is right at the pointer
            None => {
                let s = around(size, self.point.0, self.point.1, SMALL);
                (s.x as f64, s.y as f64, (s.x + s.width) as f64, (s.y + s.height) as f64)
            }
        };
        let mut layout = Layout { size, place, spot, limit: 0 };
        let own = (0..place.width as usize * place.height as usize).filter(|&i| layout.in_spot(i)).count(); // dots of the spot
        if own == 0 {
            return None; // the spot is outside the piece
        }
        // A cursor can blink in a text box, but not on a button.
        layout.limit = if self.area.is_some() { FEW } else { FEW.min((own as f64 * 0.05).ceil() as usize) };
        Some(layout)
    }

    // The watched piece of a picture.
    fn pixels(&self, frame: &Picture) -> Option<Vec<u8>> {
        let layout = self.layout.as_ref()?; // nothing laid out yet
        if !frame.whole() || (frame.width, frame.height) != layout.size {
            return None; // broken, or the screen changed size
        }
        Some(frame.crop(layout.place).pixels)
    }

    // Takes the next picture.
    pub fn add(&mut self, frame: &Picture) -> Watch {
        if self.layout.is_none() && frame.whole() {
            self.layout = self.lay_out((frame.width, frame.height));
        }
        let Some(now) = self.pixels(frame) else { return Watch::Rested };
        // Three pictures make a round, and the last one starts the next.
        let (first, second) = match (self.first.take(), self.second.take()) {
            (Some(first), Some(second)) => (first, second),
            (Some(first), None) => {
                self.first = Some(first);
                self.second = Some(now);
                return Watch::More;
            }
            _ => {
                self.first = Some(now);
                return Watch::More;
            }
        };
        let Some(layout) = self.layout.as_ref() else { return Watch::Rested };
        let width = layout.place.width as usize; // dots in a row
        let (mut any, mut all, mut own) = (false, 0, 0); // any change, clear changes, clear changes in the spot
        for i in 0..now.len() / 4 {
            let gap = apart(&first, &second, i).max(apart(&second, &now, i)); // the biggest change in this round
            any |= gap > 0;
            if gap <= 8 {
                continue; // too faint to count as movement
            }
            self.moved.insert((i % width / BLOCK, i / width / BLOCK));
            all += 1;
            if layout.in_spot(i) {
                own += 1;
            }
        }
        let limit = layout.limit;
        self.first = Some(now); // the last picture starts the next round
        self.rounds += 1;
        if !any {
            return Watch::Rested; // completely still
        }
        if all > FEW {
            self.lively += 1;
        }
        self.itself |= own > limit;
        // Something that swings back looks almost the same for a moment, so one calm round is fine.
        if self.rounds - self.lively > 1 {
            return Watch::Rested;
        }
        if self.lively < 3 {
            return Watch::More;
        }
        Watch::Lively { itself: self.itself }
    }

    // Whether two pictures agree in the chosen dots, with at most `most` differences.
    fn same(&self, old: &Picture, now: &Picture, counts: impl Fn(usize) -> bool, most: usize) -> bool {
        let (Some(a), Some(b)) = (self.pixels(old), self.pixels(now)) else { return false };
        (0..a.len() / 4).filter(|&i| counts(i) && differs(&a, &b, i)).take(most + 1).count() <= most
    }

    // Whether the control itself still looks the same.
    pub fn same_spot(&self, old: &Picture, now: &Picture) -> bool {
        let Some(layout) = self.layout.as_ref() else { return false };
        self.same(old, now, |i| layout.in_spot(i), layout.limit)
    }

    // Whether everything that stood still while watching is still the same.
    pub fn same_rest(&self, old: &Picture, now: &Picture) -> bool {
        let Some(layout) = self.layout.as_ref() else { return false };
        let width = layout.place.width as usize; // dots in a row
        self.same(old, now, |i| !self.moved.contains(&(i % width / BLOCK, i / width / BLOCK)), FEW)
    }
}

impl Layout {
    // Whether dot number i of the piece belongs to the control.
    fn in_spot(&self, i: usize) -> bool {
        let x = (self.place.x as usize + i % self.place.width as usize) as f64; // across in the full picture
        let y = (self.place.y as usize + i / self.place.width as usize) as f64; // down in the full picture
        x >= self.spot.0 && y >= self.spot.1 && x < self.spot.2 && y < self.spot.3
    }
}

// Checks that run with `cargo test`.
#[cfg(test)]
mod tests {
    use super::*; // everything above

    // A black picture of 400 x 200 dots.
    fn black() -> Picture {
        Picture { width: 400, height: 200, pixels: vec![0; 400 * 200 * 4] }
    }

    // The same picture with a white box painted on it.
    fn painted(x: usize, y: usize, w: usize, h: usize) -> Picture {
        let mut picture = black();
        for row in y..y + h {
            picture.pixels[(row * 400 + x) * 4..(row * 400 + x + w) * 4].fill(255);
        }
        picture
    }

    // A click in the middle.
    fn middle() -> Click {
        Click { x: 500.0, y: 500.0, longest: None }
    }

    // A text box in the middle.
    fn text_box() -> Rect {
        Rect { x: 250.0, y: 400.0, w: 500.0, h: 200.0 }
    }

    #[test]
    fn notices_a_new_button_under_the_click_only() {
        let (old, near, far) = (black(), painted(180, 90, 40, 20), painted(0, 0, 40, 20));
        assert!(patch_matches(&old, &old, Some(middle()), None, None));
        assert!(!patch_matches(&old, &near, Some(middle()), None, None));
        assert!(patch_matches(&old, &far, Some(middle()), None, None)); // outside the patch
        assert!(!patch_matches(&old, &far, None, None, None)); // the whole picture sees it
    }

    #[test]
    fn tells_typed_text_from_a_cursor() {
        let (old, cursor, word) = (black(), painted(150, 90, 1, 20), painted(150, 95, 12, 6));
        assert!(!left_text(&old, &cursor, text_box(), "hello"));
        assert!(left_text(&old, &word, text_box(), "hello"));
        assert!(!small_change(&old, &cursor, Some(text_box()), None));
        assert!(small_change(&old, &word, Some(text_box()), None));
    }

    #[test]
    fn a_still_place_rests_and_a_busy_one_is_lively() {
        let mut still = Movement::new(Some(middle()), (500.0, 500.0), None, None);
        let answers = [still.add(&black()), still.add(&black()), still.add(&black())];
        assert_eq!(answers, [Watch::More, Watch::More, Watch::Rested]);
        let mut busy = Movement::new(Some(middle()), (500.0, 500.0), None, None);
        let frames = [black(), painted(90, 50, 40, 20)]; // something blinking beside the pointer
        let mut answer = Watch::More;
        for i in 0..7 {
            answer = busy.add(&frames[i % 2]);
        }
        assert_eq!(answer, Watch::Lively { itself: false });
        assert!(busy.same_spot(&frames[0], &frames[1])); // the pointer's place stood still
        assert!(busy.same_rest(&frames[0], &frames[1])); // the blinking squares do not count
    }
}
