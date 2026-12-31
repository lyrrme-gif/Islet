// Did the page really scroll? Ported from Opensky (app/controls/outcome.js, compare), MIT, see THIRD_PARTY.md.
// The picture is cut into narrow columns. Each short piece of a row that changed is looked up in the other
// picture and "votes" for how far it moved. A clock or a blinking cursor gets too few votes to count.
#![allow(dead_code)] // not used by the engine yet

use crate::skypatch::Picture; // size plus 4 numbers per dot
use std::time::{Duration, Instant}; // the time limit

const COMMON: usize = 40; // a piece that fits in more places than this says nothing
const ENOUGH: f64 = 100.0; // this many pieces can be plenty to decide
const STILL: f64 = 2.0; // this many pieces that stayed are where a pane ends
const PATIENCE: Duration = Duration::from_millis(250); // give up after this, so Stop still works
const CURSOR: (i64, i64, i64, i64) = (12, 24, 16, 28); // the mouse pointer's room: left, right, above, below

// Where the wheel was turned (thousandths of the picture), which way, and where the person's mouse rests.
#[derive(Clone, Copy)] // small, so copied freely
pub struct Wheel {
    pub x: f64,                    // across
    pub y: f64,                    // down
    pub dy: f64,                   // above zero = down
    pub mouse: Option<(f64, f64)>, // if it is somewhere else
}

// One column of a picture, reduced to a few numbers per row.
struct Column {
    rows: Vec<u8>,  // "points" numbers for each row
    sums: Vec<i32>, // the 4 quarter sums of each row, to rule rows out quickly
}

// The sizes every step uses.
#[derive(Clone, Copy)]
struct Size {
    width: i64,    // dots across
    height: i64,   // dots down
    wide: i64,     // how wide a column is
    gap: i64,      // dots between two looked-at points
    points: usize, // points per row
}

impl Size {
    // Cut out one column. Neighbouring points use another colour, and rows are blurred a little.
    fn column(&self, picture: &Picture, left: i64) -> Column {
        let height = self.height as usize;
        let mut rows = vec![0u8; height * self.points];
        let mut sums = vec![0i32; height * 4];
        for p in 0..self.points {
            let offset = (left + p as i64 * self.gap) as usize * 4 + p % 3;
            let at = |row: i64| picture.pixels[row.clamp(0, self.height - 1) as usize * self.width as usize * 4 + offset] as u32;
            for row in 0..self.height {
                let value = ((at(row - 1) + 2 * at(row) + at(row + 1)) >> 2) as u8;
                rows[row as usize * self.points + p] = value;
                sums[row as usize * 4 + p * 4 / self.points] += value as i32;
            }
        }
        Column { rows, sums }
    }

    // How different two rows are. Stops counting once over the limit.
    fn difference(&self, from: &Column, row: i64, to: &Column, other: i64, limit: f64) -> f64 {
        let (a, b) = (row as usize * self.points, other as usize * self.points);
        let mut sum = 0i32;
        for p in 0..self.points {
            if sum as f64 > limit {
                break;
            }
            sum += (from.rows[a + p] as i32 - to.rows[b + p] as i32).abs();
        }
        sum as f64
    }

    // The quarter sums cannot differ by more than all the points do: a quick "no".
    fn unlike(&self, from: &Column, row: i64, to: &Column, other: i64, limit: f64) -> bool {
        let sum: i32 = (0..4).map(|q| (from.sums[row as usize * 4 + q] - to.sums[other as usize * 4 + q]).abs()).sum();
        sum as f64 > limit
    }

    // One colour all along, such as a line between two rows of a list.
    fn flat(&self, from: &Column, row: i64) -> bool {
        let start = row as usize * self.points;
        (start + 3..start + self.points).all(|p| (from.rows[p] as i32 - from.rows[p - 3] as i32).abs() <= 6)
    }

    // Lines between rows all look alike, so they count for little. So does a piece that fits in many places.
    fn worth(&self, from: &Column, row: i64, fits: usize) -> f64 {
        (if self.flat(from, row) { 0.1 } else { 1.0 }) / fits.max(1) as f64
    }
}

// The best distance in one direction, and how sure it is.
struct Best {
    score: f64,    // votes
    distance: i64, // rows
    spread: bool,  // seen in many parts of the height
    share: f64,    // part of what could have voted
}

