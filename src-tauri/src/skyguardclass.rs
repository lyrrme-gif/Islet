// skyguardclass.rs: the safety check itself, a Rust translation of the Guard class in Opensky's app/controls/guard.js, MIT, licence notice in THIRD_PARTY.md.
// Ported so far: asks, wrote, written, moved, hands, focused, focusedIn, saw, and their part of reset. Nothing uses this file yet.
#![allow(dead_code)] // used once the engine calls the Guard

use crate::skyguard::{contains, keys_at, mostly, overlap, place, within, Focus, Rect, EVERYTHING, LATE}; // places on the screen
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
    newest: Option<u64>,  // the last picture taken, by its number
    newest_hands: Option<Hands>, // what the person had done just before it
    sights: Vec<(u64, Seen)>, // who had the keyboard at each of the last pictures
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

    // Call this with each picture as soon as it is taken for a request: a model can act on it seconds later.
    // "hands" is what the person had done just before. This waits for the answer, so the engine must call it off the main thread.
    pub fn saw(&mut self, frame: u64, hands: Option<Hands>, desk: &mut impl Desk) {
        self.newest = Some(frame);
        self.newest_hands = hands.clone();
        if self.sights.iter().any(|(f, _)| *f == frame) {
            return; // already looked
        }
        let before = hands.clone().unwrap_or_else(|| desk.hands());
        let Some(mut at) = focused_in(desk, &before) else { return }; // nothing known: keep nothing
        if let Some(hands) = hands {
            at.hands = hands; // count from the moment of the picture
        }
        self.sights.push((frame, at));
        if self.sights.len() > 3 {
            self.sights.remove(0); // only the last three pictures
        }
    }

    // Who had the keyboard when this picture was taken, if that is known.
    pub fn sight(&self, frame: u64) -> Option<&Seen> {
        self.sights.iter().find(|(f, _)| *f == frame).map(|(_, at)| at)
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

// What the desktop helper says has the keyboard. Places are still in screen dots.
#[derive(Clone, Default)]
pub struct Raw {
    pub window: Option<String>,        // the window's name tag
    pub source: Option<String>,        // or the screen-share's name tag
    pub bounds: Option<Rect>,          // the screen it measured on, if it says
    pub frame: Option<Rect>,           // the window's place
    pub field: Option<(String, Rect)>, // the box that takes the keys
}

// Who would get a key now, with what the person had done when it was asked.
#[derive(Clone, Debug)]
pub struct Seen {
    pub focus: Focus, // the window and box, in thousandths
    pub hands: Hands, // clicks and key presses at that moment
}

// Turn the helper's answer into thousandths. Only an opaque ID and a place, never a name or text. No screen size: no answer.
pub fn focused(raw: Option<Raw>, bounds: Option<Rect>, area: Option<Rect>, hands: Hands) -> Option<Seen> {
    let raw = raw?; // nobody has the keyboard
    let screen = raw.bounds.or(bounds).or(area)?; // the screen to measure against
    let focus = Focus {
        window: raw.window,
        source: raw.source,
        frame: raw.frame.map(|f| place(f, screen)),
        field: raw.field.map(|(id, f)| (id, place(f, screen))),
    };
    Some(Seen { focus, hands })
}

// Has the person clicked or typed since "before"? If nobody counts, assume yes.
fn touched(before: &Hands, now: &Hands) -> bool {
    let moved = |a: Option<u64>, b: Option<u64>| b.is_none() || a != b;
    moved(before.clicks, now.clicks) || moved(before.strokes, now.strokes)
}

// The system calls focused_in needs. The engine will supply the real ones; tests supply fake ones.
pub trait Desk {
    fn ask(&mut self) -> Option<Seen>;   // read the focus now
    fn warm(&mut self) -> Option<bool>;  // None: the reader was not starting. Some: it was, true once ready
    fn wait(&mut self, ms: u64);         // pause
    fn stopped(&self) -> bool;           // did the person press Stop?
    fn now(&self) -> u64;                // the time in ms
    fn hands(&mut self) -> Hands;        // the counts right now
}

// The same, for a picture that was just taken. "before" is what the person had done at that moment.
pub fn focused_in(desk: &mut impl Desk, before: &Hands) -> Option<Seen> {
    let asked = desk.now();
    let mut at = desk.ask();
    // Windows ends its reader on Stop, so a new one can still be starting.
    let starting = if at.is_none() { desk.warm() } else { None };
    if starting == Some(true) {
        at = desk.ask();
    }
    // A browser can name only its window the first time somebody asks.
    for _ in 0..2 {
        let Some(first) = at.as_mut() else { break };
        if first.focus.window.as_deref().unwrap_or("").is_empty() || first.focus.field.is_some() {
            break; // nothing to ask again about
        }
        desk.wait(80);
        if desk.stopped() {
            return None;
        }
        // Another window by then says nothing about this picture.
        if let Some(mut again) = desk.ask().filter(|a| a.focus.window == first.focus.window) {
            again.hands.clicks = first.hands.clicks; // what the person did since the first answer still counts
            again.hands.strokes = first.hands.strokes;
            *first = again;
        }
    }
    if desk.stopped() {
        return None;
    }
    let mut at = at?;
    if desk.now().saturating_sub(asked) <= LATE {
        return Some(at); // answered in time
    }
    // A late answer still counts if the person did nothing meanwhile.
    if touched(before, &desk.hands()) {
        if starting.is_some() {
            return None; // nor does anyone know which window it was
        }
        at.focus.field = None; // they may have chosen another box
    }
    Some(at)
}

#[cfg(test)]
mod tests {
    use super::*; // everything above
    use serde_json::json; // makes a window name

    // A fake desktop: it hands out prepared answers, and a wait moves its clock.
    struct Fake {
        answers: Vec<Option<Seen>>,
        warm: Option<bool>,
        time: u64,
        slow: u64,
        clicks: u64,
    }
    impl Desk for Fake {
        fn ask(&mut self) -> Option<Seen> {
            self.time += self.slow;
            if self.answers.is_empty() { None } else { self.answers.remove(0) }
        }
        fn warm(&mut self) -> Option<bool> { self.warm }
        fn wait(&mut self, ms: u64) { self.time += ms; }
        fn stopped(&self) -> bool { false }
        fn now(&self) -> u64 { self.time }
        fn hands(&mut self) -> Hands { hands(self.clicks) }
    }
    fn hands(clicks: u64) -> Hands {
        Hands { at: 0, clicks: Some(clicks), strokes: Some(0), mouse: None }
    }
    fn seen(window: &str, field: bool, clicks: u64) -> Option<Seen> {
        let screen = Rect { x: 0.0, y: 0.0, w: 2000.0, h: 1000.0 };
        let field = field.then(|| ("box".to_string(), screen));
        let raw = Raw { window: Some(window.into()), field, frame: Some(screen), ..Raw::default() };
        focused(Some(raw), Some(screen), None, hands(clicks))
    }
    fn fake(answers: Vec<Option<Seen>>, slow: u64, clicks: u64) -> Fake {
        Fake { answers, warm: None, time: 0, slow, clicks }
    }

    #[test]
    fn focus_is_asked_again_and_late_answers_are_checked() {
        assert_eq!(seen("a", true, 0).unwrap().focus.frame, Some(EVERYTHING)); // dots to thousandths
        assert!(focused(Some(Raw::default()), None, None, hands(0)).is_none()); // no screen size
        // The box shows up on the second ask; the first click count stays.
        let got = focused_in(&mut fake(vec![seen("a", false, 1), seen("a", true, 5)], 0, 1), &hands(1)).unwrap();
        assert!(got.focus.field.is_some() && got.hands.clicks == Some(1));
        // Another window in between is ignored.
        let got = focused_in(&mut fake(vec![seen("a", false, 0), seen("b", true, 0)], 0, 0), &hands(0)).unwrap();
        assert!(got.focus.field.is_none());
        // Late but untouched: kept. Late and clicked: the box is dropped.
        assert!(focused_in(&mut fake(vec![seen("a", true, 0)], 500, 0), &hands(0)).unwrap().focus.field.is_some());
        assert!(focused_in(&mut fake(vec![seen("a", true, 0)], 500, 1), &hands(0)).unwrap().focus.field.is_none());
        // Late, clicked, and the reader was still starting: nobody knows.
        let mut desk = Fake { warm: Some(true), ..fake(vec![None, seen("a", true, 0)], 500, 1) };
        assert!(focused_in(&mut desk, &hands(0)).is_none());
    }

    #[test]
    fn remembers_the_focus_of_the_last_three_pictures() {
        let mut guard = Guard::default();
        for frame in 1..=4 {
            guard.saw(frame, Some(hands(7)), &mut fake(vec![seen("a", true, 9)], 0, 9));
        }
        assert!(guard.sight(1).is_none()); // the oldest is gone
        assert_eq!(guard.sight(4).unwrap().hands.clicks, Some(7)); // counts from before the picture
        guard.saw(5, None, &mut fake(vec![None], 0, 0)); // no answer: nothing kept
        assert!(guard.sight(5).is_none() && guard.sight(2).is_some());
        assert_eq!((guard.newest, guard.newest_hands.is_none()), (Some(5), true));
        guard.reset();
        assert!(guard.sight(4).is_none());
    }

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