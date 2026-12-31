// Counts the person's mouse clicks and key presses, so the safety check can tell when they take over.
// Ported from Opensky (app/input-guard.js: windowsKeyboard, countPresses, countStrokes), MIT, see THIRD_PARTY.md.
// Only counts are kept. Which key was pressed is never saved or sent anywhere.
// It only sees what is down when it looks, so whoever uses it must look often.
#![allow(dead_code)] // not used by the engine yet

use crate::skyguardclass::Hands; // the counts the safety check reads
use std::collections::HashSet; // a bag of key numbers, each one once
use windows::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState; // asks Windows if a key is down

const BUTTONS: [i32; 5] = [1, 2, 4, 5, 6]; // left, right, middle and the two side mouse buttons
const MODIFIERS: [i32; 11] = [16, 17, 18, 91, 92, 0xa0, 0xa1, 0xa2, 0xa3, 0xa4, 0xa5]; // Shift, Ctrl, Alt, Windows: nothing by themselves

// Keys that type nothing and change nothing (locks, media, F13 to F24 and so on).
fn idle_keys() -> impl Iterator<Item = i32> {
    [0x13, 0x14, 0x15, 0x16, 0x17, 0x18, 0x19, 0x1a, 0x1c, 0x1d, 0x1e, 0x1f, 0x29, 0x2a, 0x2b, 0x2c, 0x2f, 0x5e, 0x5f]
        .into_iter()
        .chain(0x7c..0xa0) // F13 up to just before the left Shift
        .chain(0xa6..0xba) // browser, volume, media and app keys
}

// The counter. "read" answers for one key: below zero = down now, odd = pressed since the last look.
pub struct Counter<R: FnMut(i32) -> i16> {
    read: R,                    // how to ask about a key
    latched: HashSet<i32>,      // idle keys that were already reported down at the start
    before: HashSet<i32>,       // keys still down since before the request
    buttons_down: HashSet<i32>, // mouse buttons down at the last look
    keys_down: HashSet<i32>,    // keys down at the last look
    clicks: u64,                // mouse presses so far
    strokes: u64,               // key presses so far
}

// The real counter, which asks Windows.
pub fn real() -> Counter<impl FnMut(i32) -> i16> {
    Counter::new(|key| unsafe { GetAsyncKeyState(key) })
}

impl<R: FnMut(i32) -> i16> Counter<R> {
    pub fn new(read: R) -> Self {
        Counter { read, latched: HashSet::new(), before: HashSet::new(), buttons_down: HashSet::new(), keys_down: HashSet::new(), clicks: 0, strokes: 0 }
    }

    // One look at one key or button.
    fn held(&mut self, key: i32) -> i16 {
        let mut state = (self.read)(key);
        if state >= 0 {
            self.before.remove(&key); // it was let go
        }
        if self.latched.contains(&key) {
            if state < 0 && state & 1 == 0 {
                state = 0; // still the same old stuck key: treat as up
            } else {
                self.latched.remove(&key); // let go or pressed afresh: count it again
            }
        }
        if BUTTONS.contains(&key) {
            if state & 1 != 0 || (state < 0 && !self.buttons_down.contains(&key)) {
                self.clicks += 1; // a new press, even one that is already over
            }
            if state < 0 {
                self.buttons_down.insert(key);
            } else {
                self.buttons_down.remove(&key);
            }
        }
        state
    }

    // Every keyboard key that is down right now.
    fn down(&mut self) -> Vec<i32> {
        (8..=0xe2)
            .filter(|key| !(0xc3..=0xda).contains(key) && *key != 0xe0 && *key != 0xe1) // skip game controllers and two codes without a character
            .filter(|key| self.held(*key) < 0)
            .collect()
    }

    // A new request starts: remember what is already down.
    pub fn begin(&mut self) {
        self.latched.clear();
        self.before.clear();
        for key in idle_keys() {
            if (self.read)(key) < 0 {
                self.latched.insert(key);
            }
        }
        self.before = self.down().into_iter().collect();
    }

    // Is a key still down from before the request? It would change what gets typed.
    pub fn stuck(&mut self) -> bool {
        self.down().iter().any(|key| self.before.contains(key))
    }

    // Is any key down right now?
    pub fn typing(&mut self) -> bool {
        !self.down().is_empty()
    }

    // How many mouse presses so far.
    pub fn clicks(&mut self) -> u64 {
        for button in BUTTONS {
            self.held(button);
        }
        self.clicks
    }

    // How many key presses so far. A key held down counts once.
    pub fn strokes(&mut self) -> u64 {
        let now: HashSet<i32> = self.down().into_iter().collect();
        self.strokes += now.iter().filter(|key| !self.keys_down.contains(key) && !MODIFIERS.contains(key)).count() as u64;
        self.keys_down = now;
        self.strokes
    }

    // Both counts at one moment. "at" is the time in ms. The pointer place is filled in by the caller later.
    pub fn hands(&mut self, at: u64) -> Hands {
        let clicks = self.clicks();
        let strokes = self.strokes();
        Hands { at, clicks: Some(clicks), strokes: Some(strokes), mouse: None }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{cell::RefCell, collections::HashMap, rc::Rc}; // a fake keyboard the test can change

    const DOWN: i16 = i16::MIN; // "down now"

    // Makes a counter that reads from a fake keyboard.
    fn fake() -> (Rc<RefCell<HashMap<i32, i16>>>, Counter<impl FnMut(i32) -> i16>) {
        let keys = Rc::new(RefCell::new(HashMap::new()));
        let seen = keys.clone();
        (keys, Counter::new(move |key| *seen.borrow().get(&key).unwrap_or(&0)))
    }

    #[test]
    fn a_press_counts_once_however_long_it_is_held() {
        let (keys, mut counter) = fake();
        keys.borrow_mut().extend([(65, DOWN), (16, DOWN), (1, DOWN)]); // A, Shift, left button
        assert_eq!((counter.strokes(), counter.strokes()), (1, 1)); // Shift alone adds nothing
        assert_eq!((counter.clicks(), counter.clicks()), (1, 1));
        keys.borrow_mut().clear();
        assert_eq!((counter.strokes(), counter.clicks()), (1, 1));
        keys.borrow_mut().extend([(65, DOWN), (1, 1)]); // A again, and a click that is already over
        assert_eq!((counter.strokes(), counter.clicks()), (2, 2));
    }

    #[test]
    fn a_stuck_idle_key_is_ignored_until_it_is_let_go() {
        let (keys, mut counter) = fake();
        keys.borrow_mut().insert(0x7c, DOWN); // F13 reported down the whole time
        counter.begin();
        assert!(!counter.typing() && !counter.stuck());
        keys.borrow_mut().clear();
        assert!(!counter.typing());
        keys.borrow_mut().insert(0x7c, DOWN); // pressed afresh
        assert!(counter.typing());
    }

    #[test]
    fn a_normal_key_down_from_before_is_stuck() {
        let (keys, mut counter) = fake();
        keys.borrow_mut().insert(65, DOWN);
        counter.begin();
        assert!(counter.stuck());
        keys.borrow_mut().clear();
        assert!(!counter.stuck());
        keys.borrow_mut().insert(65, DOWN);
        assert!(!counter.stuck()); // this one is new
    }
}