// Everything the search has found so far.
struct Search {
    size: Size,
    cy: i64,                 // the row of the wheel
    arrows: Vec<(i64, i64)>, // pointers in the picture
    farthest: i64,           // the longest move looked for
    radius: i64,             // how far up and down from the wheel
    pace: i64,               // rows between two looks
    votes: Vec<f64>,         // votes for each distance
    columns: Vec<u32>,       // which columns voted for it
    parts: Vec<u32>,         // which parts of the height voted for it
    now: Vec<f64>,           // what each row could vote, in the later picture
    then: Vec<f64>,          // and in the earlier one
    top: i64,                // the pane's first row
    bottom: i64,             // the row after its last
    low: i64,                // first changed row
    high: i64,               // end of the changed rows
    total: f64,              // all votes
}

// A value from a list, or nothing (0) outside it.
fn get<T: Copy + Default>(list: &[T], at: i64) -> T {
    usize::try_from(at).ok().and_then(|at| list.get(at)).copied().unwrap_or_default()
}

// The most votes for any other distance, up or down.
fn second(distance: i64, votes: &[f64], farthest: i64) -> f64 {
    let mut most: f64 = 0.0;
    for shift in 2 - farthest..farthest {
        let i = farthest + shift;
        if (shift - distance).abs() > 3 && shift.abs() > 1 {
            most = most.max(get(votes, i) + get(votes, i - 1)).max(get(votes, i) + get(votes, i + 1));
        }
    }
    most
}

impl Search {
    // Where else in the pane a piece of a row fits. None = too many places to mean anything.
    fn places(&self, from: &Column, to: &Column, row: i64, change: f64) -> Option<Vec<i64>> {
        let points = self.size.points as f64;
        let moved = change >= points * 2.2;
        let limit = (points * 1.3).max(if moved { change * 0.4 } else { 0.0 });
        let mut fits = Vec::new();
        let mut other = self.top.max(row - self.farthest);
        while other < self.bottom.min(row + self.farthest + 1) && fits.len() <= COMMON {
            if (other - row).abs() >= if moved { 2 } else { 4 } && !self.size.unlike(from, row, to, other, limit) && self.size.difference(from, row, to, other, limit) <= limit {
                fits.push(other - row);
            }
            other += 1;
        }
        (fits.len() <= COMMON).then_some(fits)
    }

    // Compare one column, up and down from the wheel. True = it stayed where it was.
    fn look(&mut self, a: &Picture, b: &Picture, left: i64, bit: u32) -> bool {
        let size = self.size;
        let (before, after) = (size.column(a, left), size.column(b, left));
        let mut changed: Vec<(i64, f64)> = Vec::new();
        let mut ends = [self.top, self.bottom];
        // the pointers that lie over this column
        let covers: Vec<i64> = self.arrows.iter().filter(|(x, _)| left <= x + CURSOR.1 && left + size.wide > x - CURSOR.0).map(|(_, y)| *y).collect();
        let (mut stayed, mut around, mut went) = (0.0, 0.0, 0.0);
        for (side, way) in [(0usize, -1i64), (1, 1)] {
            let mut quiet = 0.0;
            let mut edge = None;
            let mut row = if side == 1 { self.cy } else { self.cy - self.pace };
            let mut i = -1i64; // counts the rows looked at
            while (row - self.cy).abs() <= self.radius && row >= self.top && row < self.bottom {
                let here = row;
                row += way * self.pace; // ready for the next turn
                i += 1;
                if covers.iter().any(|at| here >= at - CURSOR.2 && here <= at + CURSOR.3) {
                    continue; // the pointer is in the way
                }
                let change = size.difference(&after, here, &before, here, f64::INFINITY);
                if change >= size.points as f64 * 2.2 {
                    stayed += quiet;
                    quiet = 0.0;
                    edge = None;
                    changed.push((here, change));
                    self.low = self.low.min(here);
                    self.high = self.high.max(here + self.pace);
                    continue;
                }
                // A few rows are enough to tell that something stayed.
                if i % 2 != 0 {
                    continue;
                }
                let Some(fits) = self.places(&after, &before, here, change) else { continue };
                let first = *edge.get_or_insert(here);
                quiet += size.worth(&after, here, fits.len());
                if quiet < STILL {
                    continue;
                }
                ends[side] = if side == 1 { first } else { first + 1 };
                break;
            }
            around += quiet;
        }
        // Until something moved, what stayed above and below can show that the pane is less high.
        if self.total == 0.0 && (ends[1] - ends[0]) as f64 >= size.height as f64 * 0.1 {
            (self.top, self.bottom) = (ends[0], ends[1]);
        } else {
            stayed += around;
        }
        let band = self.pace * 4;
        for (row, change) in changed {
            // once from the later picture to the earlier one, once the other way round
            for (from, to, sign) in [(&after, &before, 1i64), (&before, &after, -1)] {
                let Some(fits) = self.places(from, to, row, change) else { continue };
                let weight = size.worth(from, row, fits.len());
                went += weight;
                self.total += weight;
                if sign > 0 { self.now[row as usize] += weight } else { self.then[row as usize] += weight }
                for shift in fits {
                    let i = (shift * sign + self.farthest) as usize;
                    self.votes[i] += weight;
                    self.columns[i] |= bit;
                    let was = if sign > 0 { row + shift } else { row }; // where it was before
                    self.parts[i] |= 1 << ((was / band) % 31);
                }
            }
        }
        stayed >= 1.0 && stayed > went
    }

