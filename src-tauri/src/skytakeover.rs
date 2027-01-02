// Notices when the person takes over: the pointer moving, keys still held, another window coming to the front.
// Ported from Opensky (app/input-guard.js: pointerMode, movedDuringAction, watchMovement, alignWindowsPointer,
// foreground, waitForRelease and its two users), MIT, see THIRD_PARTY.md. The Mac parts are left out.
#![allow(dead_code)] // not used by the engine yet

use std::collections::HashSet; // a bag of key numbers, each one once

type Point = (f64, f64); // a place on the screen: across, down

const TOOK: &str = "Paused \u{2014} You took control"; // said when the person steps in

// How far the pointer may be off before it counts as the person's doing.
#[derive(Clone, Copy, PartialEq, Debug)] // copied freely and compared
pub enum Mode {
    Sensitive,  // the smallest movement counts
    Standard,   // a little room
    Controller, // a game controller stick drifts slowly
}

// The mode for a saved setting. Anything unknown means Standard, the Windows default.
pub fn pointer_mode(value: &str) -> Mode {
    match value {
        "sensitive" => Mode::Sensitive,
        "controller" => Mode::Controller,
        _ => Mode::Standard,
    }
}

// The distance allowed in each mode.
fn limit(mode: Mode) -> f64 {
    match mode {
        Mode::Sensitive => 5.0,
        Mode::Standard => 10.0,
        Mode::Controller => 16.0,
    }
}

// The straight-line distance between two places.
fn distance(a: Point, b: Point) -> f64 {
    (a.0 - b.0).hypot(a.1 - b.1)
}

// While acting: measured from where the pointer should be, so small offsets never add up.
pub fn moved_during_action(mode: Mode, expected: Point, current: Point) -> bool {
    distance(expected, current) > limit(mode)
}

// Watches the pointer while the model is being waited for.
pub struct Watch {
    mode: Mode,                  // how strict
    origin: Option<Point>,       // where it was at the first look
    anchor: Point,               // what it is compared with
    previous: f64,               // time of the last look, in ms
}

impl Watch {
    // A fresh watch for one wait.
    pub fn new(mode: Mode) -> Watch {
        Watch { mode, origin: None, anchor: (0.0, 0.0), previous: 0.0 }
    }

    // One look. True = the person moved the pointer.
    pub fn moved(&mut self, point: Point, now: f64) -> bool {
        let Some(origin) = self.origin else {
            // the first look only remembers
            self.origin = Some(point);
            self.anchor = point;
            self.previous = now;
            return false;
        };
        let offset = distance(self.anchor, point);
        if offset > limit(self.mode).max(6.0) {
            return true; // one big jump
        }
        if self.mode == Mode::Controller {
            if distance(origin, point) > 64.0 {
                return true; // drifted too far in total
            }
            // Follow a slow drift: up to 25 dots a second, and a long stall counts as 150 ms at most.
            let allowance = (now - self.previous).max(0.0).min(150.0) / 40.0;
            self.previous = now;
            let part = if offset > 0.0 { (allowance / offset).min(1.0) } else { 0.0 };
            self.anchor.0 += (point.0 - self.anchor.0) * part;
            self.anchor.1 += (point.1 - self.anchor.1) * part;
        }
        false
    }
}

// Windows clicks wherever the pointer is, so it must be exactly on the target before a click.
// "cursor" reads the pointer, "place" puts it on the target. A small drift earns one more try.
pub fn align_pointer(target: Point, mut cursor: impl FnMut() -> Point, mut place: impl FnMut(Point), mode: Option<Mode>) -> Result<(), &'static str> {
    if cursor() == target {
        return Ok(()); // already there
    }
    place(target);
    let seen = cursor();
    if seen == target {
        return Ok(());
    }
    if mode.is_some_and(|m| !moved_during_action(m, target, seen)) {
        place(target); // only a little off: try once more
        if cursor() == target {
            return Ok(());
        }
    }
    Err("Paused \u{2014} The pointer moved off target")
}

// While the keyboard moves between apps, Windows names no window for a moment, or the taskbar.
// Looks again for up to 400 ms. "check" stops the wait if the person takes over.
// "passing" says which windows only pass through, unless it is the expected one.
pub fn foreground<W: PartialEq>(
    expected: Option<&W>,
    mut active: impl FnMut() -> Option<W>,
    passing: impl Fn(&W) -> bool,
    mut check: impl FnMut() -> Result<(), &'static str>,
    mut now: impl FnMut() -> u64,
    mut delay: impl FnMut(u64),
) -> Result<Option<W>, &'static str> {
    let deadline = now() + 400;
    loop {
        let window = active();
        let settled = window.as_ref().is_some_and(|w| Some(w) == expected || !passing(w));
        if settled || now() >= deadline {
            return Ok(window); // the caller decides if it is the right one
        }
        delay(5);
        check()?;
    }
}

