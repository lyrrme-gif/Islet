// skyglide.rs: Opensky's "Slower mouse": the pointer travels to its target so the person can follow it.
use std::sync::atomic::{AtomicBool, Ordering}; // the on / off switch
use std::time::Duration; // the pause between moves
use windows::Win32::Foundation::{HWND, POINT}; // a window and a spot on the screen
use windows::Win32::UI::WindowsAndMessaging::{GetAncestor, GetCursorPos, GetForegroundWindow, GetWindowThreadProcessId, WindowFromPoint, GA_ROOT}; // pointer and windows

const FRAMES: i32 = 16; // moves per glide, as Opensky does
const TAKEN: &str = "Paused: you moved the mouse, or the screen changed. Nothing was clicked."; // why a glide gave up
static ON: AtomicBool = AtomicBool::new(false); // off unless Settings says so

// The engine passes the setting on.
pub fn set_on(on: bool) {
    ON.store(on, Ordering::Relaxed);
}

// Is the setting on?
pub fn is_on() -> bool {
    ON.load(Ordering::Relaxed)
}

// The spots from start to end; the last one is exactly the end.
fn path(start: (i32, i32), end: (i32, i32)) -> Vec<(i32, i32)> {
    let along = |a: i32, b: i32, i: i32| a + (b - a) * i / FRAMES; // part of the way
    (1..=FRAMES).map(|i| (along(start.0, end.0, i), along(start.1, end.1, i))).collect()
}

// Where the pointer is now.
fn pointer() -> Option<(i32, i32)> {
    let mut at = POINT::default(); // filled by Windows
    unsafe { GetCursorPos(&mut at) }.ok().map(|_| (at.x, at.y))
}

// A place in thousandths of the shared screen (left, top, width, height) as real screen dots.
pub fn dots((left, top, w, h): (f64, f64, f64, f64), x: f64, y: f64) -> (i32, i32) {
    ((left + x * w / 1000.0) as i32, (top + y * h / 1000.0) as i32)
}

// Is this Islet's own window (or a part of it)?
fn ours(window: HWND) -> bool {
    let mut owner = 0; // the program that owns it, filled by Windows
    unsafe { GetWindowThreadProcessId(GetAncestor(window, GA_ROOT), Some(&mut owner)) }; // ask about the whole window, not a part
    owner == std::process::id() // the same program as us
}

// Glide to the spot. Gives up when the person moves the mouse or another window takes the front or the spot.
pub fn to(end: (i32, i32)) -> Result<(), &'static str> {
    if !is_on() {
        return Ok(()); // the usual single jump happens in the sender
    }
    let spot = POINT { x: end.0, y: end.1 };
    let windows = || unsafe { (GetForegroundWindow(), WindowFromPoint(spot)) }; // what the click would reach
    let before = windows(); // as it was when the step was checked
    let mut last = pointer().ok_or(TAKEN)?;
    for next in path(last, end) {
        if pointer() != Some(last) {
            return Err(TAKEN); // somebody else moved it
        }
        crate::skypress::put_back((next.0 as f64, next.1 as f64));
        std::thread::sleep(Duration::from_millis(20)); // slow enough to see
        last = pointer().ok_or(TAKEN)?; // Windows may stop it at a screen edge
    }
    let after = windows(); // as it is now
    // Islet covers the screen and only lets clicks through once the pointer has left the island, so its own window at the spot is no change.
    if after.0 != before.0 || (after.1 != before.1 && !ours(before.1)) {
        return Err(TAKEN); // something popped up on the way
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn thousandths_become_dots() {
        assert_eq!(dots((0.0, 0.0, 1920.0, 1080.0), 500.0, 500.0), (960, 540)); // the middle
        assert_eq!(dots((1920.0, 0.0, 1000.0, 1000.0), 10.0, 20.0), (1930, 20)); // a second screen
    }

    #[test]
    fn the_path_ends_on_the_target() {
        let spots = path((0, 100), (160, -60));
        assert_eq!(spots.len(), 16);
        assert_eq!(spots[0], (10, 90));
        assert_eq!(spots[15], (160, -60));
    }
}