    // The distance with the most votes in one direction.
    fn best(&self, direction: i64) -> Best {
        let edge = self.radius as f64 * 0.7;
        let first = if (self.low as f64) < self.cy as f64 - edge { self.top } else { self.low };
        let last = if self.high as f64 > self.cy as f64 + edge { self.bottom } else { self.high };
        let (mut score, mut distance, mut spread) = (0.0, 0, false);
        let most = self.farthest.min(((last - first) as f64 * 0.88).floor() as i64);
        for shift in 2..=most {
            let i = self.farthest + shift * direction;
            // two neighbours share the votes when something moved by half a dot
            let both = get(&self.votes, i) + get(&self.votes, i + direction);
            let columns: u32 = get(&self.columns, i) | get(&self.columns, i + direction);
            let parts: u32 = get(&self.parts, i) | get(&self.parts, i + direction);
            if both > score && columns.count_ones() >= 2 && parts.count_ones() >= 3 {
                (score, distance, spread) = (both, shift * direction, parts.count_ones() >= 5);
            }
        }
        // Leave out what the scroll moved past the edge.
        let sum = |weights: &[f64], from: i64, to: i64| (from.max(0)..to.min(self.size.height)).map(|row| weights[row as usize]).sum::<f64>();
        let possible = sum(&self.now, first - distance, last - distance) + sum(&self.then, first + distance, last + distance);
        Best { score, distance, spread, share: score / possible }
    }

    // Is it sure enough that the page moved this way?
    fn moved(&self, way: i64, near: &Option<(Vec<f64>, f64)>) -> bool {
        let (forward, back) = (self.best(way), self.best(-way));
        // A page can scroll beside a video: what is near the wheel must take part.
        if let Some((votes, total)) = near {
            let i = self.farthest + forward.distance;
            let both = get(votes, i) + get(votes, i + way);
            if both < total * 0.01 || both < second(forward.distance, votes, self.farthest) {
                return false;
            }
        }
        (forward.score >= 5.0 && forward.share >= 0.4 && forward.score * forward.share > back.score * back.share * 3.0)
            || (forward.score >= 20.0 && forward.share >= 0.2 && forward.spread && forward.score > second(forward.distance, &self.votes, self.farthest) * 3.0)
    }
}