// What waiting for keys to lift needs from the outside.
pub trait Keys {
    fn down(&mut self) -> Vec<i32>;          // keyboard keys held right now
    fn button_down(&mut self) -> bool;       // is a mouse button held
    fn interrupted(&mut self) -> bool;       // did something else stop the wait
    fn ready(&mut self) -> bool { true }     // anything more to wait for
    fn now(&mut self) -> u64;                // time in ms
    fn delay(&mut self, ms: u64);            // pause
}

// Only keys in "allowed" may still be down, and each loses that right once it is let go.
// Waits at most 600 ms for all of them to lift.
pub fn wait_for_release(keys: &mut impl Keys, allowed: &[i32]) -> Result<(), &'static str> {
    let mut remaining: HashSet<i32> = allowed.iter().copied().collect();
    let deadline = keys.now() + 600;
    loop {
        let down = keys.down();
        if keys.now() >= deadline || keys.interrupted() || keys.button_down() || down.iter().any(|k| !remaining.contains(k)) {
            return Err(TOOK);
        }
        if down.is_empty() && keys.ready() {
            return Ok(());
        }
        remaining = down.into_iter().collect();
        keys.delay(12);
    }
}

// After Ctrl+Shift+Enter (approve), with the left and right forms of Ctrl and Shift.
pub fn wait_for_approval_release(keys: &mut impl Keys) -> Result<(), &'static str> {
    wait_for_release(keys, &[13, 16, 17, 0xa0, 0xa1, 0xa2, 0xa3])
}

// Fast typists press Enter before the last letter is up: all keys that were down when sending must lift.
pub fn wait_for_enter_release(keys: &mut impl Keys, sent_with: Option<&[i32]>) -> Result<(), &'static str> {
    wait_for_release(keys, sent_with.unwrap_or(&[13]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_jump_counts_and_a_controller_drift_is_followed() {
        assert_eq!(pointer_mode("nonsense"), Mode::Standard);
        let mut watch = Watch::new(Mode::Standard);
        assert!(!watch.moved((0.0, 0.0), 0.0) && !watch.moved((9.0, 0.0), 10.0));
        assert!(watch.moved((11.0, 0.0), 20.0));
        let mut stick = Watch::new(Mode::Controller);
        // 2 dots every 100 ms: followed, until 64 dots from the start
        let first = (0..60).find(|&i| stick.moved((i as f64 * 2.0, 0.0), i as f64 * 100.0));
        assert_eq!(first, Some(33));
    }

    #[test]
    fn the_pointer_gets_one_more_try_when_only_a_little_off() {
        let at = std::cell::Cell::new((0.0, 0.0));
        let mut tries = 0;
        let done = align_pointer((50.0, 50.0), || at.get(), |p| { tries += 1; at.set(if tries == 1 { (p.0 + 2.0, p.1) } else { p }) }, Some(Mode::Standard));
        assert_eq!((done, tries), (Ok(()), 2));
        assert!(align_pointer((9.0, 9.0), || (500.0, 0.0), |_| {}, Some(Mode::Standard)).is_err());
    }

    #[test]
    fn a_passing_window_is_waited_out() {
        let mut seen = vec![None, Some("taskbar"), Some("notepad")].into_iter();
        let time = std::cell::Cell::new(0);
        let got = foreground(None, || seen.next().flatten(), |w| *w == "taskbar", || Ok(()), || time.get(), |ms| time.set(time.get() + ms));
        assert_eq!(got, Ok(Some("notepad")));
    }

    // A fake keyboard: one list of held keys per look.
    struct Fake(Vec<Vec<i32>>, u64);
    impl Keys for Fake {
        fn down(&mut self) -> Vec<i32> { if self.0.len() > 1 { self.0.remove(0) } else { self.0[0].clone() } }
        fn button_down(&mut self) -> bool { false }
        fn interrupted(&mut self) -> bool { false }
        fn now(&mut self) -> u64 { self.1 }
        fn delay(&mut self, ms: u64) { self.1 += ms }
    }

    #[test]
    fn keys_may_lift_but_not_come_back() {
        assert_eq!(wait_for_approval_release(&mut Fake(vec![vec![13, 17], vec![17], vec![]], 0)), Ok(()));
        assert_eq!(wait_for_enter_release(&mut Fake(vec![vec![13], vec![], vec![]], 0), None), Ok(()));
        assert!(wait_for_release(&mut Fake(vec![vec![13, 65], vec![13], vec![13, 65]], 0), &[13, 65]).is_err()); // A came back
        assert!(wait_for_release(&mut Fake(vec![vec![13]], 0), &[13]).is_err()); // never lifted
    }
}
