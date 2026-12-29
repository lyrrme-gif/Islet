// ghost.rs: GHOST MODE. Put the mouse on the island and tap the LEFT Ctrl key: the island turns see-through and clicks go to what is behind it. It comes back when the mouse leaves (or on a second tap).
// This file only decides "is the island a ghost right now?". main.rs asks it every round of the cursor loop; src/ghost.ts draws the look.

// A true / false flag that several threads can share safely.
use std::sync::atomic::{AtomicBool, Ordering};
// A moment in time and a length of time (how long Ctrl was held).
use std::time::{Duration, Instant};
// GetAsyncKeyState = "is this key held down right now?"; VK_CONTROL = either Ctrl, VK_LCONTROL = the LEFT one (the right one is the push-to-talk key).
use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_CONTROL, VK_LCONTROL};

// True while the setting "Tap Ctrl to see through" is on. The page tells us through ghost_set_enabled.
static ENABLED: AtomicBool = AtomicBool::new(false);

// Held longer than this and it is not a tap (the person is about to Ctrl+scroll or changed their mind).
const TAP_LIMIT: Duration = Duration::from_millis(400);
// Extra room around the island (CSS pixels), so a shaky hand on the very edge does not flicker.
const MARGIN: f64 = 8.0;

// The page switches ghost mode on or off (the setting "islandGhost").
#[tauri::command]
pub fn ghost_set_enabled(on: bool) {
    // Store the switch; the cursor loop reads it.
    ENABLED.store(on, Ordering::SeqCst);
}

// A place on the page as four edges.
#[derive(Clone, Copy)]
pub struct Spot {
    pub left: f64,
    pub top: f64,
    pub right: f64,
    pub bottom: f64,
}

impl Spot {
    // One spot around every rectangle that is really there (x, y, width, height). It reaches up to the top of the screen, so the gap above a floating island counts too. None = nothing is on screen.
    pub fn around(rects: &[(f64, f64, f64, f64)]) -> Option<Spot> {
        // Skip the empty ones, turn each into edges and grow one box around them all.
        rects.iter().filter(|r| r.2 > 0.0 && r.3 > 0.0).fold(None, |all: Option<Spot>, &(x, y, width, height)| {
            // The first one starts the box.
            let a = all.unwrap_or(Spot { left: x, top: 0.0, right: x + width, bottom: y + height });
            Some(Spot { left: a.left.min(x), top: 0.0, right: a.right.max(x + width), bottom: a.bottom.max(y + height) })
        })
    }

    // Is the point on this spot (with the small margin)?
    fn has(&self, x: f64, y: f64) -> bool {
        x >= self.left - MARGIN && x <= self.right + MARGIN && y >= self.top - MARGIN && y <= self.bottom + MARGIN
    }
}

// What ghost mode remembers between two rounds.
#[derive(Default)]
pub struct Ghost {
    // The spot the island had when it turned see-through. None = it is solid.
    spot: Option<Spot>,
    // When Ctrl went down on the island. None = no tap is being watched.
    pressed: Option<Instant>,
    // Was Ctrl down in the last round?
    was_ctrl: bool,
}

// Is this key or mouse button held right now? (The top bit of the answer means "down".)
fn key_down(key: i32) -> bool {
    // "unsafe" is needed because this is a call into Windows; it only reads the key state.
    (unsafe { GetAsyncKeyState(key) } as u16) & 0x8000 != 0
}

impl Ghost {
    // One round: read the keys, then decide. "cursor" is in CSS pixels, "now_spot" is where our parts are now. Returns true while the island is a ghost.
    pub fn update(&mut self, cursor: (f64, f64), now_spot: Option<Spot>) -> bool {
        // Switched off: forget everything.
        if !ENABLED.load(Ordering::SeqCst) {
            *self = Ghost::default();
            return false;
        }
        // Is the left Ctrl down?
        let ctrl = key_down(i32::from(VK_LCONTROL.0));
        // Only while it is down do we ask about every other key and mouse button (so Ctrl+C or Ctrl+click is not a tap). The two Ctrl codes are skipped.
        let other = ctrl && (1..255).any(|key| key != i32::from(VK_CONTROL.0) && key != i32::from(VK_LCONTROL.0) && key_down(key));
        // Decide.
        self.step(cursor, now_spot, ctrl, other, Instant::now())
    }

    // The rules alone, without asking Windows (so they can be tested).
    fn step(&mut self, (x, y): (f64, f64), now_spot: Option<Spot>, ctrl: bool, other: bool, time: Instant) -> bool {
        // Nothing of ours on screen any more (full screen hid it): no ghost.
        if now_spot.is_none() {
            self.spot = None;
        }
        // Is the cursor on the island, either where it was when it turned see-through or where it is now?
        let on = now_spot.is_some_and(|s| s.has(x, y)) || self.spot.is_some_and(|s| s.has(x, y));
        // The mouse left: solid again.
        if !on {
            self.spot = None;
        }
        // Ctrl just went down: start watching, but only on the island and with nothing else held.
        if ctrl && !self.was_ctrl {
            self.pressed = (on && !other).then_some(time);
        }
        // Another key or button, or the mouse left: this is not a tap.
        if other || !on {
            self.pressed = None;
        }
        // Ctrl just came up: a short, clean press flips the ghost.
        if !ctrl && self.was_ctrl && self.pressed.take().is_some_and(|start| time.duration_since(start) <= TAP_LIMIT) {
            self.spot = if self.spot.is_some() { None } else { now_spot };
        }
        // Remember Ctrl for the next round.
        self.was_ctrl = ctrl;
        // A spot means "ghost".
        self.spot.is_some()
    }
}

// Tests. Run them with: cargo test ghost (in the src-tauri folder).
#[cfg(test)]
mod tests {
    use super::*;

    // An island 200 wide and 40 high at the top.
    fn island() -> Option<Spot> {
        Spot::around(&[(100.0, 0.0, 200.0, 40.0), (0.0, 0.0, 0.0, 0.0)])
    }

    // Press Ctrl and let it go again after "held" milliseconds.
    fn tap(ghost: &mut Ghost, at: (f64, f64), held: u64) -> bool {
        let start = Instant::now();
        ghost.step(at, island(), true, false, start);
        ghost.step(at, island(), false, false, start + Duration::from_millis(held))
    }

    #[test]
    fn tap_turns_it_on_and_off() {
        let mut ghost = Ghost::default();
        assert!(tap(&mut ghost, (150.0, 20.0), 100));
        assert!(!tap(&mut ghost, (150.0, 20.0), 100));
    }

    #[test]
    fn leaving_makes_it_solid() {
        let mut ghost = Ghost::default();
        assert!(tap(&mut ghost, (150.0, 20.0), 100));
        assert!(!ghost.step((150.0, 300.0), island(), false, false, Instant::now()));
    }

    #[test]
    fn not_a_tap() {
        let mut ghost = Ghost::default();
        // Held too long, or away from the island.
        assert!(!tap(&mut ghost, (150.0, 20.0), 900));
        assert!(!tap(&mut ghost, (600.0, 20.0), 100));
        // Ctrl+C: another key went down while Ctrl was held.
        let now = Instant::now();
        ghost.step((150.0, 20.0), island(), true, false, now);
        ghost.step((150.0, 20.0), island(), true, true, now);
        assert!(!ghost.step((150.0, 20.0), island(), false, false, now));
    }
}