// Some(true) = it scrolled, Some(false) = it did not, None = much changed but nobody can tell how far.
pub fn compare(a: &Picture, b: &Picture, at: Wheel) -> Option<bool> {
    let inside = (0.0..=1000.0).contains(&at.x) && (0.0..=1000.0).contains(&at.y);
    let (width, height) = (a.width as i64, a.height as i64);
    let bytes = (width * height * 4) as usize;
    if !inside || at.dy == 0.0 || at.dy.is_nan() || width != b.width as i64 || height != b.height as i64 || width < 32 || height < 32 || a.pixels.len() != bytes || b.pixels.len() != bytes {
        return Some(false);
    }
    let pixel = |x: f64, y: f64| ((x * (width - 1) as f64 / 1000.0).round() as i64, (y * (height - 1) as f64 / 1000.0).round() as i64);
    let (cx, cy) = pixel(at.x, at.y);
    let mut arrows = vec![(cx, cy)];
    arrows.extend(at.mouse.map(|(x, y)| pixel(x, y)));
    let wide = (width / 34).max(8);
    let gap = (wide / 16).max(1);
    let size = Size { width, height, wide, gap, points: (wide / gap) as usize };
    let farthest = (height as f64 * 0.88).floor() as i64;
    let lanes = (2 * farthest + 1) as usize;
    let mut search = Search {
        size, cy, arrows, farthest,
        radius: (height as f64 * 0.38).ceil() as i64,
        pace: (height as f64 / 270.0).round().max(1.0) as i64,
        votes: vec![0.0; lanes], columns: vec![0; lanes], parts: vec![0; lanes],
        now: vec![0.0; height as usize], then: vec![0.0; height as usize],
        top: 0, bottom: height, low: height, high: 0, total: 0.0,
    };
    let way = if at.dy > 0.0 { 1 } else { -1 };
    let began = Instant::now();
    let mut near: Option<(Vec<f64>, f64)> = None; // the votes of the first columns
    // Start at the wheel and look outward. Whatever stayed belongs to another pane: stop there.
    let start = (width - wide).min((cx - wide / 2).max(0));
    if search.look(a, b, start, 1) {
        return Some(false);
    }
    let mut open = [true, true]; // left and right still to be searched
    let mut rooms = [[search.top, search.bottom]; 2]; // the pane's height on each side
    let mut i = 1i64;
    while open[0] || open[1] {
        if i > 2 && search.total >= ENOUGH {
            if search.moved(way, &near) {
                return Some(true);
            }
            if near.is_none() {
                near = Some((search.votes.clone(), search.total));
            }
            if began.elapsed() > PATIENCE {
                return None;
            }
        }
        for side in 0..2 {
            let left = start + if side == 1 { i } else { -i } * wide;
            if search.total == 0.0 {
                [search.top, search.bottom] = rooms[side];
            }
            open[side] = open[side] && left >= 0 && left + wide <= width && !search.look(a, b, left, 1 << (1 + (2 * i + side as i64) % 30));
            if search.total == 0.0 {
                rooms[side] = [search.top, search.bottom];
            }
        }
        i += 1;
    }
    if search.moved(way, &near) {
        Some(true)
    } else if near.is_some() && !search.moved(-way, &near) {
        None
    } else {
        Some(false)
    }
}

// Checks run by "cargo test skyscroll".
#[cfg(test)]
mod tests {
    use super::*;

    // A made-up page of random-looking dots, moved up by "shift" rows.
    fn page(shift: i64) -> Picture {
        let (width, height) = (320i64, 240i64);
        let mut pixels = Vec::new();
        for y in 0..height {
            for x in 0..width {
                let mut v = ((x / 3) as u64).wrapping_mul(2654435761) ^ ((y + shift + 1000) as u64 / 2).wrapping_mul(40503);
                v ^= v >> 13;
                v = v.wrapping_mul(2246822519);
                let shade = (v >> 16) as u8;
                pixels.extend([shade, shade, shade, 255]);
            }
        }
        Picture { width: width as u32, height: height as u32, pixels }
    }

    fn wheel(dy: f64) -> Wheel {
        Wheel { x: 500.0, y: 500.0, dy, mouse: None }
    }

    #[test]
    fn notices_a_scroll_in_the_asked_direction_only() {
        assert_eq!(compare(&page(0), &page(30), wheel(130.0)), Some(true)); // the page moved up = scrolled down
        assert_eq!(compare(&page(30), &page(0), wheel(-130.0)), Some(true));
        assert_ne!(compare(&page(30), &page(0), wheel(130.0)), Some(true)); // the wrong way
        assert_eq!(compare(&page(0), &page(0), wheel(130.0)), Some(false)); // nothing changed
    }

    #[test]
    fn refuses_pictures_it_cannot_compare() {
        let mut small = page(0);
        small.width = 180;
        assert_eq!(compare(&page(0), &small, wheel(130.0)), Some(false));
        assert_eq!(compare(&page(0), &page(30), Wheel { x: -100.0, ..wheel(130.0) }), Some(false));
        assert_eq!(compare(&page(0), &page(30), wheel(0.0)), Some(false));
    }
}
