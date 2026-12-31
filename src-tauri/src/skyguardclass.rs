// skyguardclass.rs: the safety check itself, a Rust translation of the Guard class in Opensky's app/controls/guard.js, MIT, licence notice in THIRD_PARTY.md.
// Ported so far: asks, wrote, written, moved, hands, and their part of reset. Nothing uses this file yet.
#![allow(dead_code)] // used once the engine calls the Guard

use crate::skyguard::{contains, keys_at, mostly, overlap, within, Rect, EVERYTHING}; // places on the screen
use serde_json::Value; // a window's name arrives as JSON

// Typed words older than this (ms) are no longer shown in a question.
const FRESH: u64 = 300_000;

// How often the person wants to be asked.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Review {
    Never,   // no questions
    Matters, // only when a mistake would cost something
    All,     // every step that is checked
}

// What the person did with mouse and keys, as counted at one moment.
#[derive(Clone, PartialEq, Debug)]
pub struct Hands {
    pub at: u64,                   // when, in ms
    pub clicks: Option<u64>,       // clicks so far, if counted
    pub strokes: Option<u64>,      // key presses so far, if counted
    pub mouse: Option<(f64, f64)>, // where a shared pointer was
}

// The words that were typed, and where.
struct Typed {
    app: String,   // which program
    window: Value, // which window
    text: String,  // the words
    at: u64,       // when, in ms
}

// What the Guard remembers during one request.
#[derive(Default)]
pub struct Guard {
    typed: Option<Typed>, // the last words typed
    typed_before: bool,   // something was typed already
}

impl Guard {
    // Must the person be asked? A numbered choice always gets the preview.
    pub fn asks(mode: Review, numbered: bool, kind: Option<&str>) -> bool {
        numbered
            || match mode {
                Review::Never => false,
                Review::Matters => kind.is_some(), // would pay, send, delete and so on
                Review::All => true,
            }
    }

    // Forget everything: a new request. Typed words never appear in another request's question.
    pub fn reset(&mut self) {
        *self = Guard::default();
    }

    // The work went on to another screen. The words are dropped, but that something was typed still counts.
    pub fn moved(&mut self) {
        self.typed = None;
    }

    // Remember what was typed. Typing twice leaves the words out: the last ones may be only part of the message.
    pub fn wrote(&mut self, text: &str, app: Option<&str>, window: Value, at: u64) {
        let again = self.typed_before; // was there an earlier one?
        self.typed_before = true;
        self.typed = match app {
            Some(app) if !again => Some(Typed { app: app.to_string(), window, text: text.to_string(), at }),
            _ => None, // no known program, or a second time
        };
    }

    // The words to show in a question, or "". "same_window" looks at the screen again, because the person may have moved on.
    pub fn written(&self, app: Option<&str>, now: u64, same_window: impl FnOnce(&Value) -> bool) -> &str {
        match &self.typed {
            Some(last) if app == Some(last.app.as_str()) && now.saturating_sub(last.at) < FRESH && !last.window.is_null() && same_window(&last.window) => &last.text,
            _ => "",
        }
    }
}

// Is the window with the keyboard on another screen? True only if none of it is on the shared one; None if unclear, then nothing may be sent.
// "known" is the window's place if the system says it, "frame" and "field" come from the focus reader, "any" is a last resort.
pub fn other_screen(known: Option<Rect>, frame: Option<Rect>, field: Option<Rect>, any: Option<Rect>) -> Option<bool> {
    if let Some(k) = known {
        if within(k) || overlap(Some(k), Some(EVERYTHING)).is_none() {
            return Some(!within(k)); // fully here, or fully away
        }
    }
    let window = known.or(frame).or(any)?; // no place at all: unclear
    let shown = overlap(Some(window), Some(EVERYTHING)); // the part on this screen
    if shown.is_none() && overlap(field, Some(EVERYTHING)).is_none() {
        return Some(true); // nothing of it is here
    }
    if field.and_then(|f| keys_at(f, window)).is_some_and(|keys| !within(keys)) {
        return None; // the typing box hangs off the screen
    }
    mostly(shown, window).then_some(false) // a little may be out of view
}

// While the person types elsewhere, a click is only allowed outside the window that has the keyboard.
pub fn outside_focus(frame: Option<Rect>, x: f64, y: f64) -> bool {
    frame.is_some_and(|f| !contains(f, x, y)) // unknown window: no
}

#[cfg(test)]
mod tests {
    use super::*; // everything above
    use serde_json::json; // makes a window name

    #[test]
    fn another_screen_and_outside_clicks() {
        let r = |x, y, w, h| Some(Rect { x, y, w, h });
        assert_eq!(other_screen(r(100.0, 100.0, 200.0, 200.0), None, None, None), Some(false)); // all here
        assert_eq!(other_screen(r(1200.0, 0.0, 200.0, 200.0), None, None, None), Some(true)); // all away
        assert_eq!(other_screen(None, None, None, None), None); // nothing known
        assert_eq!(other_screen(None, r(900.0, 0.0, 800.0, 500.0), None, None), None); // mostly away
        assert_eq!(other_screen(None, r(-10.0, 0.0, 500.0, 500.0), None, None), Some(false)); // a sliver out
        assert!(outside_focus(r(0.0, 0.0, 100.0, 100.0), 500.0, 500.0));
        assert!(!outside_focus(r(0.0, 0.0, 100.0, 100.0), 50.0, 50.0));
        assert!(!outside_focus(None, 500.0, 500.0));
    }

    #[test]
    fn asks_by_mode_and_always_for_a_number() {
        assert!(Guard::asks(Review::Never, true, None)); // a numbered choice
        assert!(!Guard::asks(Review::Never, false, Some("pay")));
        assert!(Guard::asks(Review::Matters, false, Some("send")));
        assert!(!Guard::asks(Review::Matters, false, None));
        assert!(Guard::asks(Review::All, false, None));
    }

    #[test]
    fn typed_words_show_only_in_the_same_place_and_once() {
        let mut guard = Guard::default();
        guard.wrote("hello", Some("chat.exe"), json!(7), 1000);
        assert_eq!(guard.written(Some("chat.exe"), 2000, |w| *w == json!(7)), "hello");
        assert_eq!(guard.written(Some("mail.exe"), 2000, |_| true), ""); // other program
        assert_eq!(guard.written(Some("chat.exe"), 2000, |_| false), ""); // other window
        assert_eq!(guard.written(Some("chat.exe"), 1000 + FRESH, |_| true), ""); // too old
        guard.wrote("more", Some("chat.exe"), json!(7), 3000);
        assert_eq!(guard.written(Some("chat.exe"), 3001, |_| true), ""); // typed twice
        guard.reset();
        guard.wrote("new", Some("chat.exe"), json!(7), 4000);
        assert_eq!(guard.written(Some("chat.exe"), 4001, |_| true), "new");
    }
}