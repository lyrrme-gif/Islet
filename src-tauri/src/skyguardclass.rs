// skyguardclass.rs: the safety check itself, a Rust translation of the Guard class in Opensky's app/controls/guard.js, MIT, licence notice in THIRD_PARTY.md.
// Ported so far: asks, wrote, written, moved, hands, focused, focusedIn, saw, select, point, observe, take_frame, notice, late, may_send, not_again, doubtful, uncertain, under_bar, hover_frame, quiet_since, lively, watch_place, watch_click, still_same, painted, hover_same, look_again, ready, before, after, ask_again (lookAgain), stayed, idle, stays, same_control, recheck, came_forward, rest_hover, settle_after, arrival, takeover and verdict (the parts of after), and their part of reset. Nothing uses this file yet.
#![allow(dead_code)] // used once the engine calls the Guard

use crate::skypatch::{left_text, small_change, patch_matches, Click, Movement, Picture, Watch}; // comparing pictures of the screen
use crate::skyguard::{up_to_next_look, center_button, click_first, CHANGED, ELSEWHERE, NEARBY, UNCERTAIN, UNCERTAIN_CLICK, MOST_UNCLEAR, kind_of, elsewhere_now, expected_state, NEEDS_FOCUS, as_click, key_area, KeyArea, contains, keys, keys_at, mostly, needs_review, overlap, place, repeats, same_window, signature, still, within, tiny, Focus, Rect, EVERYTHING, LATE, STALE};
use crate::skyguard::Signature; // a step's fingerprint
use crate::skyplan::{mutates, reference_step, uses_reference}; // what kind of step it is
use crate::skymap::{find_label, hints, hit, point_target, pressable, Item}; // the controls on screen
use crate::skycost::{cost, needs_number}; // what a step could cost
use std::collections::HashMap; // short names for controls
use serde_json::Value; // a window's name arrives as JSON

// Said when a step has to wait for a fresh picture, or is one that already did nothing.
const WAITING: &str = "Paused - Waiting for a new screen.";
const NO_EFFECT: &str = "Paused - That action had no visible effect.";
pub(crate) const STOPPED: &str = "Stopped.";
const ONE_WINDOW: &str = "Paused - This step is not possible in One window only."; // only the chosen window may be used
const CANCELLED: &str = "Action cancelled";
const UNCONFIRMED: &str = "Paused - Could not confirm this button. No second click was sent.";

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

// The picture and controls a step is checked against.
pub struct Observation {
    pub frame: u64,     // the picture's number
    pub map: Vec<Item>, // the controls on it
    pub listed: bool,   // the controls were really read
    pub exact: bool,    // the person picked this exact control
    pub focus: Option<Seen>,  // who had the keyboard then
    pub hands: Option<Hands>, // what the person had done just before the picture
    pub app: Option<String>,  // the program in front
}

// One request's picture: the model's answer to it may be used once.
pub struct Capture {
    pub frame: u64,                  // the picture's number
    pub used: bool,                  // its answer was already carried out
    pub unsent: bool,                // a click before any other input may be asked for again
    pub refs: HashMap<String, Item>, // the short names the model was given
}

// The system calls about controls. The engine will supply the real ones.
pub trait Controls: Desk {
    fn pressed(&mut self, since: u64) -> bool;           // did they press a key since then?
    fn put_back(&mut self, mouse: (f64, f64)) -> bool;  // move a shared pointer back where it was
    fn in_front(&mut self) -> Option<String>;    // the name tag of the window in front
    fn lag(&self) -> u64;                        // how late a picture of the screen can be, in ms
    fn picture(&self, frame: u64) -> Option<&Picture>; // the dots of a picture, by its number
    fn bar_was(&mut self) -> Option<Rect>;       // where our own bar was until a moment ago, in thousandths
    fn untouched(&mut self, since: u64) -> bool; // did nobody click or type since then?
    fn matches(&mut self, item: &Item) -> bool;  // is it still the very same control?
    fn read(&mut self) -> Option<u64>;           // take a new picture
    fn list_named(&mut self) -> Vec<Item>;       // the controls, read for a name search
    fn list(&mut self, named: bool) -> Vec<Item>; // the controls on screen now
    fn close(&mut self);                         // stop the control reader
    fn front_app(&mut self) -> Option<String>;   // the program in front
    fn still_as_was(&mut self, item: &Item) -> bool; // does the app still show the checkbox unchanged?
    fn show_label(&mut self, text: &str, at: (i64, i64), dot: (i64, i64)); // draw a label on the screen
    fn window_now(&mut self) -> Option<Value>;   // read the controls, then name the window they are in
    fn approve(&mut self, question: &Question) -> Option<Allowed>; // show the Allow card; None means no
    fn bounds(&mut self) -> Option<Rect>;        // the shared screen, in dots
    fn list_at(&mut self, at: (i64, i64)) -> Vec<Item>; // the controls of the window at this dot, without raising it
    fn longest(&self) -> Option<f64>;            // the longest side of the real screen, if known
    // Did the content scroll the way asked? None: it changed a lot, but nobody can tell how far.
    fn scroll_changed(&mut self, before: u64, after: u64, dy: f64) -> Option<bool>;
    fn at_app(&mut self) -> Option<bool>;        // after "open": is the wanted app in front? None: nobody can tell
    // Press a control without the pointer. Just before sending, and while waiting for the app, call "check" and make sure
    // "watch" (if given) still holds. An Err means: stop waiting, close the reader and hand the error back.
    fn press(&mut self, item: &Item, watch: Option<&ClickWatch>, check: &mut dyn FnMut(bool) -> Result<(), &'static str>) -> Result<Press, &'static str>;
}

// What the control reader answered to a press.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Press {
    Done,    // pressed
    Changed, // the control went away; nothing was sent
    Unsent,  // nothing was sent
    Pointer, // this button can only be clicked with the pointer
    Unknown, // no answer: it may or may not have been pressed
}

// What bind() hands to the sender.
pub struct Bound {
    pub steps: Vec<Value>,    // the steps to send now
    pub note: Option<String>, // what to tell the model about steps left out
}

// How a step that passed every look goes on.
pub enum Outcome {
    Pressed(Hands), // the button was pressed; "Hands" are the counts just before
    Send(Ready),    // the pointer or keys still have to be sent
}

// What the sending part gets.
pub struct Ready {
    pub frame: u64,                // the picture to compare with
    pub target: Option<Item>,      // the control, if the step is on one
    pub exact: bool,               // the person chose or allowed exactly this one
    pub unique: bool,              // the only control with that name
    pub focus: Option<Seen>,       // a click on no known control: the window it must stay in
    pub watch: Option<ClickWatch>, // nothing may change while this is watched
    pub verify: bool,              // the watch, not "check", is the last check before sending
    pub unanswered: bool,          // the app has not said whether the control is still there
    pub place: Watched,            // what is known about a place that keeps moving
}

// What the Allow card is asked about.
pub struct Question<'a> {
    pub step: &'a Value,            // what would be done
    pub item: Option<&'a Item>,     // the control under it, if known
    pub kind: Option<&'static str>, // why it could cost something
    pub app: Option<String>,        // the program in front
    pub words: String,              // typed words to show, or ""
    pub strict: bool,               // the voice must say the number too
    pub frame: u64,                 // the picture to show
}

// What pressing Allow itself added to the person's counts.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Allowed {
    pub clicks: u64,  // clicks used to answer
    pub strokes: u64, // key presses used to answer
}

// What the look-again part needs once a step has passed the questions.
pub struct Passed {
    pub frame: u64,                 // the picture the step is compared with
    pub seen: Option<Seen>,         // who had the keyboard then (steps that type)
    pub kind: Option<&'static str>, // why it could cost something
    pub allowed: Option<Allowed>,   // the person said yes
}

// Is that still the window in question? With a control, the control must be the very same too.
fn in_window(desk: &mut impl Controls, window: &Value, item: Option<&Item>) -> bool {
    match item {
        _ if window.is_null() => false, // nobody knows the window
        Some(i) => window.as_str() == Some(i.window.as_str()) && desk.matches(i),
        None => desk.window_now().as_ref() == Some(window),
    }
}
// What a later picture shows about the last step.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Proof {
    Certain,   // the text or scroll is there for sure
    Elsewhere, // something changed, but somewhere else
    Here,      // something changed where expected
}

// A step that had no visible effect, kept so it is not tried again.
pub struct Stalled {
    pub attempt: Option<Signature>, // the step; none for typing
    pub point: Option<Signature>,   // the place clicked, for local steps
    pub action: String,             // click, type, scroll ...
    pub direction: i8,              // scroll direction: -1, 0, 1
}
// What the Guard remembers during one request.
#[derive(Default)]
pub struct Guard {
    typed: Option<Typed>, // the last words typed
    typed_before: bool,   // something was typed already
    newest: Option<u64>,  // the last picture taken, by its number
    newest_hands: Option<Hands>, // what the person had done just before it
    sights: Vec<(u64, Seen)>, // who had the keyboard at each of the last pictures
    observation: Option<Observation>, // the controls the next step is checked against
    awaited: Option<Box<dyn FnMut(u64, &mut dyn Controls) -> Option<Proof> + Send>>, // how to see in a later picture that the last step worked
    reason: Option<String>,        // why the last step counts as unconfirmed
    as_was: Option<Item>,          // the checkbox the app is asked about again
    retry: Option<Signature>,      // the step that did nothing
    stalled: Vec<Stalled>,         // every step that did nothing so far
    unclear: u32,                  // how many unclear results in a row
    lost: bool,                    // nobody can tell what happened any more
    unseen: bool,                  // no change was seen
    unverified: bool,              // the last step is not confirmed
    unverified_click: bool,        // and it was a click
    unmeasured: bool,              // the change could not be measured
    capture: Option<Capture>,      // the request being answered
    hovered: Option<(i64, i64, u64)>, // where the pointer was rested, and on which picture
    strayed: bool,                 // the person clicked or typed after our last input
    skipped: bool,                 // a step was left out, so look again first
    scoped: bool,                  // only one chosen window may be worked in
    cached: Option<(u64, u64)>,    // a picture just taken, and when
    attempt: Option<Signature>,    // the step being tried now
    retry_point: Option<Signature>, // the place of the last click that did nothing
    blocked: bool,                 // stopped for repeating itself
    unplaced: bool,                // the click that should have chosen where keys go was not sent
    answered: bool,                // the person allowed this step
    placed: Option<(i64, i64, u64)>, // our last click: where and when
    aimed: Option<Seen>,           // who had the keyboard at the last look
    redrawn: Option<Redrawn>,      // set when a step stopped on a changed picture
    unfinished: bool,              // keys that were meant to follow are still missing
    looks: u32,                    // how often in a row the model had to look again
    held: Option<String>,          // the kind of keys being held back
    numbered: bool,                // the control was chosen by its number: always ask
    goal: Option<Item>,            // the control the model chose by its short name, while that step runs
    background_window: Option<String>, // the one window behind that may be pressed in
    background_anchor: Option<(i64, i64)>, // a screen dot inside it, to read its controls again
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

    // The controls of the last look, so a caller can pick one.
    pub fn listed(&self) -> &[Item] {
        self.observation.as_ref().map(|o| o.map.as_slice()).unwrap_or(&[])
    }

    // Who had the keyboard when this picture was taken, if that is known.
    pub fn sight(&self, frame: u64) -> Option<&Seen> {
        self.sights.iter().find(|(f, _)| *f == frame).map(|(_, at)| at)
    }
    // Bind the question to the exact control shown, even if several have its name. Never swap in another one at that place.
    pub fn select(&mut self, item: &Item, desk: &mut impl Controls) -> Result<(), &'static str> {
        if !desk.matches(item) || desk.stopped() {
            return Err(STALE);
        }
        let frame = desk.read();
        let there = hit(std::slice::from_ref(item), item.x as f64, item.y as f64).is_some();
        match frame {
            Some(frame) if there && !desk.stopped() => {
                self.observation = Some(Observation { frame, map: vec![item.clone()], listed: true, exact: true, focus: None, hands: None, app: None });
                self.capture = None; // an older request no longer counts
                Ok(())
            }
            _ => Err(STALE),
        }
    }

    // The control just selected was chosen by its number: the next question must be asked.
    pub fn numbered(&mut self) {
        self.numbered = true; // used up by review()
    }

    // "Point to Save": put a label on the control. It only needs the place, never presses anything. False if unsure.
    pub fn point(text: &str, language: &str, desk: &mut impl Controls) -> bool {
        let Some(target) = point_target(text, language, 96) else { return false }; // not such a request
        let items = desk.list_named();
        let Some(item) = find_label(&items, &target) else { return false }; // none, or several
        if desk.stopped() || !desk.matches(item) || desk.stopped() {
            return false;
        }
        // Windows tests the middle pixel, so take it from screen dots before any rounding.
        let dot = |side: &str, size: &str| Some((item.control[side].as_f64()? + item.control[size].as_f64()? / 2.0).floor() as i64);
        let (Some(x), Some(y)) = (dot("x", "width"), dot("y", "height")) else { return false };
        desk.show_label(&target.label, (item.x, item.y), (x, y));
        true
    }

    // Start a read for a command. Returns the control list for the model, only if the person shares labels.
    // Call it off the main thread: it waits for the control reader. Nothing else can change the Guard meanwhile.
    pub fn observe(&mut self, frame: Option<u64>, share: bool, named: bool, desk: &mut impl Controls) -> String {
        self.capture = None;
        self.numbered = false; // a new look forgets an unused number
        let Some(frame) = frame else {
            self.observation = None; // no picture: nothing to check against
            desk.close();
            return String::new();
        };
        self.hovered = None;
        // The AI sees what became of its last steps, so it can tell how it went.
        if self.newest == Some(frame) {
            (self.strayed, self.skipped) = (false, false);
            // It still has to hear about a step that changed nothing.
            if self.lost {
                self.lost = false;
                self.unverified = self.unseen;
                self.unverified_click &= self.unseen;
            }
            let asked = self.as_was.is_none();
            self.notice(frame, asked, desk);
        }
        let observation = Observation {
            frame,
            map: desk.list(named), // read now, so it matches the picture
            listed: true,
            exact: false,
            focus: self.sight(frame).cloned(),
            hands: if self.newest == Some(frame) { self.newest_hands.clone() } else { None },
            app: desk.front_app(),
        };
        let mut capture = Capture { frame, used: false, unsent: false, refs: HashMap::new() };
        let list = if share { hints(&observation.map, &mut capture.refs, self.scoped) } else { String::new() };
        self.observation = Some(observation);
        self.capture = Some(capture);
        list
    }

    // Ties a model's answer to the picture it was given. The answer is used once.
    // A short name becomes one click on exactly that control, remembered as the "goal" until end_goal().
    pub fn bind(&mut self, frame: u64, steps: &Value, has_region: bool, desk: &mut impl Controls) -> Result<Bound, &'static str> {
        let current = self.observation.as_ref().map(|o| o.frame); // the picture steps are checked against
        let capture = self.capture.as_mut().filter(|c| c.frame == frame && !c.used && current == Some(frame)).ok_or(STALE)?; // same picture, not used yet
        capture.used = true; // one answer per picture
        let mut refs = std::mem::take(&mut capture.refs); // all the names die now
        let Some(request) = reference_step(steps).map_err(|_| STALE)? else { // an ordinary plan
            let (now, note) = up_to_next_look(steps.as_array().map_or(&[][..], Vec::as_slice)); // only up to the next picture
            return Ok(Bound { steps: now.to_vec(), note }); // send these
        };
        if has_region { // a close-up cannot be combined with a name
            return Err(STALE);
        }
        let item = refs.remove(request["ref"].as_str().unwrap_or("")).ok_or(STALE)?; // the named control
        if !desk.matches(&item) { // it moved, changed or went away
            return Err(STALE);
        }
        let (x, y) = crate::skymap::center(&item); // its middle
        let step = serde_json::json!({ "action": "click", "effect": request["effect"], "x": x, "y": y }); // then the usual checks
        self.goal = Some(item); // before() must find this very control
        Ok(Bound { steps: vec![step], note: None }) // one click
    }

    // Call when the steps from bind() are over, however they ended.
    pub fn end_goal(&mut self) {
        self.goal = None; // the next step may be anything
    }

    // The person types in another window: the only safe click is a direct press on a visible button outside it.
    // Never retarget a known control.
    fn background_button(&mut self, step: &Value, item: Option<Item>, desk: &mut impl Controls) -> Result<Item, &'static str> {
        let (Some(x), Some(y)) = (step["x"].as_f64(), step["y"].as_f64()) else { return Err(STALE) }; // needs a place
        if self.observation.is_none() || step["action"] != "click" { // only a plain click on what was seen
            return Err(STALE);
        }
        let frame = desk.ask().and_then(|seen| seen.focus.frame); // the window they are typing in
        if desk.stopped() { // Stop was pressed
            return Err(STOPPED);
        }
        // Unknown, or the click would land inside their window.
        if frame.is_none_or(|f| x >= f.x && x < f.x + f.w && y >= f.y && y < f.y + f.h) {
            return Err(STALE);
        }
        let mut item = item; // the control from the picture, if any
        if item.is_none() && self.background_window.is_none() { // look into the window behind, once
            let bounds = desk.bounds().ok_or(STALE)?; // where the screen is
            let at = ((bounds.x + x * bounds.w / 1000.0).floor() as i64, (bounds.y + y * bounds.h / 1000.0).floor() as i64); // the dot clicked
            let mut list = desk.list_at(at); // its controls
            if desk.stopped() { // Stop was pressed
                return Err(STOPPED);
            }
            list.iter_mut().for_each(|control| control.at = Some(at)); // remember they are behind
            item = hit(&list, x, y).cloned(); // the one under the click
        }
        let mut item = item.filter(|i| center_button(step, pressable(i), i.x as f64, i.y as f64)).ok_or(NEEDS_FOCUS)?; // only a button, in its middle
        if *self.background_window.get_or_insert_with(|| item.window.clone()) != item.window { // one window only
            return Err(STALE);
        }
        let dot = |side: &str, size: &str| (item.control[side].as_f64().unwrap_or(0.0) + item.control[size].as_f64().unwrap_or(0.0) / 2.0).floor() as i64; // its middle, in dots
        let middle = (dot("x", "width"), dot("y", "height")); // where to find it again
        self.background_anchor = Some(*item.at.get_or_insert(middle)); // keep an earlier dot
        Ok(item)
    }

    // The real label behind a short name, for the test log. Looking does not use the name up.
    pub fn label_of(&self, reference: &str) -> Option<String> {
        Some(self.capture.as_ref()?.refs.get(reference)?.name.clone()) // None = no such name now
    }

    // The model chose a control by its short name: one click in its middle. None = nothing may be sent.
    // The names work once, and only while the control is still the very same one.
    pub fn chosen(&mut self, reference: &str, effect: &Value, desk: &mut impl Controls) -> Option<Value> {
        let capture = self.capture.as_mut().filter(|c| !c.used)?; // a fresh picture, not used yet
        capture.used = true; // one choice per picture
        let item = std::mem::take(&mut capture.refs).remove(reference)?; // all the other names die too
        if !desk.matches(&item) {
            return None; // it moved, changed or went away
        }
        let (x, y) = crate::skymap::center(&item);
        Some(serde_json::json!({ "action": "click", "effect": effect, "x": x, "y": y })) // then the usual checks
    }

    // Hand over the picture taken a moment ago, once, and only while it is fresh (under 180 ms).
    pub fn take_frame(&mut self, now: u64) -> Option<u64> {
        let (frame, at) = self.cached.take()?;
        (now.saturating_sub(at) < 180).then_some(frame)
    }

    // An app can react after the time it was given. Its result still counts then.
    // "asked" is false while the app itself says it did not work.
    pub fn notice(&mut self, frame: u64, asked: bool, desk: &mut impl Controls) {
        if !asked || self.lost {
            return;
        }
        let Some(seen) = self.awaited.as_mut().and_then(|look| look(frame, desk)) else { return };
        if seen == Proof::Elsewhere && self.unverified {
            return; // a change somewhere else proves nothing
        }
        (self.awaited, self.reason, self.as_was) = (None, None, None);
        (self.unverified, self.unverified_click, self.unseen, self.unmeasured) = (false, false, false, false);
        // Only text or a scroll that is there for sure lets the AI do the same again.
        if seen == Proof::Certain {
            self.retry = None;
            self.stalled.clear();
            self.unclear = 0;
        }
    }

    // The AI can finish before an app reacts. Give it one more second before saying that nobody can tell.
    // This sends nothing. It waits, so call it off the main thread.
    pub fn late(&mut self, desk: &mut impl Controls) {
        let until = desk.now() + 1000;
        let mut last = false; // did the picture before show it too?
        while self.uncertain() {
            let frame = desk.read();
            if desk.stopped() {
                return;
            }
            let mut seen = frame.and_then(|f| self.awaited.as_mut().and_then(|look| look(f, desk)));
            // The app's own answer beats the picture.
            if let Some(item) = self.as_was.clone().filter(|_| seen.is_some()) {
                if desk.still_as_was(&item) {
                    seen = None;
                }
                if desk.stopped() {
                    return;
                }
            }
            // A bar can still be fading out of one picture, so wait for two. A sure result counts at once.
            if let Some(frame) = frame {
                if seen == Some(Proof::Certain) || (seen.is_some() && last) {
                    self.notice(frame, true, desk);
                }
            }
            last = seen.is_some();
            if desk.now() >= until + if last { 200 } else { 0 } {
                return;
            }
            if self.uncertain() {
                desk.wait(if last { 120 } else { 200 });
            }
        }
    }

    // First check before any step: refuse what cannot be sent without a fresh look. Reads nothing.
    pub fn may_send(&mut self, step: &Value) -> Result<(), &'static str> {
        self.cached = None;
        self.redrawn = None; // left over from an earlier step
        if uses_reference(step) {
            return Err(STALE); // a short name must be turned into a real control first
        }
        if (self.skipped || (self.unverified && !self.observation.as_ref().is_some_and(|o| o.listed))) && mutates(step) {
            return Err(WAITING);
        }
        // The person clicked after our last input, and nobody has looked where the keys would go now.
        if self.strayed && keys(step) {
            return Err(WAITING);
        }
        self.answered = false;
        if self.unplaced && keys(step) && needs_review(step) {
            self.redrawn = Some(Redrawn { area: None, lively: false, pressed: false }); // a fresh look can fix this
            return Err(STALE);
        }
        Ok(())
    }

    // Never send again what already did nothing. "item" is the control under the click, if there is one.
    pub fn not_again(&mut self, step: &Value, item: Option<&Item>) -> Result<(), &'static str> {
        if !mutates(step) {
            return Ok(()); // moving or waiting can repeat
        }
        let window = item.map(|i| Value::from(i.window.clone()));
        let control = item.zip(window.as_ref()).map(|(i, w)| (w, &i.control["id"]));
        let attempt = signature(step, control);
        let place = signature(step, None);
        self.attempt = Some(attempt.clone());
        // A redraw can also replace the control at the same point.
        if self.retry_point.is_some() && (repeats(&attempt, self.retry.as_ref()) || repeats(&place, self.retry_point.as_ref())) {
            return Err(STALE);
        }
        // Another scroll amount, or two buttons in turn, must not replay an unconfirmed input.
        let action = step["action"].as_str().unwrap_or("");
        let dy = step["dy"].as_f64().unwrap_or(0.0);
        let direction = if dy > 0.0 { 1 } else if dy < 0.0 { -1 } else { 0 };
        let stalled = self.stalled.iter().any(|s| {
            (s.action == "type" && action == "type")
                || (s.action == "scroll" && action == "scroll" && s.direction == direction)
                || s.attempt.as_ref().is_some_and(|a| repeats(&attempt, Some(a)))
                || s.point.as_ref().is_some_and(|p| repeats(&place, Some(p)))
        });
        if repeats(&attempt, self.retry.as_ref()) || stalled || self.stalled.len() >= 3 {
            self.blocked = true;
            return Err(NO_EFFECT);
        }
        Ok(())
    }

    // Ask the person if this step needs it, then make sure nothing moved while they answered.
    // Ok(None): nothing more to look at. "hover" is the picture with the pointer already resting there.
    // "check" fails once the step is out of date; "recheck" is a condition a saved workflow waits for.
    #[allow(clippy::too_many_arguments)]
    pub fn review(
        &mut self,
        step: &Value,
        item: Option<&Item>,
        mode: Review,
        require: bool,
        background: bool,
        hover: Option<u64>,
        check: &mut dyn FnMut(bool) -> Result<(), &'static str>,
        recheck: Option<&mut dyn FnMut() -> Result<(), &'static str>>,
        desk: &mut impl Controls,
    ) -> Result<Option<Passed>, &'static str> {
        let click = step["action"].as_str().is_some_and(|a| a.contains("click"));
        let review = needs_review(step);
        if !click && !review {
            // Even a scroll can follow a condition that changed meanwhile.
            if let Some(again) = recheck {
                again()?;
            }
            return if desk.stopped() { Err(STOPPED) } else { Ok(None) };
        }
        check(false)?;
        let observed = self.observation.as_ref().map(|o| (o.frame, o.focus.clone()));
        let frame = hover.filter(|_| click).or(observed.as_ref().map(|o| o.0)).or_else(|| desk.read());
        if desk.stopped() {
            return Err(STOPPED);
        }
        let Some(frame) = frame else { return Err(STALE) };
        // For keys, remember who had the keyboard when the picture was taken.
        let seen = match (keys(step), &observed) {
            (false, _) => None,
            (true, Some((_, focus))) => focus.clone(),
            (true, None) => {
                let before = desk.hands();
                focused_in(desk, &before)
            }
        };
        if desk.stopped() {
            return Err(STOPPED);
        }
        if observed.is_none() {
            self.observation = Some(Observation { frame, map: Vec::new(), listed: false, exact: false, focus: seen.clone(), hands: None, app: None });
        }
        // A saved sequence can outlive the choice to be asked less, so sensitive steps are always checked.
        let app = if review && !background { desk.front_app() } else { None };
        let around: Vec<&str> = match (item, &self.observation) {
            (Some(i), Some(o)) => o.map.iter().filter(|other| (other.y - i.y).abs() < 300).map(|other| other.name.as_str()).collect(),
            _ => Vec::new(),
        };
        let kind = if review { cost(step, item.map(|i| (i.role.as_str(), i.name.as_str())), &around, app.as_deref()) } else { None };
        let numbered = std::mem::take(&mut self.numbered); // one question per chosen number
        let mut allowed = None;
        if review && (require || Self::asks(mode, numbered, kind)) {
            let typed = self.typed.as_ref().map(|t| t.window.clone());
            let now = desk.now();
            let words = self.written(app.as_deref(), now, |window| in_window(desk, window, item)).to_string();
            if desk.stopped() {
                return Err(STOPPED);
            }
            let strict = kind.is_some_and(|k| needs_number(step, k));
            let question = Question { step, item, kind, app: app.clone(), words, strict, frame };
            allowed = desk.approve(&question);
            if allowed.is_none() {
                return Err(CANCELLED);
            }
            self.answered = true;
            if desk.stopped() {
                return Err(STOPPED);
            }
            desk.wait(85); // let the card leave the screen
            if desk.stopped() {
                return Err(STOPPED);
            }
            check(true)?;
            // The question was about this app. Never answer it in another one.
            if app.is_some() && desk.front_app() != app {
                return Err(STALE);
            }
            // It also quoted words from one window, so the key must go to that one.
            if !question.words.is_empty() && !typed.is_some_and(|w| in_window(desk, &w, item)) {
                return Err(STALE);
            }
            if desk.stopped() {
                return Err(STOPPED);
            }
        }
        Ok(Some(Passed { frame, seen, kind, allowed }))
    }

    // Should the person be asked whether the last step worked? The AI saw what a scroll changed, so its answer can stand.
    pub fn doubtful(&self) -> bool {
        let unclear = self.unmeasured && !self.lost;
        (self.unverified && !unclear) || self.unverified_click
    }

    // Is nothing showing yet for the last step?
    pub fn uncertain(&self) -> bool {
        self.awaited.is_some() && !self.lost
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

    // The picture taken while the pointer rested on this spot, if there is one. It already shows the hover look.
    pub fn hover_frame(&self, step: &Value) -> Option<u64> {
        let (x, y) = (step["x"].as_f64()?, step["y"].as_f64()?);
        let (at_x, at_y, frame) = self.hovered?;
        ((at_x as f64 - x).abs() < 5.0 && (at_y as f64 - y).abs() < 5.0).then_some(frame)
    }

    // Start watching before a click. None where the system cannot tell which window or count the input.
    pub fn watch_click(&self, desk: &mut impl Controls) -> Option<ClickWatch> {
        let window = desk.in_front()?;
        let hands = desk.hands();
        let picture = self.observation.as_ref().map(|o| o.frame);
        Some(ClickWatch { window, clicks: hands.clicks?, strokes: hands.strokes?, picture })
    }

    // Fails once anything changed since the watch began.
    pub fn still_same(&self, watch: &ClickWatch, check: &mut dyn FnMut(bool) -> Result<(), &'static str>, desk: &mut impl Controls) -> Result<(), &'static str> {
        if desk.stopped() {
            return Err(STOPPED);
        }
        check(false)?;
        if desk.stopped() {
            return Err(STOPPED);
        }
        let front = desk.in_front();
        let hands = desk.hands();
        let same = self.observation.as_ref().map(|o| o.frame) == watch.picture
            && front.as_ref() == Some(&watch.window)
            && hands.clicks == Some(watch.clicks)
            && hands.strokes == Some(watch.strokes);
        if same { Ok(()) } else { Err(STALE) }
    }

    // An icon can redraw for a moment while a request is pending. One extra look for each step ("tried" remembers it),
    // against the same old picture. True: it looks as it did.
    #[allow(clippy::too_many_arguments)]
    pub fn painted(
        &self,
        watch: Option<&ClickWatch>,
        tried: &mut bool,
        target: &Item,
        old: u64,
        step: &Value,
        check: &mut dyn FnMut(bool) -> Result<(), &'static str>,
        desk: &mut impl Controls,
    ) -> Result<bool, &'static str> {
        let Some(watch) = watch.filter(|_| !*tried) else { return Ok(false) };
        *tried = true;
        self.still_same(watch, check, desk)?;
        let pause = 100 + desk.lag();
        desk.wait(pause);
        self.still_same(watch, check, desk)?;
        if !desk.matches(target) {
            return Err(STALE);
        }
        self.still_same(watch, check, desk)?;
        let now = desk.read();
        self.still_same(watch, check, desk)?;
        // A click is compared around the pointer, anything else over the whole picture.
        let click = click_of(step);
        Ok(match (desk.picture(old), now.and_then(|now| desk.picture(now))) {
            (Some(before), Some(after)) => patch_matches(before, after, click, None, None),
            _ => false,
        })
    }

    // Moving the pointer only: does what is under it still look the same? None: this is not such a step.
    pub fn hover_same(&self, step: &Value, desk: &mut impl Controls) -> Result<Option<bool>, &'static str> {
        let Some(old) = self.observation.as_ref().map(|o| o.frame) else { return Ok(None) };
        if step["action"] != "move" || step["x"].is_null() {
            return Ok(None);
        }
        let now = desk.read();
        if desk.stopped() {
            return Err(STOPPED);
        }
        Ok(Some(match (desk.picture(old), now.and_then(|now| desk.picture(now))) {
            (Some(a), Some(b)) => patch_matches(a, b, click_of(&as_click(step)), None, None),
            _ => false,
        }))
    }

    // The target must still look as it did when the step was proposed (and allowed). This also protects unlabelled
    // controls. Our bar or the question can still be in the first picture, so it looks again for a moment.
    // A change that stays stops the step.
    pub fn look_again(
        &mut self,
        step: &Value,
        item: Option<&Item>,
        passed: &Passed,
        background: bool,
        check: &mut dyn FnMut(bool) -> Result<(), &'static str>,
        desk: &mut impl Controls,
    ) -> Result<Settled, &'static str> {
        let allowed = passed.allowed.is_some();
        let click = step["action"].as_str().is_some_and(|a| a.contains("click"));
        let mut place = Watched {
            ordinary: passed.kind.is_none(),
            background,
            control: item.map(|i| Rect { x: i.left, y: i.top, w: i.w, h: i.h }),
            ..Default::default()
        };
        // A plain click with no question is also watched for new clicks and keys.
        let watch = if !allowed && !background && item.is_some() && step["action"] == "click" { self.watch_click(desk) } else { None };
        let mut tried = false; // the one extra look
        // Where a shared pointer was, if they may have moved it to reach Allow.
        let mut home = if click && self.hover_frame(step).is_none() { self.observation.as_ref().and_then(|o| o.hands.as_ref()?.mouse) } else { None };
        let (mut quiet, mut late, mut waited) = (None, 0, false);
        let mut looks = if allowed { 4 } else { 1 };
        self.redrawn = None;
        loop {
            let now = desk.read();
            if desk.stopped() {
                return Err(STOPPED);
            }
            let mut area = None;
            if let Some(seen) = &passed.seen {
                let mut at = desk.ask();
                // A busy app can fail to answer for a moment. Only reading.
                for _ in 0..2 {
                    if at.is_some() {
                        break;
                    }
                    desk.wait(50);
                    if desk.stopped() {
                        return Err(STOPPED);
                    }
                    at = desk.ask();
                }
                // Did the person click or type, beyond what answering took? Where nobody counts, they may have.
                let did = |now: Option<u64>, before: Option<u64>, answering: u64| match (now, before) {
                    (Some(now), Some(before)) => now.saturating_sub(before) > answering,
                    _ => true,
                };
                let used = passed.allowed.as_ref().map_or((0, 0), |a| (a.clicks, a.strokes));
                let touched = did(at.as_ref().and_then(|a| a.hands.clicks), seen.hands.clicks, used.0)
                    || did(at.as_ref().and_then(|a| a.hands.strokes), seen.hands.strokes, used.1);
                let mut to = key_area(Some(&seen.focus), at.as_ref().map(|a| &a.focus), touched);
                if to == KeyArea::Elsewhere {
                    return Err(STALE);
                }
                // They may have gone on to another box that looks the same.
                let unnamed = seen.focus.field.is_none() || at.as_ref().is_none_or(|a| a.focus.field.is_none());
                if let Some((_, _, when)) = self.placed {
                    if !allowed && unnamed && desk.pressed(when) {
                        self.redrawn = Some(Redrawn { area: Some(to), lively: true, pressed: true });
                        return Err(STALE);
                    }
                }
                if desk.stopped() {
                    return Err(STOPPED);
                }
                // No counts, but the system can tell that nobody did anything: then the box itself is enough.
                let uncounted = at.as_ref().is_some_and(|a| a.hands.clicks.is_none());
                if !matches!(to, KeyArea::Field(_)) && uncounted && seen.focus.field.is_some() && quiet != Some(false)
                    && !self.looks_same(passed.frame, now, step, Some(&to), desk)
                {
                    quiet = quiet_since(seen.hands.at, desk)?;
                    if quiet.is_none() && late < 3 {
                        late += 1;
                        check(false)?;
                        continue;
                    }
                    if quiet == Some(true) {
                        to = key_area(Some(&seen.focus), at.as_ref().map(|a| &a.focus), false);
                    }
                }
                self.aimed = at;
                area = Some(to);
            }
            if self.looks_same(passed.frame, now, step, area.as_ref(), desk) {
                break;
            }
            if let Some(now) = now {
                match lively(&place, step, item, passed.frame, now, area.as_ref(), desk)? {
                    Some(true) => break,
                    None => looks = 1, // looking again cannot help
                    Some(false) => {}
                }
            }
            // A shared pointer can sit beside the button with something lit under it.
            if let Some(mouse) = home.take() {
                if desk.put_back(mouse) {
                    looks = 4;
                }
            }
            let rect = rect_of(area.as_ref());
            if looks == 1 && !waited && under_bar(step, rect, desk) {
                waited = true;
                looks = 4;
            }
            looks -= 1;
            if looks == 0 {
                if let Some(target) = item {
                    if self.painted(watch.as_ref(), &mut tried, target, passed.frame, step, check, desk)? {
                        break;
                    }
                }
                if !watch_place(&mut place, step, area.as_ref(), self.placed, check, desk)? {
                    self.redrawn = Some(Redrawn { area, lively: place.movement.is_some(), pressed: false });
                    return Err(STALE);
                }
                // It never stands still. Something can pass right over it, so look a few times again.
                looks = 4;
                continue;
            }
            desk.wait(100);
            if desk.stopped() {
                return Err(STOPPED);
            }
            check(false)?;
        }
        Ok(Settled { watch, tried, place })
    }

    // The last part before sending: one more check, then a button in the middle of a click is pressed directly.
    // Numbered choices are not ported yet, so their extra check on the pointer is left out.
    #[allow(clippy::too_many_arguments)]
    pub fn ready(
        &mut self,
        step: &Value,
        item: Option<&Item>,
        passed: &Passed,
        settled: Settled,
        background: bool,
        check: &mut dyn FnMut(bool) -> Result<(), &'static str>,
        recheck: Option<&mut dyn FnMut() -> Result<(), &'static str>>,
        desk: &mut impl Controls,
    ) -> Result<Outcome, &'static str> {
        // A condition a saved workflow waits for.
        if let Some(again) = recheck {
            again()?;
            if desk.stopped() {
                return Err(STOPPED);
            }
        }
        // Bringing a window forward can move the focus, so check once more.
        let Settled { watch, tried, place } = settled;
        match watch.as_ref().filter(|_| tried) {
            Some(w) => self.still_same(w, check, desk)?,
            None => check(false)?,
        }
        let exact = self.goal.is_some() || passed.allowed.is_some() || background || self.observation.as_ref().is_some_and(|o| o.exact);
        let click = step["action"].as_str().is_some_and(|a| a.contains("click"));
        let mut ready = Ready {
            frame: passed.frame,
            target: item.cloned(),
            exact,
            unique: item.is_some_and(|i| i.unique),
            focus: None,
            watch: None,
            verify: tried,
            unanswered: false,
            place,
        };
        let Some(item) = item.filter(|i| center_button(step, pressable(i), i.x as f64, i.y as f64)) else {
            // Another window can have the very same dots, so a click on no known control stays bound to the first one.
            ready.focus = self.observation.as_ref().filter(|_| click && item.is_none()).and_then(|o| o.focus.clone());
            ready.watch = watch; // recheck may still use it for its extra look
            return Ok(Outcome::Send(ready));
        };
        let hands = desk.hands();
        let last = watch.as_ref().filter(|_| tried);
        let mut answer = desk.press(item, last, check)?;
        if answer == Press::Changed {
            if let Some(again) = self.same_control(step, item, exact, desk)? {
                answer = desk.press(&again, last, check)?;
                ready.target = Some(again);
            }
        }
        if desk.stopped() {
            return Err(STOPPED);
        }
        if self.goal.is_some() && matches!(answer, Press::Unsent | Press::Pointer) { // a chosen control is pressed directly or not at all
            return Err(STALE);
        }
        match answer {
            Press::Done => Ok(Outcome::Pressed(hands)),
            // It went away before anything was sent.
            Press::Changed => {
                if !background {
                    self.redrawn = Some(Redrawn { area: None, lively: false, pressed: false });
                }
                Err(STALE)
            }
            // A window in the background never gets the real pointer.
            Press::Unsent | Press::Pointer if background => Err(NEEDS_FOCUS),
            // No direct press for this button: the pointer goes, with the same button required to the end.
            Press::Pointer => {
                ready.watch = Some(watch.or_else(|| self.watch_click(desk)).ok_or(STALE)?);
                ready.verify = true;
                Ok(Outcome::Send(ready))
            }
            Press::Unsent if tried => Err(STALE),
            Press::Unsent => {
                ready.watch = watch; // recheck may still use it for its extra look
                ready.unanswered = true;
                Ok(Outcome::Send(ready))
            }
            // Never a second click.
            Press::Unknown => Err(UNCONFIRMED),
        }
    }

    // A page can put the same button there anew, such as after a reload. It must be in the same window and place with the
    // same name and state, the only one, and it and its whole row must look the same.
    fn same_control(&mut self, step: &Value, target: &Item, exact: bool, desk: &mut impl Controls) -> Result<Option<Item>, &'static str> {
        let Some(old) = self.observation.as_ref().map(|o| o.frame) else { return Ok(None) };
        if exact || !target.unique {
            return Ok(None);
        }
        let (Some(x), Some(y)) = (step["x"].as_f64(), step["y"].as_f64()) else { return Ok(None) };
        let list = desk.list(false);
        if desk.stopped() {
            return Err(STOPPED);
        }
        // The same record apart from the number the reader gave it.
        let plain = |control: &Value| {
            let mut control = control.clone();
            if let Some(fields) = control.as_object_mut() {
                fields.remove("id");
            }
            control
        };
        let Some(again) = hit(&list, x, y).filter(|a| a.unique && a.window == target.window && plain(&a.control) == plain(&target.control)) else { return Ok(None) };
        let now = desk.read();
        if desk.stopped() {
            return Err(STOPPED);
        }
        let row = Rect { x: 0.0, y: again.top, w: 1000.0, h: again.h };
        let same = match (desk.picture(old), now.and_then(|now| desk.picture(now))) {
            (Some(a), Some(b)) => [None, Some(row)].into_iter().all(|area| patch_matches(a, b, click_of(step), area, None)),
            _ => false,
        };
        if !same {
            return Ok(None);
        }
        let window = Value::from(again.window.clone());
        self.attempt = Some(signature(step, Some((&window, &again.control["id"]))));
        Ok(Some(again.clone()))
    }

    // The last look before the pointer or keys go out. It can find the same button put there anew (ready.target changes).
    // "area" is the part of the picture to compare, if not the usual one.
    pub fn recheck(
        &mut self,
        ready: &mut Ready,
        step: &Value,
        area: Option<&KeyArea>,
        check: &mut dyn FnMut(bool) -> Result<(), &'static str>,
        desk: &mut impl Controls,
    ) -> Result<(), &'static str> {
        self.last_check(ready, check, desk)?;
        let mut target = ready.target.clone();
        // True: the app has not answered, so only the picture and the window can tell.
        let late = target.is_some() && ready.unanswered;
        let mut same = !late && target.as_ref().is_some_and(|t| desk.matches(t));
        if desk.stopped() {
            return Err(STOPPED);
        }
        if let Some(old) = target.clone().filter(|_| !late && !same) {
            // The button may have been put there anew: find it once.
            if let Some(again) = self.same_control(step, &old, ready.exact, desk)? {
                same = desk.matches(&again);
                ready.target = Some(again.clone());
                target = Some(again);
            }
            if desk.stopped() {
                return Err(STOPPED);
            }
            if !same {
                if !ready.exact {
                    self.redrawn = Some(Redrawn { area: None, lively: false, pressed: false });
                }
                return Err(STALE);
            }
        }
        if let Some(target) = target.as_ref().filter(|_| late) {
            // Dots can't tell whether a checkbox changed, or confirm a control after a redraw.
            if ready.verify || target.control["state"].is_boolean() {
                return Err(STALE);
            }
            // A slow computer: the button's window must still have the keyboard.
            let at = desk.ask();
            if desk.stopped() {
                return Err(STOPPED);
            }
            if at.and_then(|a| a.focus.window).as_deref() != Some(target.window.as_str()) {
                return Err(STALE);
            }
        }
        let now = desk.read();
        if desk.stopped() {
            return Err(STOPPED);
        }
        if !self.looks_same(ready.frame, now, step, area, desk) {
            let busy = match now {
                Some(now) => lively(&ready.place, step, target.as_ref(), ready.frame, now, None, desk)? == Some(true),
                None => false,
            };
            if !busy {
                if late {
                    return Err(STALE);
                }
                // One extra look for an icon that redraws for a moment.
                let redraw = match target.as_ref() {
                    Some(t) => self.painted(ready.watch.as_ref(), &mut ready.verify, t, ready.frame, step, check, desk)?,
                    None => false,
                };
                if !redraw {
                    self.wait_it_out(ready, step, target.as_ref(), check, desk)?;
                }
            }
        }
        // A click on no known control must still be in the window it was aimed at.
        if let Some(before) = &ready.focus {
            let current = desk.ask();
            if desk.stopped() {
                return Err(STOPPED);
            }
            let stayed = current.is_some_and(|c| {
                let framed = c.focus.frame.is_some() || before.focus.frame.is_some();
                same_window(&c.focus, &before.focus) && (!framed || still(c.focus.frame, before.focus.frame))
            });
            if !stayed {
                return Err(STALE);
            }
        }
        self.last_check(ready, check, desk)
    }

    // Once the watch is the last check (verify), run it.
    fn last_check(&self, ready: &Ready, check: &mut dyn FnMut(bool) -> Result<(), &'static str>, desk: &mut impl Controls) -> Result<(), &'static str> {
        match ready.watch.as_ref().filter(|_| ready.verify) {
            Some(watch) => self.still_same(watch, check, desk),
            None => Ok(()),
        }
    }

    // The place looks different. If it never stands still, look a few more times; otherwise the step stops.
    fn wait_it_out(
        &mut self,
        ready: &mut Ready,
        step: &Value,
        target: Option<&Item>,
        check: &mut dyn FnMut(bool) -> Result<(), &'static str>,
        desk: &mut impl Controls,
    ) -> Result<(), &'static str> {
        watch_place(&mut ready.place, step, None, self.placed, check, desk)?;
        let mut fine = Some(false);
        for i in 0..4 {
            if ready.place.movement.is_none() {
                break;
            }
            if i > 0 {
                desk.wait(100);
            }
            if desk.stopped() {
                return Err(STOPPED);
            }
            match ready.watch.as_ref().filter(|_| ready.verify) {
                Some(watch) => self.still_same(watch, check, desk)?,
                None => check(false)?,
            }
            let again = desk.read();
            if desk.stopped() {
                return Err(STOPPED);
            }
            fine = match again {
                Some(again) => lively(&ready.place, step, target, ready.frame, again, None, desk)?,
                None => Some(false),
            };
            if fine != Some(false) {
                break; // it passed, or looking again cannot help
            }
        }
        if fine != Some(true) {
            self.redrawn = Some(Redrawn { area: None, lively: ready.place.movement.is_some(), pressed: false });
            return Err(STALE);
        }
        Ok(())
    }

    // We just brought the window at this place forward, which can uncover more of it. So an ordinary click compares
    // only what is right at the pointer. "screen" is the screen's size in dots.
    pub fn came_forward(
        &mut self,
        ready: &mut Ready,
        step: &Value,
        screen: (f64, f64),
        check: &mut dyn FnMut(bool) -> Result<(), &'static str>,
        desk: &mut impl Controls,
    ) -> Result<(), &'static str> {
        let focus = desk.ask();
        if desk.stopped() {
            return Err(STOPPED);
        }
        if let Some(observation) = &mut self.observation {
            observation.focus = focus;
        }
        // A box of 40 by 24 dots around the pointer.
        let area = match (ready.place.ordinary, step["x"].as_f64(), step["y"].as_f64()) {
            (true, Some(x), Some(y)) => {
                let (w, h) = (40.0 * 1000.0 / screen.0, 24.0 * 1000.0 / screen.1);
                Some(KeyArea::Field(Some(Rect { x: x - w / 2.0, y: y - h / 2.0, w, h })))
            }
            _ => None,
        };
        // The window it must stay in is the one it just left, so that check is skipped. The extra look stays unused.
        let (old_focus, old_verify) = (ready.focus.take(), ready.verify);
        let result = self.recheck(ready, step, area.as_ref(), check, desk);
        (ready.focus, ready.verify) = (old_focus, old_verify);
        result
    }

    // A button can light up under the pointer that we put there. "same" says the spot looked unchanged right before
    // (hover_same), so its new look is what a click there is compared with.
    pub fn rest_hover(&mut self, step: &Value, same: bool, desk: &mut impl Controls) -> Result<(), &'static str> {
        if !same {
            return Ok(());
        }
        let click = click_of(&as_click(step));
        let mut frame = None;
        // Wait until two pictures in a row agree, four looks at most.
        for _ in 0..4 {
            let last = frame;
            frame = desk.read();
            if desk.stopped() {
                return Err(STOPPED);
            }
            let calm = match (last.and_then(|f| desk.picture(f)), frame.and_then(|f| desk.picture(f))) {
                (Some(a), Some(b)) => patch_matches(a, b, click, None, None),
                _ => false,
            };
            if calm {
                break;
            }
            desk.wait(100);
            if desk.stopped() {
                return Err(STOPPED);
            }
        }
        self.hovered = match (step["x"].as_f64(), step["y"].as_f64(), frame) {
            (Some(x), Some(y), Some(frame)) => Some((x.round() as i64, y.round() as i64, frame)),
            _ => None,
        };
        Ok(())
    }

    // Do the two pictures agree where this step goes?
    fn looks_same(&self, old: u64, now: Option<u64>, step: &Value, area: Option<&KeyArea>, desk: &impl Controls) -> bool {
        match (desk.picture(old), now.and_then(|now| desk.picture(now))) {
            (Some(a), Some(b)) => patch_matches(a, b, click_of(step), rect_of(area), None),
            _ => false,
        }
    }

    // The words to show in a question, or "". "same_window" looks at the screen again, because the person may have moved on.
    pub fn written(&self, app: Option<&str>, now: u64, same_window: impl FnOnce(&Value) -> bool) -> &str {
        match &self.typed {
            Some(last) if app == Some(last.app.as_str()) && now.saturating_sub(last.at) < FRESH && !last.window.is_null() && same_window(&last.window) => &last.text,
            _ => "",
        }
    }
}

// What the sending part says about the input it just sent.
#[derive(Default)]
pub struct Sent {
    pub arrived: bool,          // the pointer got where it was aimed
    pub handed: bool,           // the app took the press itself, without the pointer
    pub settle: bool,           // wait for the screen to come to rest
    pub at: Option<u64>,        // when the input went out, in ms
    pub window: Option<String>, // "open": the window in front before it
    pub there: bool,            // "open": the app was in front already
    pub scroll: bool,           // the scroll can be measured
    pub clicks: Option<u64>,    // the person's clicks before the input, if counted
    pub keys: Option<String>,   // the kind of keys meant to follow in the same call
    pub strokes: Option<u64>,   // the person's key presses before the input, if counted
    pub own_clicks: u64,        // clicks the input itself added
    pub own_strokes: u64,       // key presses the input itself added
}

// What was seen after an input. The verdict (not ported yet) is read from this.
pub struct After {
    pub earlier: u64,                  // the picture from before the input
    pub frame: u64,                    // the newest picture
    pub previous: Option<u64>,         // the one before it, if the loop ran
    pub hands: Hands,                  // what the person had done just before the newest picture
    pub at: Option<Seen>,              // who has the keyboard now, if the loop ran
    pub same: bool,                    // nothing that matters changed
    pub at_first: bool,                // nothing had changed before the loop
    pub scrolled: Option<bool>,        // None: it changed, but nobody can tell how far
    pub quiet: u32,                    // how many looks in a row stood still
    pub waiting: bool,                 // "open": the app is still not there
    pub done: u64,                     // when the input went out
    pub placed: Option<(i64, i64, u64)>, // the click before this input
    pub scrolling: bool,               // a scroll that can be measured
    pub field: Option<Rect>,           // the box that was typed into
}

// What a last quiet check says about the person since the input.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Still {
    Used,    // they used the mouse or keys
    Quiet,   // they did nothing
    Unknown, // nobody can tell, so the picture has to
    Busy,    // something else happened
}

// Did the input arrive, and can it be trusted?
#[derive(Debug)]
pub struct Arrival {
    pub unconfirmed: bool, // the app did not show the expected change
    pub landed: bool,      // the click got where it was aimed
    pub same: bool,        // nothing that matters changed
    pub sent: bool,        // nothing changed, yet the click did arrive
    pub used: bool,        // the person used mouse or keys meanwhile
    pub alone: bool,       // nobody did anything meanwhile
    pub disturbed: bool,   // the person may have moved on
}

// Did the person take over after the input?
#[derive(Debug)]
pub struct Takeover {
    pub lost: bool,    // the steps that follow must not run
    pub pressed: bool, // they pressed a key right after our click, in the same window
    pub anew: bool,    // that click may be asked for again
}

// What "nothing changed" means for one step.
struct Proofs<'a> {
    step: &'a Value,     // what was sent
    earlier: u64,        // the picture from before
    scrolling: bool,     // a scroll that can be measured
    field: Option<Rect>, // the box that was typed into
}

impl Proofs<'_> {
    // Does this picture still look as before? Also notes how a scroll went.
    fn unchanged(&self, frame: u64, scrolled: &mut Option<bool>, desk: &mut (impl Controls + ?Sized)) -> bool {
        *scrolled = Some(false);
        if self.scrolling && frame != self.earlier {
            *scrolled = desk.scroll_changed(self.earlier, frame, self.step["dy"].as_f64().unwrap_or(0.0));
        }
        if frame == self.earlier || (self.scrolling && *scrolled != Some(true)) {
            return true;
        }
        let click = click_of(self.step); // only for clicks with a place
        if click.is_some() && alike(desk, self.earlier, frame, click, None, None) {
            return true;
        }
        let text = self.step["text"].as_str().unwrap_or("");
        match self.field {
            Some(field) => !match (desk.picture(self.earlier), desk.picture(frame)) {
                (Some(a), Some(b)) => left_text(a, b, field, text),
                _ => false,
            },
            None => false,
        }
    }
}

// Do two pictures, given by number, look the same there? A missing picture proves nothing.
fn alike(desk: &(impl Controls + ?Sized), old: u64, now: u64, click: Option<Click>, area: Option<Rect>, except: Option<Click>) -> bool {
    match (desk.picture(old), desk.picture(now)) {
        (Some(a), Some(b)) => patch_matches(a, b, click, area, except),
        _ => false,
    }
}

// One look after the input. "check" sees whether the person took over.
fn next_look(check: &mut dyn FnMut() -> Result<(), &'static str>, desk: &mut impl Controls) -> Result<(u64, Hands), &'static str> {
    check()?;
    if desk.stopped() {
        return Err(STOPPED);
    }
    let hands = desk.hands();
    let frame = desk.read();
    if desk.stopped() {
        return Err(STOPPED);
    }
    check()?;
    if desk.stopped() {
        return Err(STOPPED);
    }
    Ok((frame.ok_or("No current screen. Paused.")?, hands))
}

impl Guard {
    // First part of "after": look until what the input did has come to rest. This sends nothing.
    // None: the step changes nothing, or there was nothing to compare with. It waits, so call it off the main thread.
    pub fn settle_after(
        &mut self,
        step: &Value,
        more: Option<&Value>,
        sent: &Sent,
        check: &mut dyn FnMut() -> Result<(), &'static str>,
        desk: &mut impl Controls,
    ) -> Result<Option<After>, &'static str> {
        if !mutates(step) {
            return Ok(None);
        }
        self.newest = None;
        self.unfinished = false;
        let done = sent.at.unwrap_or_else(|| desk.now());
        let placed = self.placed.take();
        let action = step["action"].as_str().unwrap_or("");
        let click = action.contains("click");
        // A click or an opened app chooses where the next keys go.
        if click || action == "open" {
            self.unplaced = false;
        }
        // Any other input can send the words or open another conversation.
        if action != "type" && action != "scroll" {
            self.typed = None;
        }
        let earlier = self.hover_frame(step).or(self.observation.as_ref().map(|o| o.frame));
        self.hovered = None;
        let (Some(before), Some(earlier)) = (self.observation.as_ref().map(|o| o.focus.clone()), earlier) else {
            return Ok(None);
        };
        let local = click && step["x"].as_f64().is_some() && step["y"].as_f64().is_some();
        // A button can light up under the mouse, which says nothing about what it did.
        let button = click_of(step).map(|c| Click { longest: desk.longest(), ..c });
        let scrolling = action == "scroll" && sent.scroll;
        // The box that was typed into, as far as it is in its window.
        let mut field = None;
        if action == "type" {
            if let Some(aimed) = &self.aimed {
                if let Some((_, spot)) = &aimed.focus.field {
                    let frame = aimed.focus.frame.unwrap_or(EVERYTHING);
                    field = overlap(Some(*spot), Some(frame));
                    // The text goes on from a cursor, so look for it in the whole window.
                    if field.is_some() && tiny(field) {
                        field = overlap(Some(frame), Some(EVERYTHING));
                    }
                }
            }
        }
        let proofs = Proofs { step, earlier, scrolling, field };
        let mut scrolled = Some(false);
        let (mut frame, mut hands) = next_look(check, desk)?;
        let mut same = proofs.unchanged(frame, &mut scrolled, desk);
        // If pictures are late, the first one can still be from before.
        let mut looks = if desk.lag() > 0 { 2 } else { 1 };
        while same && looks > 0 {
            looks -= 1;
            desk.wait(120);
            (frame, hands) = next_look(check, desk)?;
            same = proofs.unchanged(frame, &mut scrolled, desk);
        }
        let at_first = same;
        // A click can fade something in, an app draws itself bit by bit. Let it finish, but not for ever.
        let opening = action == "open";
        let following = more.filter(|m| m["action"].as_str().is_some_and(|a| !a.is_empty()));
        // Only the control that gets the next keys matters to them.
        let narrow = following.map_or(action == "type", keys);
        // Is a change still moving worth waiting for?
        let compared = following.map_or(action != "scroll", needs_review);
        // With nothing left to do, the AI looks next.
        let looking = more.is_none() && (action == "press" || click);
        // A tab can sit still above the old page for a while, so it gets the full wait.
        let switching = looking
            && action == "click"
            && self
                .observation
                .as_ref()
                .and_then(|o| hit(&o.map, step["x"].as_f64()?, step["y"].as_f64()?))
                .is_some_and(|i| i.control["role"] == "tab" && i.control["state"] == false);
        // Keys can take a moment to show. Where nobody counts clicks, a late change could be the person's.
        let late = same
            && following.is_some()
            && (action == "press" || action == "type")
            && field.is_none()
            && desk.hands().clicks.is_some();
        let (mut at, mut previous) = (None::<Seen>, None);
        let (mut waiting, mut quiet) = (false, 0u32);
        let worth = looking
            || scrolling
            || field.is_some()
            || if local { sent.arrived || !same } else { opening || late || (!same && compared) };
        if sent.settle && worth {
            let before = if opening { before } else { None };
            // An app can take seconds to open the first time, and what follows is for it.
            let patience = if following.is_some() && !sent.there { 3000 } else { 0 };
            let (rounds, limit) = if opening {
                (if patience > 0 { 45 } else { 10 }, 2000)
            } else if local {
                (6, 1200)
            } else if looking {
                (5, 1000)
            } else if late {
                (7, 900)
            } else {
                (4, 800)
            };
            let until = desk.now() + limit;
            if desk.stopped() {
                return Err(STOPPED);
            }
            at = desk.ask();
            let mut moved = looking && !alike(desk, earlier, frame, None, None, None) /* did it change at all? */;
            for i in 0..rounds {
                // Until something shows, a slow computer gets more time in each round.
                let nothing = if looking { !moved } else { same || waiting };
                let pause = 100 + if nothing { desk.lag() } else { 0 };
                desk.wait(pause);
                if desk.stopped() {
                    return Err(STOPPED);
                }
                let (last, from) = (frame, at.clone());
                previous = Some(last);
                (frame, hands) = next_look(check, desk)?;
                at = desk.ask();
                if desk.stopped() {
                    return Err(STOPPED);
                }
                // A pane can bounce back and a field can reject a value, so there only the newest view counts.
                if scrolling || field.is_some() {
                    if frame != last {
                        same = proofs.unchanged(frame, &mut scrolled, desk);
                    }
                } else {
                    same = same && proofs.unchanged(frame, &mut scrolled, desk);
                }
                // A button that lit up under the pointer and went dark again isn't a change.
                moved = looking && !alike(desk, earlier, frame, None, None, None) /* did it change at all? */;
                // "open": is the app still on its way?
                let behind = match &sent.window {
                    Some(old) => desk.in_front().is_none_or(|front| front == *old),
                    None => matches!((&before, &at), (Some(a), Some(b)) if same_window(&a.focus, &b.focus)),
                };
                waiting = opening && ((!sent.there && behind) || desk.at_app() == Some(false));
                // Its window can be in front before anything is drawn in it. Only that part of the screen tells.
                let early = opening && patience > 0 && (waiting || {
                    let window = at.as_ref().and_then(|a| a.focus.frame);
                    let area = overlap(window, Some(EVERYTHING));
                    if window.is_some() && area.is_none() { same } else { alike(desk, earlier, frame, None, area, None) }
                });
                let area = key_area(from.as_ref().map(|s| &s.focus), at.as_ref().map(|s| &s.focus), false);
                let calm = !matches!(area, KeyArea::Elsewhere)
                    && from.is_some() == at.is_some()
                    && (frame == last
                        || (alike(desk, last, frame, None, rect_of(Some(&area).filter(|_| narrow)), None)
                            && (!local || alike(desk, last, frame, click_of(step), None, None))));
                quiet = if calm { quiet + 1 } else { 0 };
                let ended = if looking {
                    moved || i > 2
                } else {
                    !early && ((!same && !waiting) || i > if opening || late { 4 } else { 1 })
                };
                // A button can light up long before what it does shows.
                let lit = desk.lag() > 0 && local && moved && quiet < 4 && alike(desk, earlier, frame, None, None, button);
                if !switching && ended && quiet >= if opening || looking { 2 } else { 1 } && !lit {
                    break;
                }
                if desk.now() >= until + if early { patience } else { 0 } {
                    break;
                }
            }
        }
        if desk.stopped() {
            return Err(STOPPED);
        }
        if opening && desk.at_app() == Some(false) {
            same = true;
        }
        Ok(Some(After { earlier, frame, previous, hands, at, same, at_first, scrolled, quiet, waiting, done, placed, scrolling, field }))
    }
}

impl Guard {
    // Second part of "after". "target" is the control the step was on, "still" the quiet check where there is one.
    #[allow(clippy::too_many_arguments)]
    pub fn arrival(
        &mut self,
        step: &Value,
        more: Option<&Value>,
        sent: &Sent,
        after: &After,
        target: Option<&Item>,
        still: Option<&mut dyn FnMut() -> Still>,
        desk: &mut impl Controls,
    ) -> Result<Arrival, &'static str> {
        // A checkbox or tab can say itself whether it changed.
        let expected = target.and_then(|t| expected_state(step, t.control["role"].as_str().unwrap_or(""), t.control["state"].as_bool()));
        let mut unconfirmed = false;
        if let (Some(state), Some(target)) = (expected, target) {
            if desk.stopped() {
                return Err(STOPPED);
            }
            // The same control, now in the wanted state. Asked once, and nothing is sent.
            let mut wanted = target.clone();
            wanted.control["state"] = Value::Bool(state);
            unconfirmed = !desk.matches(&wanted);
            if desk.stopped() {
                return Err(STOPPED);
            }
        }
        let click = step["action"].as_str().is_some_and(|a| a.contains("click"));
        let local = click && step["x"].as_f64().is_some() && step["y"].as_f64().is_some();
        let landed = local && (sent.arrived || (sent.handed && more.is_none())) && expected.is_none();
        let (mut same, mut arrived) = (after.same, after.same && landed);
        let (mut used, mut disturbed) = (false, false);
        let mut alone = sent.clicks.is_some();
        // Where clicks are not counted, the person may have chosen another window, and text must not follow them there.
        if let Some(still) = still.filter(|_| landed && (same || sent.keys.is_some())) {
            let from = self.observation.as_ref().and_then(|o| o.focus.as_ref()).map(|s| &s.focus);
            let now = after.at.as_ref().map(|s| &s.focus);
            let quiet = still();
            if desk.stopped() {
                return Err(STOPPED);
            }
            used = quiet == Still::Used;
            alone |= quiet == Still::Quiet;
            let moved = matches!((from, now), (Some(a), Some(b)) if !same_window(a, b));
            let theirs = moved
                || match quiet {
                    // Nobody can tell: then the whole window has to look as it did.
                    Still::Unknown => {
                        let window = key_area(from, now, true);
                        let part = match &window {
                            KeyArea::Screen => None, // all of it
                            other => rect_of(Some(other)),
                        };
                        matches!(window, KeyArea::Elsewhere) || !alike(desk, after.earlier, after.frame, None, part, None)
                    }
                    other => other != Still::Quiet,
                };
            if after.at_first && theirs {
                (same, arrived, disturbed) = (true, false, true);
            }
        }
        // The app took a press without the pointer: the time since the input can still tell that nobody did anything.
        if !alone && sent.handed && arrived && more.is_none() && step["effect"] == "none" {
            alone = desk.untouched(after.done);
            if desk.stopped() {
                return Err(STOPPED);
            }
        }
        Ok(Arrival { unconfirmed, landed, same, sent: arrived, used, alone, disturbed })
    }
}

impl Guard {
    // Third part of "after": where the next keys go, and whether the person took over.
    #[allow(clippy::too_many_arguments)]
    pub fn takeover(
        &mut self,
        step: &Value,
        more: Option<&Value>,
        sent: &Sent,
        after: &After,
        arrival: &mut Arrival,
        target: Option<&Item>,
        desk: &mut impl Controls,
    ) -> Result<Takeover, &'static str> {
        if desk.stopped() {
            return Err(STOPPED);
        }
        let action = step["action"].as_str().unwrap_or("");
        let from = self.observation.as_ref().and_then(|o| o.focus.as_ref()).map(|s| &s.focus);
        let at = after.at.as_ref().map(|s| &s.focus);
        let stayed = matches!((from, at), (Some(a), Some(b)) if same_window(a, b));
        // The next keys go where this click was, or where the last one was if this only typed there.
        let spot = if matches!(action, "click" | "double_click") {
            let point = step["x"].as_f64().zip(step["y"].as_f64());
            point.filter(|_| sent.arrived).map(|(x, y)| (x as i64, y as i64))
        } else {
            after.placed.filter(|_| action == "type").map(|(x, y, _)| (x, y))
        };
        if let Some((x, y)) = spot.filter(|_| stayed) {
            self.placed = Some((x, y, after.done));
        }
        // Keys can come in a later call made without looking. Only a click says again where they go.
        let again = self.strayed && !action.contains("click");
        let now = desk.hands();
        let did = |now: Option<u64>, then: Option<u64>, own: u64| matches!((now, then), (Some(n), Some(t)) if n.saturating_sub(t) > own);
        let clicked_since = did(now.clicks, sent.clicks, sent.own_clicks);
        self.strayed = again || clicked_since || did(now.strokes, sent.strokes, sent.own_strokes) || arrival.used;
        // A page that goes on to another box by itself took the text, as for each digit of a code.
        let aimed = self.aimed.as_ref().map(|s| &s.focus);
        let into = aimed.and_then(|f| f.field.as_ref()).filter(|_| action == "type");
        let onto = at.and_then(|f| f.field.as_ref());
        if let (Some(into), Some(onto), Some(a), Some(b)) = (into, onto, aimed, at) {
            if !self.strayed && same_window(a, b) {
                arrival.same &= after.frame == after.earlier || onto.0 == into.0;
            }
        }
        let clicked = self.strayed && sent.keys.is_some();
        let lost = more.is_some() && (clicked || after.waiting || (action == "type" && elsewhere_now(aimed, at)));
        self.lost = lost;
        // The keys that were meant to follow are still missing.
        self.unfinished = lost && clicked;
        // They pressed a key right after the click, and stayed in that window.
        let pressed = self.unfinished && arrival.landed && action == "click" && !clicked_since && stayed;
        if pressed {
            self.unplaced = onto.is_none();
        }
        // The model can need that click again to get back into the box. But a button can do something twice.
        let anew = pressed && target.is_none() && self.looks < 2;
        if anew {
            self.looks += 1;
            self.held = sent.keys.clone();
            // No other input can come before a click in the same call.
            if let Some(capture) = self.capture.as_mut() {
                capture.unsent = true;
            }
        }
        Ok(Takeover { lost, pressed, anew })
    }
}

impl Guard {
    // Last part of "after": did the step work? Keeps what the next step needs and returns the words for the model.
    // "one_step": the model can only send one step at a time.
    #[allow(clippy::too_many_arguments)]
    pub fn verdict(
        &mut self,
        step: &Value,
        more: Option<&Value>,
        sent: &Sent,
        after: &After,
        arrival: &Arrival,
        takeover: &Takeover,
        target: Option<&Item>,
        one_step: bool,
        desk: &mut impl Controls,
    ) -> Result<String, &'static str> {
        let captured = desk.now();
        let action = step["action"].as_str().unwrap_or("");
        let click = action.contains("click");
        let local = click && step["x"].as_f64().is_some() && step["y"].as_f64().is_some();
        let (earlier, frame, same, sent_ok) = (after.earlier, after.frame, arrival.same, arrival.sent);
        let at = after.at.as_ref().map(|s| &s.focus);
        let from = self.observation.as_ref().and_then(|o| o.focus.as_ref()).map(|s| &s.focus);
        // A click can change something far from where it landed, such as the page under a calendar arrow.
        let whole = overlap(at.and_then(|f| f.frame), Some(EVERYTHING));
        let spared = click_of(step).map(|c| Click { longest: desk.longest(), ..c }).filter(|_| !sent.handed);
        let small = |desk: &dyn Controls, old: u64| match (desk.picture(old), desk.picture(frame)) {
            (Some(a), Some(b)) => small_change(a, b, whole, spared),
            _ => false,
        };
        let beside = sent_ok
            && more.is_none()
            && after.quiet > 1
            && step["effect"] == "none"
            && arrival.alone
            && !self.strayed
            && whole.is_some()
            && matches!((from, at), (Some(a), Some(b)) if same_window(a, b))
            && (!alike(desk, earlier, frame, None, whole, None)
                || (small(desk, earlier) && !after.previous.is_some_and(|p| small(desk, p))));
        if desk.stopped() {
            return Err(STOPPED);
        }
        self.unseen = (same && !sent_ok) || arrival.unconfirmed;
        self.unverified = self.unseen || takeover.lost;
        // Reaching a point lets typing follow. By itself it does not confirm a last click that changed nothing.
        self.unverified_click = (self.unverified && local)
            || (sent_ok && more.is_none() && !beside && (frame == earlier || alike(desk, earlier, frame, None, None, None)));
        // A later picture can still show the result, unless what the person did can be the reason.
        let now = desk.hands();
        self.awaited = None;
        if (self.unseen || self.unverified_click) && !arrival.disturbed && !self.strayed {
            let (step, opening) = (step.clone(), action == "open");
            let (scrolling, field) = (after.scrolling, after.field);
            self.awaited = Some(Box::new(move |later: u64, desk: &mut dyn Controls| {
                if opening && desk.at_app() == Some(false) {
                    return None;
                }
                // Their own click or key since then can be the reason.
                let hands = desk.hands();
                if hands.clicks != now.clicks || hands.strokes != now.strokes {
                    return None;
                }
                let proofs = Proofs { step: &step, earlier, scrolling, field };
                let changed = !proofs.unchanged(later, &mut None, desk);
                if scrolling || field.is_some() {
                    return changed.then_some(Proof::Certain);
                }
                if local && changed {
                    return Some(Proof::Here);
                }
                if alike(desk, earlier, later, None, None, None) {
                    return None;
                }
                Some(if local { Proof::Elsewhere } else { Proof::Here })
            }));
        }
        // A focus ring around a checkbox is not its tick: the app is asked again later.
        self.as_was = target.filter(|_| arrival.unconfirmed).cloned();
        // A long scroll can leave nothing to compare. The model may go on, but not for ever.
        let unmeasured = same && after.scrolled.is_none();
        self.unclear = if unmeasured { self.unclear + 1 } else if same { self.unclear } else { 0 };
        self.unmeasured = unmeasured && self.unclear as usize <= MOST_UNCLEAR;
        let nothing = same && !takeover.anew && !beside && !self.unmeasured;
        self.retry = if nothing || arrival.unconfirmed { self.attempt.clone() } else { None };
        self.retry_point = arrival.unconfirmed.then(|| signature(step, None));
        if self.unverified || self.unverified_click {
            let reason = if arrival.unconfirmed { "state" } else if local { "click" } else { action };
            self.reason = Some(reason.to_string());
            if self.attempt.is_some() && !takeover.anew && !self.unmeasured && self.stalled.len() < 3 {
                // No typed text is kept: a failed typing step is enough to make the person check the box.
                let dy = step["dy"].as_f64().unwrap_or(0.0);
                self.stalled.push(Stalled {
                    attempt: if action == "type" { None } else { self.attempt.clone() },
                    point: local.then(|| signature(step, None)),
                    action: action.to_string(),
                    direction: if dy > 0.0 { 1 } else if dy < 0.0 { -1 } else { 0 },
                });
            }
        } else {
            self.reason = None;
            self.stalled.clear();
            // The click before a text that is not sent works each time. That must not allow the same try for ever.
            if self.held.as_ref().is_none_or(|held| *held == kind_of(step)) {
                (self.looks, self.held) = (0, None);
            }
        }
        self.cached = Some((frame, captured));
        // Another call can arrive in the same answer: keep its baseline, never the old control names.
        let app = desk.front_app();
        self.observation = Some(Observation { frame, map: Vec::new(), listed: false, exact: false, focus: after.at.clone(), hands: Some(after.hands.clone()), app });
        // What was seen before this input no longer counts.
        self.sights.clear();
        if let Some(seen) = after.at.clone() {
            self.sights.push((frame, seen));
        }
        let skipped = if more.is_some() { " Remaining actions were skipped." } else { "" };
        let clicked = self.strayed && sent.keys.is_some();
        if takeover.lost && (clicked || !same) {
            let mut words = format!("{ELSEWHERE} Remaining actions were skipped.");
            if takeover.pressed && self.unplaced {
                let kind = sent.keys.as_deref().unwrap_or("");
                let first = serde_json::json!({ "action": kind.split(' ').next().unwrap_or("") });
                words = format!("{words} {}", click_first(&first, one_step));
            }
            return Ok(words);
        }
        if arrival.unconfirmed {
            return Ok(format!("The app did not confirm the expected change. Do not repeat the click or assume it worked.{skipped}"));
        }
        if self.unverified && after.scrolling {
            let words = if self.unmeasured {
                "The content there changed, but how far it scrolled could not be checked. Look where it is now before you decide whether to scroll again."
            } else {
                "Could not verify scrolling in the requested direction. Check the pane or its boundary. Do not repeat this input."
            };
            return Ok(format!("{words}{skipped}"));
        }
        if sent_ok {
            return Ok(if beside { NEARBY } else { UNCERTAIN_CLICK }.to_string());
        }
        Ok(if self.unverified {
            format!("{}{skipped}", if local { UNCERTAIN_CLICK } else { UNCERTAIN })
        } else {
            CHANGED.to_string()
        })
    }
}

// Our own bar hides before each step, but can still be in a picture for a moment. Could that be why this place looks different?
pub fn under_bar(step: &Value, area: Option<Rect>, desk: &mut impl Controls) -> bool {
    let Some(bar) = desk.bar_was() else { return false };
    // For a click: the space around the pointer. For keys: where they go, or the whole screen if unknown.
    let click = match (keys(step), step["x"].as_f64(), step["y"].as_f64()) {
        (false, Some(x), Some(y)) => Some(Rect { x: x - 170.0, y: y - 120.0, w: 340.0, h: 240.0 }),
        _ => None,
    };
    overlap(Some(bar), Some(click.or(area).unwrap_or(EVERYTHING))).is_some()
}

// Why a step stopped on a changed picture, so a fresh look can be taken.
pub struct Redrawn {
    pub area: Option<KeyArea>, // where the keys go
    pub lively: bool,          // the place never stands still
    pub pressed: bool,         // only a key of theirs was in the way
}

// What the sending part needs after the last look.
pub struct Settled {
    pub watch: Option<ClickWatch>, // for a plain click: watch it again until it is sent
    pub tried: bool,               // the extra look was used, so the watch is the last check
    pub place: Watched,           // what is known about a place that keeps moving
}

// The point of a click, to compare only around it. Other steps have none.
fn click_of(step: &Value) -> Option<Click> {
    match (step["action"].as_str(), step["x"].as_f64(), step["y"].as_f64()) {
        (Some(action), Some(x), Some(y)) if action.contains("click") => Some(Click { x, y, longest: None }),
        _ => None,
    }
}

// The place on the screen that a key area stands for.
fn rect_of(area: Option<&KeyArea>) -> Option<Rect> {
    match area? {
        KeyArea::Field(at) => *at,
        KeyArea::Window(at) => Some(*at),
        KeyArea::Screen => Some(EVERYTHING),
        KeyArea::Elsewhere => None,
    }
}

// How things stood when a click was about to go out: the same window, no new click or key.
pub struct ClickWatch {
    window: String,       // the window in front
    clicks: u64,          // clicks the person had made
    strokes: u64,         // keys they had pressed
    picture: Option<u64>, // the picture the step is checked against
}

impl ClickWatch {
    // Is the same window still in front, and has the person done nothing since?
    pub fn holds(&self, front: Option<&str>, hands: Hands) -> bool {
        front == Some(self.window.as_str()) && hands.clicks == Some(self.clicks) && hands.strokes == Some(self.strokes)
    }
}

// What is known about the place a step goes to, once it was watched for a moment.
#[derive(Default)]
pub struct Watched {
    pub movement: Option<(Movement, bool)>, // it never stands still; true = the control itself moves too
    pub ordinary: bool,                     // a mistake here would cost nothing
    pub background: bool,                   // the step goes to a window that is not in front
    pub clicked: Option<(i64, i64, u64)>,   // our own click that put the keys there, and when
    pub tried: bool,                        // it was watched already: only once for each step
    pub control: Option<Rect>,              // the control's box, if the app names one
}

// Watch the place for a moment, to tell a game or a video from a change such as a notification. Nothing is sent meanwhile.
// True: it never stands still, and "place" now says which parts can still be compared. "placed" is our last click and when.
pub fn watch_place(place: &mut Watched, step: &Value, area: Option<&KeyArea>, placed: Option<(i64, i64, u64)>, check: &mut dyn FnMut(bool) -> Result<(), &'static str>, desk: &mut impl Controls) -> Result<bool, &'static str> {
    if place.tried {
        return Ok(false);
    }
    place.tried = true;
    let click_at = |x: f64, y: f64| Movement::new(Some(Click { x, y, longest: None }), (x, y), None, None);
    let at = step["x"].as_f64().zip(step["y"].as_f64()); // where the step points, if it does
    let mut movement = match (keys(step), area) {
        // A click: watch around the pointer.
        (false, _) => {
            let Some((x, y)) = at else { return Ok(false) };
            Movement::new(Some(Click { x, y, longest: None }), (x, y), None, place.control)
        }
        // Keys for a known box: watch the box.
        (true, Some(&KeyArea::Field(Some(field)))) => Movement::new(None, at.unwrap_or_default(), Some(field), Some(field)),
        // A whole window says too little about where keys go. If we just clicked in it, they go there.
        (true, area) => {
            let whole = match area {
                Some(&KeyArea::Window(window)) => window,
                Some(KeyArea::Screen) => EVERYTHING,
                _ => return Ok(false),
            };
            let Some(mine) = placed.filter(|&(x, y, _)| contains(whole, x as f64, y as f64)) else { return Ok(false) };
            place.clicked = Some(mine);
            click_at(mine.0 as f64, mine.1 as f64)
        }
    };
    for looks in 0.. {
        if looks > 0 {
            desk.wait(100);
        }
        if desk.stopped() {
            return Err(STOPPED);
        }
        check(false)?;
        let frame = desk.read();
        if desk.stopped() {
            return Err(STOPPED);
        }
        let Some(picture) = frame.and_then(|frame| desk.picture(frame)) else { break };
        match movement.add(picture) {
            Watch::More => {}
            Watch::Rested => break, // it came to rest, or nothing can be said
            Watch::Lively { itself } => {
                place.movement = Some((movement, itself));
                return Ok(true);
            }
        }
    }
    Ok(false)
}

// Whether a step can go ahead on a place that never stands still. None: looking again cannot help.
pub fn lively(place: &Watched, step: &Value, target: Option<&Item>, old: u64, now: u64, area: Option<&KeyArea>, desk: &mut impl Controls) -> Result<Option<bool>, &'static str> {
    let Some((movement, itself)) = &place.movement else { return Ok(Some(false)) };
    let typing = keys(step);
    // Keys need a known box, or the spot we clicked ourselves.
    let known_place = if place.clicked.is_some() { area.is_some() } else { matches!(area, Some(KeyArea::Field(_))) };
    if typing && !known_place {
        return Ok(Some(false));
    }
    let (spot, rest) = match (desk.picture(old), desk.picture(now)) {
        (Some(a), Some(b)) => (movement.same_spot(a, b), movement.same_rest(a, b)),
        _ => return Ok(Some(false)), // a picture is gone: nothing can be compared
    };
    // If a mistake would cost something, everything around that stands still must match too.
    if !place.ordinary && !rest {
        return Ok(Some(false));
    }
    // A glowing button never matches itself: then the app must confirm it, and only an ordinary click may follow.
    let known = if typing { place.clicked.is_none() } else { target.is_some() && step["action"] == "click" };
    if !spot && !(*itself && place.ordinary && known && !place.background) {
        return Ok(Some(false));
    }
    if let Some((_, _, at)) = place.clicked {
        return Ok(match quiet_since(at, desk)? {
            Some(true) => Some(true),
            Some(false) => None,  // somebody did something
            None => Some(false),  // the answer was too slow: look again
        });
    }
    let Some(target) = target else { return Ok(Some(true)) };
    let same = desk.matches(target);
    if desk.stopped() {
        return Err(STOPPED);
    }
    Ok(same.then_some(true))
}

// Did nobody do anything since then? None: the answer came so slowly that the last picture is old, so look and ask again.
pub fn quiet_since(since: u64, desk: &mut impl Controls) -> Result<Option<bool>, &'static str> {
    let from = desk.now(); // when the question was asked
    let quiet = desk.untouched(since);
    if desk.stopped() {
        return Err(STOPPED);
    }
    Ok(if !quiet { Some(false) } else if desk.now().saturating_sub(from) < 50 { Some(true) } else { None })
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
    fn follow(&mut self, _screen: Rect) {} // the work went to another monitor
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

impl Guard {
    // All of "after" in one call: rest, arrival, takeover, verdict. Returns the words for the model ("" = nothing to say).
    #[allow(clippy::too_many_arguments)] // the four parts need all of these
    pub fn after(
        &mut self,
        step: &Value,                                    // the step that was just sent
        more: Option<&Value>,                            // the step meant to follow it
        sent: &Sent,                                     // how the input went out
        check: &mut dyn FnMut() -> Result<(), &'static str>, // has the person taken over?
        still: Option<&mut dyn FnMut() -> Still>,        // the last quiet check, where there is one
        target: Option<&Item>,                           // the control the step was on
        one_step: bool,                                  // the model can only send one step at a time
        desk: &mut impl Controls,                        // the screen and the system
    ) -> Result<String, &'static str> {
        // Wait for the screen to come to rest; without that there is nothing to judge.
        let Some(seen) = self.settle_after(step, more, sent, check, desk)? else {
            return Ok(String::new()); // the step changes nothing, or there was no picture to compare with
        };
        // Did the input arrive?
        let mut arrival = self.arrival(step, more, sent, &seen, target, still, desk)?;
        // Did the person take over meanwhile? (this can change what "arrival" says)
        let takeover = self.takeover(step, more, sent, &seen, &mut arrival, target, desk)?;
        // Put it into words and keep what the next step needs.
        self.verdict(step, more, sent, &seen, &arrival, &takeover, target, one_step, desk)
    }
}

// Said when the person clicks while text is being typed.
const TOOK_OVER: &str = "Paused - You took control";

// The click count from before typing began. Ask "check" before each part of the text.
pub struct Stays(Option<u64>);

impl Stays {
    // By clicking, the person can choose another box. A page that moves on by itself is fine.
    pub fn check(&self, desk: &mut impl Desk) -> Result<(), &'static str> {
        match self.0 {
            Some(seen) if desk.hands().clicks != Some(seen) => Err(TOOK_OVER),
            _ => Ok(()), // nobody counts, or no new click
        }
    }
}

impl Guard {
    // Start counting for "typing stays where it was aimed".
    pub fn stays(&self, desk: &mut impl Desk) -> Stays {
        Stays(self.aimed.as_ref().and_then(|a| a.hands.clicks).or_else(|| desk.hands().clicks))
    }

    // Did nobody click or press a key between two counts? Where nobody counts, the system may still tell.
    fn idle(from: Option<&Hands>, to: &Hands, desk: &mut impl Controls) -> bool {
        let Some(from) = from else { return false }; // nothing to compare with
        match (from.clicks, from.strokes, to.clicks, to.strokes) {
            (Some(a), Some(b), Some(c), Some(d)) => a == c && b == d,
            _ => desk.untouched(from.at),
        }
    }

    // Is the person still where they were when the picture was taken, as far as the system says?
    fn stayed(&self, step: &Value, desk: &mut impl Controls) -> bool {
        let Some(observation) = self.observation.as_ref() else { return false };
        let hands = observation.hands.as_ref(); // what they had done just before the picture
        let Some(seen) = observation.focus.as_ref() else {
            // A busy app can fail to name its window: the same program in front and nothing touched.
            let same = desk.front_app().is_some_and(|app| observation.app.as_deref() == Some(app.as_str()));
            let now = desk.hands();
            return same && Self::idle(hands, &now, desk);
        };
        let Some(now) = desk.ask() else {
            return hands.is_some_and(|h| desk.untouched(h.at));
        };
        if !same_window(&seen.focus, &now.focus) {
            return false;
        }
        if !keys(step) {
            return true; // a click may follow them within the same window
        }
        if key_area(Some(&seen.focus), Some(&now.focus), false) == KeyArea::Elsewhere {
            return false;
        }
        // Their counts at that look, timed from the picture.
        let from = Hands { at: hands.map_or(seen.hands.at, |h| h.at), ..seen.hands.clone() };
        Self::idle(Some(&from), &now.hands, desk)
    }

    // After a key of theirs the model must click the box again: fine while they are in that window and have not moved.
    fn still_here(&self, step: &Value, pressed: bool, desk: &mut impl Controls) -> bool {
        if !pressed {
            return self.stayed(step, desk);
        }
        let seen = self.observation.as_ref().and_then(|o| o.focus.as_ref());
        let (Some(seen), Some(now), Some((_, _, at))) = (seen, desk.ask(), self.placed) else { return false };
        same_window(&seen.focus, &now.focus) && !desk.pressed(at)
    }

    // Something else was drawn while the model was thinking, so the step was not sent. It may decide again from a
    // new picture, once the place is calm. "ran" = the steps of this call that already ran. None: pause instead.
    // It waits, so call it off the main thread. Numbered-choice goals are not ported, so not checked.
    pub fn ask_again(&mut self, step: &Value, ran: &[Value], one_step: bool, desk: &mut impl Controls) -> Result<Option<String>, &'static str> {
        let Some(Redrawn { area, lively, pressed }) = self.redrawn.take() else { return Ok(None) };
        // Twice at most, and never after "Allow": they allowed exactly what they saw.
        if self.observation.is_none() || self.looks >= 2 || self.answered || self.scoped || self.goal.is_some() {
            return Ok(None);
        }
        if desk.stopped() {
            return Err(STOPPED);
        }
        if !self.still_here(step, pressed, desk) {
            return Ok(None);
        }
        let until = desk.now() + 1200;
        // Nothing moved if only the click is missing, and a game never gets calm.
        let mut calm = lively || (self.unplaced && keys(step));
        let mut frame = if calm { None } else { desk.read() };
        let mut tries = 0;
        while !calm {
            if tries > 10 || desk.now() >= until {
                return Ok(None);
            }
            tries += 1;
            desk.wait(100);
            if desk.stopped() {
                return Err(STOPPED);
            }
            let last = frame;
            frame = desk.read();
            if !self.still_here(step, pressed, desk) {
                return Ok(None);
            }
            calm = last.is_some_and(|last| self.looks_same(last, frame, step, area.as_ref(), desk));
        }
        // Once more, because they can do something at any time.
        if !self.still_here(step, pressed, desk) {
            return Ok(None);
        }
        if desk.stopped() {
            return Err(STOPPED);
        }
        self.looks += 1;
        if keys(step) {
            self.held = Some(kind_of(step));
        }
        (self.skipped, self.unfinished) = (true, true);
        let click = step["action"].as_str().is_some_and(|a| a.contains("click"));
        let no_area = matches!(area, None | Some(KeyArea::Screen | KeyArea::Elsewhere | KeyArea::Field(None)));
        self.unplaced |= pressed || click || (keys(step) && no_area);
        // The model has to click the box again. A button the app names stays refused; an unnamed spot does not.
        if keys(step) && self.unplaced {
            if matches!(self.retry, Some(Signature::At { .. })) {
                self.retry = None;
            }
            self.stalled.retain(|s| !matches!(s.attempt, Some(Signature::At { .. })));
        }
        (self.newest, self.cached) = (None, None); // only a picture from after this counts
        // The same call again is no repeat if nothing in it ran, or only the click it needs again.
        let unplaced = self.unplaced;
        if let Some(capture) = self.capture.as_mut() {
            capture.unsent = ran.iter().all(|s| !mutates(s) || (unplaced && s["action"].as_str().is_some_and(|a| a.contains("click"))));
        }
        let mut words = Vec::new();
        match ran.len() {
            0 => {}
            1 => words.push("Only the first step ran.".to_string()),
            n => words.push(format!("Only the first {n} steps ran.")),
        }
        words.push("The screen changed before the next step, so it was not sent. Remaining actions were skipped. Inspect the new image and decide again.".to_string());
        if unplaced {
            words.push(click_first(step, one_step));
        }
        if !ran.is_empty() {
            words.push(format!("{} not repeat a step that ran.", if unplaced { "Apart from that click, do" } else { "Do" }));
        }
        Ok(Some(words.join(" ")))
    }
}
// What "before" found, and so what the sender does next.
pub enum Before {
    Nothing,        // nothing to compare with: just send it
    Hover(bool),    // only the pointer moves; true = the spot still looks the same
    Pressed(Hands), // the button was already pressed; nothing more to send
    Send(Ready),    // send the pointer or keys, after "recheck"
}

impl Guard {
    // All of "before" in one call: refuse, ask, look again, then press or hand over to the sender.
    #[allow(clippy::too_many_arguments)] // the parts need all of these
    pub fn before(
        &mut self,
        step: &Value,                                                   // the step about to be sent
        mode: Review,                                                   // how often the person wants to be asked
        require: bool,                                                  // this step must be asked about
        background: bool,                                               // press in a window behind
        check: &mut dyn FnMut(bool) -> Result<(), &'static str>,        // is the step still wanted?
        mut recheck: Option<&mut dyn FnMut() -> Result<(), &'static str>>, // what a saved workflow waits for
        desk: &mut impl Controls,                                       // the screen and the system
    ) -> Result<Before, &'static str> {
        self.aimed = None; // where the keys went last time is out of date
        if desk.stopped() {
            return Err(STOPPED);
        }
        self.may_send(step)?; // refuse what needs a fresh picture first
        // The control under a click, if there is one.
        let mut item = None;
        if step["action"].as_str().is_some_and(|a| a.contains("click")) {
            if let (Some((x, y)), Some(seen)) = (step["x"].as_f64().zip(step["y"].as_f64()), self.observation.as_mut()) {
                if !seen.listed {
                    (seen.map, seen.listed) = (desk.list(false), true); // read the controls once
                }
                item = hit(&seen.map, x, y).cloned();
            }
        }
        if desk.stopped() {
            return Err(STOPPED);
        }
        // A chosen control must be the one that is under the click.
        if let Some(goal) = &self.goal {
            if !item.as_ref().is_some_and(|i| i.window == goal.window && i.control == goal.control) {
                return Err(STALE);
            }
        }
        let click = step["action"].as_str().is_some_and(|a| a.contains("click")); // any kind of click
        if click && self.scoped && (background || !item.as_ref().is_some_and(|i| center_button(step, pressable(i), i.x as f64, i.y as f64))) {
            return Err(ONE_WINDOW); // "One window only" presses buttons directly, nothing else
        }
        if background { // never the real pointer for a window behind
            item = Some(self.background_button(step, item, desk)?);
        } else if item.as_ref().is_some_and(|i| i.at.is_some()) { // a control of a window behind, but not asked so
            return Err(STALE);
        }
        self.not_again(step, item.as_ref())?; // never repeat what did nothing
        if let Some(same) = self.hover_same(step, desk)? {
            return Ok(Before::Hover(same)); // only moving the pointer
        }
        let hover = self.hover_frame(step); // the picture with the pointer already there
        // Ask the person if needed. The closure is lent here and used again at the end.
        let again = match recheck {
            Some(ref mut r) => Some(&mut **r as &mut dyn FnMut() -> Result<(), &'static str>),
            None => None,
        };
        let Some(passed) = self.review(step, item.as_ref(), mode, require, background, hover, check, again, desk)? else {
            return Ok(Before::Nothing); // neither a click nor a step to check
        };
        // The target must still look the same as when it was proposed.
        let settled = self.look_again(step, item.as_ref(), &passed, background, check, desk)?;
        // Last check, then press the button directly where that works.
        Ok(match self.ready(step, item.as_ref(), &passed, settled, background, check, recheck, desk)? {
            Outcome::Pressed(hands) => Before::Pressed(hands),
            Outcome::Send(ready) => Before::Send(ready),
        })
    }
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
        presses: Vec<Press>, // answers to hand out; none left = pressed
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
        Fake { answers, warm: None, time: 0, slow, clicks, presses: Vec::new() }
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

    // The control calls, faked: one "Save" button.
    impl Controls for Fake {
        fn longest(&self) -> Option<f64> { None }
        fn bounds(&mut self) -> Option<Rect> { Some(Rect { x: 0.0, y: 0.0, w: 2000.0, h: 1000.0 }) } // a wide screen
        fn list_at(&mut self, _: (i64, i64)) -> Vec<Item> { vec![save()] } // "Save" is in the window behind
        fn scroll_changed(&mut self, _: u64, _: u64, _: f64) -> Option<bool> { Some(false) }
        fn at_app(&mut self) -> Option<bool> { None }
        fn pressed(&mut self, _: u64) -> bool { false }
        fn put_back(&mut self, _: (f64, f64)) -> bool { false }
        fn in_front(&mut self) -> Option<String> { Some("w".into()) }
        fn lag(&self) -> u64 { 0 }
        // Picture 1 is black, 2 has something beside the pointer, 3 has something right on it.
        fn picture(&self, frame: u64) -> Option<&Picture> {
            static ALL: std::sync::OnceLock<Vec<Picture>> = std::sync::OnceLock::new();
            let all = ALL.get_or_init(|| [(0, 0, 0), (90, 50, 20), (195, 95, 10)].iter().map(|&(x, y, side)| {
                let mut picture = Picture { width: 400, height: 200, pixels: vec![0; 400 * 200 * 4] };
                for row in y..y + side {
                    picture.pixels[(row * 400 + x) * 4..(row * 400 + x + side) * 4].fill(255);
                }
                picture
            }).collect());
            all.get((frame as usize).checked_sub(1)?)
        }
        // The fake bar sits at the top middle. "Untouched" takes as long as the fake desktop is slow.
        fn bar_was(&mut self) -> Option<Rect> { Some(Rect { x: 400.0, y: 0.0, w: 200.0, h: 50.0 }) }
        fn untouched(&mut self, _: u64) -> bool { self.time += self.slow; self.clicks == 0 }
        fn matches(&mut self, _: &Item) -> bool { self.clicks == 0 } // "changed" once clicked
        fn press(&mut self, _: &Item, _: Option<&ClickWatch>, check: &mut dyn FnMut(bool) -> Result<(), &'static str>) -> Result<Press, &'static str> {
            check(false)?;
            Ok(if self.presses.is_empty() { Press::Done } else { self.presses.remove(0) })
        }
        fn window_now(&mut self) -> Option<Value> { Some(json!("w")) }
        fn approve(&mut self, _: &Question) -> Option<Allowed> { (self.slow == 0).then_some(Allowed { clicks: 1, strokes: 0 }) } // "no" when slow
        // Picture 3 every time, or two that take turns, like a video.
        fn read(&mut self) -> Option<u64> { Some(if self.warm == Some(false) { 1 + self.time / 100 % 2 } else { 3 }) }
        fn list_named(&mut self) -> Vec<Item> { vec![save()] }
        fn list(&mut self, _: bool) -> Vec<Item> { vec![save()] }
        fn close(&mut self) { self.time = 999; } // kept for the test
        fn front_app(&mut self) -> Option<String> { Some("notes.exe".into()) }
        fn still_as_was(&mut self, _: &Item) -> bool { self.clicks == 1 } // "unchanged" in one test
        fn show_label(&mut self, _: &str, _: (i64, i64), dot: (i64, i64)) { self.time = (dot.0 * 1000 + dot.1) as u64; } // kept for the test
    }
    // A click in the middle, sent after the picture "old". Picture 3 is what shows from then on.
    fn settled(old: u64, settle: bool) -> After {
        let mut guard = Guard::default();
        guard.observation = Some(Observation { frame: old, map: vec![], listed: true, exact: false, focus: None, hands: None, app: None });
        let sent = Sent { settle, ..Sent::default() };
        let step = json!({"action": "click", "x": 500, "y": 500});
        guard.settle_after(&step, None, &sent, &mut || Ok(()), &mut fake(vec![], 0, 0)).unwrap().unwrap()
    }

    #[test]
    fn looks_until_the_screen_rests() {
        let changed = settled(1, true);
        assert_eq!((changed.same, changed.at_first, changed.quiet, changed.previous), (false, false, 4, Some(3))); // the change is only near the pointer, so it looks four times
        let unchanged = settled(3, false);
        assert_eq!((unchanged.same, unchanged.at_first, unchanged.previous), (true, true, None));
        let look = json!({"action": "wait"});
        assert!(Guard::default().settle_after(&look, None, &Sent::default(), &mut || Ok(()), &mut fake(vec![], 0, 0)).unwrap().is_none());
    }

    #[test]
    fn an_unchanged_click_counts_as_sent_unless_the_person_stepped_in() {
        let step = json!({"action": "click", "x": 500, "y": 500});
        let after = settled(3, false);
        let sent = Sent { arrived: true, ..Sent::default() };
        let run = |still: Option<&mut dyn FnMut() -> Still>| Guard::default().arrival(&step, None, &sent, &after, None, still, &mut fake(vec![], 0, 0)).unwrap();
        let calm = run(None);
        assert_eq!((calm.landed, calm.sent, calm.disturbed), (true, true, false));
        let touched = run(Some(&mut || Still::Used));
        assert_eq!((touched.same, touched.sent, touched.used, touched.disturbed), (true, false, true, true));
    }

    #[test]
    fn a_key_pressed_after_our_click_holds_the_next_keys_back() {
        let step = json!({"action": "click", "x": 500, "y": 500});
        let next = json!({"action": "type", "text": "hi"});
        let mut after = settled(3, false);
        after.at = seen("a", true, 0);
        let sent = Sent { arrived: true, clicks: Some(0), strokes: Some(0), keys: Some(kind_of(&next)), ..Sent::default() };
        let run = |clicks: u64| {
            let mut guard = Guard::default();
            guard.observation = Some(Observation { frame: 3, map: vec![], listed: true, exact: false, focus: seen("a", false, 0), hands: None, app: None });
            let mut arrival = Arrival { unconfirmed: false, landed: true, same: true, sent: true, used: true, alone: false, disturbed: false };
            let got = guard.takeover(&step, Some(&next), &sent, &after, &mut arrival, None, &mut fake(vec![], 0, clicks)).unwrap();
            (got, guard)
        };
        let (got, guard) = run(0);
        assert!(got.lost && got.pressed && got.anew && !guard.unplaced && guard.unfinished);
        assert_eq!((guard.held.as_deref(), guard.looks), (Some("type"), 1));
        assert_eq!(guard.placed, Some((500, 500, after.done)));
        // They clicked too: they moved on, so that click is not asked for again.
        let (got, _) = run(1);
        assert!(got.lost && !got.pressed && !got.anew);
    }

    #[test]
    fn asks_again_only_while_the_person_stays() {
        let mut guard = Guard::default(); // a fresh guard
        let mut desk = fake(vec![None; 8], 0, 0); // no window is named, nobody touches anything
        let app = Some("notes.exe".to_string()); // the program the fake says is in front
        guard.observation = Some(Observation { frame: 3, map: vec![], listed: true, exact: false, focus: None, hands: Some(hands(0)), app });
        let step = json!({"action": "type", "text": "hi"});
        let redrawn = || Some(Redrawn { area: None, lively: false, pressed: false });
        assert_eq!(guard.ask_again(&step, &[], false, &mut desk), Ok(None)); // nothing was redrawn
        guard.redrawn = redrawn();
        let words = guard.ask_again(&step, &[], false, &mut desk).unwrap().unwrap(); // calm place
        assert!(words.starts_with("The screen changed") && words.contains("Click the box"));
        assert!(guard.unplaced && guard.skipped && guard.looks == 1);
        let stays = guard.stays(&mut desk); // typing starts here
        assert_eq!(stays.check(&mut desk), Ok(()));
        desk.clicks = 1; // the person clicks
        assert_eq!(stays.check(&mut desk), Err(TOOK_OVER));
        guard.redrawn = redrawn();
        assert_eq!(guard.ask_again(&step, &[], false, &mut desk), Ok(None)); // they moved on
    }
    #[test]
    fn a_chosen_control_becomes_one_click() {
        let (mut guard, mut desk) = (Guard::default(), fake(vec![], 0, 0)); // fresh
        assert!(!guard.observe(Some(4), true, false, &mut desk).is_empty()); // the list has names
        let name = guard.capture.as_ref().and_then(|c| c.refs.keys().next().cloned()).unwrap(); // one of them
        let plan = json!([{"action": "click_control", "ref": name, "effect": "none"}]); // the model picks it
        let bound = guard.bind(4, &plan, false, &mut desk).unwrap(); // tie it to the picture
        assert_eq!(bound.steps[0]["action"], "click"); // now an ordinary click
        assert!(guard.goal.is_some()); // remembered
        assert!(guard.bind(4, &plan, false, &mut desk).is_err()); // one answer per picture
        guard.end_goal(); // the step is over
        assert!(guard.goal.is_none()); // forgotten
    }

    #[test]
    fn a_window_behind_gets_only_a_button_outside_theirs() {
        let item = save(); // the button
        let click = json!({"action": "click", "x": item.x, "y": item.y}); // in its middle
        let observed = || Some(Observation { frame: 3, map: vec![], listed: true, exact: false, focus: None, hands: None, app: None }); // something was seen
        let mut guard = Guard { observation: observed(), ..Default::default() }; // fresh
        let screen = Rect { x: 0.0, y: 0.0, w: 2000.0, h: 1000.0 }; // the shared screen
        let away = Rect { x: 1000.0, y: 500.0, w: 900.0, h: 400.0 }; // their window, far from the button
        let raw = Raw { window: Some("theirs".into()), frame: Some(away), ..Raw::default() }; // who has the keyboard
        let mut desk = fake(vec![focused(Some(raw), Some(screen), None, hands(0))], 0, 0); // answered once
        let found = guard.background_button(&click, None, &mut desk).unwrap(); // found in the window behind
        assert!(found.at.is_some() && guard.background_window.as_deref() == Some("w")); // bound to it
        let mut unknown = fake(vec![None], 0, 0); // nobody knows their window
        assert!(matches!(guard.background_button(&click, None, &mut unknown), Err(STALE))); // refused
    }

    #[test]
    fn before_refuses_hovers_or_hands_over() {
        let mut guard = Guard::default(); // a fresh guard
        let mut desk = fake(vec![], 0, 0); // nobody touches anything
        guard.observation = Some(Observation { frame: 3, map: vec![], listed: true, exact: false, focus: None, hands: None, app: None }); // what was seen before
        let mut run = |step: Value| guard.before(&step, Review::Never, false, false, &mut |_| Ok(()), None, &mut desk); // one call
        assert!(matches!(run(json!({"action": "wait"})), Ok(Before::Nothing))); // waiting needs no look
        assert!(matches!(run(json!({"action": "move", "x": 500, "y": 500})), Ok(Before::Hover(true)))); // same picture
        assert!(matches!(run(json!({"action": "click", "x": 500, "y": 500})), Ok(Before::Send(r)) if r.frame == 3)); // still to be sent
    }

    #[test]
    fn after_runs_all_four_parts() {
        let mut guard = Guard::default(); // a fresh guard
        let mut desk = fake(vec![], 0, 0); // nobody touches anything
        guard.observation = Some(Observation { frame: 3, map: vec![], listed: true, exact: false, focus: seen("a", false, 0), hands: None, app: None }); // what was seen before
        let sent = Sent { arrived: true, clicks: Some(0), strokes: Some(0), ..Sent::default() }; // the click got there
        // Waiting changes nothing on the screen, so there are no words.
        let wait = json!({"action": "wait"});
        assert_eq!(guard.after(&wait, None, &sent, &mut || Ok(()), None, None, false, &mut desk).unwrap(), "");
        // A click that changed nothing is reported as unconfirmed.
        let click = json!({"action": "click", "x": 500, "y": 500});
        assert_eq!(guard.after(&click, None, &sent, &mut || Ok(()), None, None, false, &mut desk).unwrap(), UNCERTAIN_CLICK);
    }

    #[test]
    fn an_unchanged_last_click_is_unconfirmed_until_a_later_picture_shows_it() {
        let step = json!({"action": "click", "x": 500, "y": 500});
        let after = settled(3, false);
        let sent = Sent { arrived: true, clicks: Some(0), strokes: Some(0), ..Sent::default() };
        let mut guard = Guard::default();
        let mut desk = fake(vec![], 0, 0);
        let mut arrival = guard.arrival(&step, None, &sent, &after, None, None, &mut desk).unwrap();
        let takeover = guard.takeover(&step, None, &sent, &after, &mut arrival, None, &mut desk).unwrap();
        let words = guard.verdict(&step, None, &sent, &after, &arrival, &takeover, None, false, &mut desk).unwrap();
        assert_eq!((words.as_str(), guard.reason.as_deref()), (UNCERTAIN_CLICK, Some("click")));
        guard.notice(1, true, &mut desk); // the place clicked changed after all
        assert!(guard.reason.is_none() && !guard.unverified_click);
    }

    // Run the question part for one step on the fake desktop.
    fn ask_about(step: Value, mode: Review, slow: u64, changed: bool) -> Result<Option<Passed>, &'static str> {
        let mut check = |after: bool| if after && changed { Err(STALE) } else { Ok(()) };
        Guard::default().review(&step, Some(&save()), mode, false, false, None, &mut check, None, &mut fake(vec![], slow, 0))
    }

    #[test]
    fn bar_hover_and_quiet() {
        let near = json!({"action": "click", "x": 500, "y": 100});
        let far = json!({"action": "click", "x": 500, "y": 600});
        let mut desk = fake(vec![], 0, 0);
        assert!(under_bar(&near, None, &mut desk) && !under_bar(&far, None, &mut desk));
        assert!(under_bar(&json!({"action": "type"}), None, &mut desk)); // keys with no known place
        let guard = Guard { hovered: Some((500, 100, 7)), ..Default::default() };
        assert!(guard.hover_frame(&near) == Some(7) && guard.hover_frame(&far).is_none());
        // Quiet and quick, quiet but slow, and not quiet.
        assert_eq!(quiet_since(0, &mut desk), Ok(Some(true)));
        assert_eq!(quiet_since(0, &mut fake(vec![], 80, 0)), Ok(None));
        assert_eq!(quiet_since(0, &mut fake(vec![], 0, 1)), Ok(Some(false)));
    }

    #[test]
    fn a_busy_place_counts_only_if_its_still_parts_match() {
        let step = json!({"action": "click", "x": 500, "y": 500});
        let mut movement = Movement::new(Some(Click { x: 500.0, y: 500.0, longest: None }), (500.0, 500.0), None, None);
        let mut desk = fake(vec![], 0, 0);
        for i in 0..7 {
            movement.add(desk.picture(1 + i % 2).unwrap()); // something keeps blinking
        }
        let mut place = Watched { movement: Some((movement, false)), ordinary: true, ..Default::default() };
        let ask = |place: &Watched, now: u64, target: Option<&Item>, desk: &mut Fake| lively(place, &step, target, 1, now, None, desk);
        assert_eq!(ask(&place, 2, None, &mut desk), Ok(Some(true)));  // only the blinking differs
        assert_eq!(ask(&place, 3, None, &mut desk), Ok(Some(false))); // something new under the pointer
        assert_eq!(ask(&place, 2, Some(&save()), &mut desk), Ok(Some(true)));
        assert_eq!(ask(&place, 2, Some(&save()), &mut fake(vec![], 0, 1)), Ok(None)); // the app says it changed
        place.clicked = Some((500, 500, 0));
        assert_eq!(ask(&place, 2, None, &mut fake(vec![], 0, 1)), Ok(None)); // somebody did something
        place.movement = None;
        assert_eq!(ask(&place, 2, None, &mut desk), Ok(Some(false))); // never watched
    }

    #[test]
    fn watches_a_busy_place_once() {
        let click = json!({"action": "click", "x": 500, "y": 500});
        let mut check = |_: bool| Ok(());
        let mut video = fake(vec![], 0, 0);
        video.warm = Some(false); // the pictures take turns
        let mut place = Watched::default();
        assert_eq!(watch_place(&mut place, &click, None, None, &mut check, &mut video), Ok(true));
        assert!(place.movement.is_some());
        assert_eq!(watch_place(&mut place, &click, None, None, &mut check, &mut video), Ok(false)); // once only
        // A still screen is not a video.
        assert_eq!(watch_place(&mut Watched::default(), &click, None, None, &mut check, &mut fake(vec![], 0, 0)), Ok(false));
        // Keys into a whole window count only where we clicked ourselves.
        let typing = json!({"action": "type"});
        let window = KeyArea::Window(EVERYTHING);
        let mut place = Watched::default();
        assert_eq!(watch_place(&mut place, &typing, Some(&window), None, &mut check, &mut video), Ok(false));
        let mut place = Watched::default();
        assert_eq!(watch_place(&mut place, &typing, Some(&window), Some((500, 500, 1)), &mut check, &mut video), Ok(true));
        assert!(place.clicked.is_some());
    }

    #[test]
    fn one_extra_look_after_a_redraw() {
        let click = json!({"action": "click", "x": 500, "y": 500});
        let mut check = |_: bool| Ok(());
        let guard = Guard::default();
        let mut desk = fake(vec![], 0, 0);
        let watch = guard.watch_click(&mut desk).unwrap();
        let mut tried = false;
        assert_eq!(guard.painted(Some(&watch), &mut tried, &save(), 3, &click, &mut check, &mut desk), Ok(true));
        assert_eq!(guard.painted(Some(&watch), &mut tried, &save(), 3, &click, &mut check, &mut desk), Ok(false)); // once only
        // A picture that stays different does not pass, and a click by the person stops the step.
        assert_eq!(guard.painted(Some(&watch), &mut false, &save(), 1, &click, &mut check, &mut desk), Ok(false));
        desk.clicks = 1;
        assert_eq!(guard.still_same(&watch, &mut check, &mut desk), Err(STALE));
    }

    // A step that passed the questions, compared with the picture of this number.
    fn passed(frame: u64, seen: Option<Seen>) -> Passed {
        Passed { frame, seen, kind: None, allowed: None }
    }

    #[test]
    fn the_last_look_passes_only_an_unchanged_or_busy_place() {
        let click = json!({"action": "click", "x": 500, "y": 500});
        let mut check = |_: bool| Ok(());
        let mut guard = Guard::default();
        let mut still = fake(vec![], 0, 0);
        assert!(guard.look_again(&click, None, &passed(3, None), false, &mut check, &mut still).is_ok());
        // Something new under the pointer that stays there stops the step.
        assert!(matches!(guard.look_again(&click, None, &passed(1, None), false, &mut check, &mut still), Err(STALE)));
        assert!(guard.redrawn.as_ref().is_some_and(|r| !r.lively && !r.pressed));
        // A video beside the pointer does not.
        let mut video = fake(vec![], 0, 0);
        video.warm = Some(false);
        video.time = 100; // the first picture now differs from the old one only beside the pointer
        assert!(guard.look_again(&click, None, &passed(1, None), false, &mut check, &mut video).is_ok());
        // Keys that would now land in another window are not sent.
        let typing = json!({"action": "type"});
        let mut moved = fake(vec![seen("b", true, 0)], 0, 0);
        assert!(matches!(guard.look_again(&typing, None, &passed(3, seen("a", true, 0)), false, &mut check, &mut moved), Err(STALE)));
    }

    // A step ready to be sent, on "Save", compared with the picture of this number.
    fn ready_save(frame: u64) -> Ready {
        Ready { frame, target: Some(save()), exact: false, unique: true, focus: None, watch: None, verify: false, unanswered: false, place: Watched::default() }
    }

    #[test]
    fn the_recheck_lets_only_an_unchanged_step_go() {
        let click = json!({"action": "click", "x": 500, "y": 500});
        let mut check = |_: bool| Ok(());
        let mut guard = Guard::default();
        let mut desk = fake(vec![], 0, 0);
        assert_eq!(guard.recheck(&mut ready_save(3), &click, None, &mut check, &mut desk), Ok(()));
        // Something new under the pointer stops it.
        assert_eq!(guard.recheck(&mut ready_save(1), &click, None, &mut check, &mut desk), Err(STALE));
        assert!(guard.redrawn.as_ref().is_some_and(|r| !r.lively));
        // No answer from the app: the button's window must still have the keyboard.
        let window = save().window;
        let mut late = ready_save(3);
        late.unanswered = true;
        let mut same = fake(vec![seen(&window, false, 0)], 0, 0);
        assert_eq!(guard.recheck(&mut late, &click, None, &mut check, &mut same), Ok(()));
        let mut other = fake(vec![seen("somewhere else", false, 0)], 0, 0);
        assert_eq!(guard.recheck(&mut late, &click, None, &mut check, &mut other), Err(STALE));
        // The control changed (the fake says so once something was clicked).
        let mut clicked = fake(vec![], 0, 1);
        assert_eq!(guard.recheck(&mut ready_save(3), &click, None, &mut check, &mut clicked), Err(STALE));
    }

    #[test]
    fn rests_the_pointer_only_on_an_unchanged_spot() {
        let step = json!({"action": "click", "x": 500, "y": 500});
        let mut guard = Guard::default();
        let mut desk = fake(vec![], 0, 0);
        assert_eq!(guard.rest_hover(&step, false, &mut desk), Ok(()));
        assert_eq!(guard.hover_frame(&step), None);
        assert_eq!(guard.rest_hover(&step, true, &mut desk), Ok(()));
        assert_eq!(guard.hover_frame(&step), Some(3));
    }

    // Run the last part for a click in the middle of "Save", with these answers from the reader.
    fn press_save(answers: &[Press], background: bool) -> Result<Outcome, &'static str> {
        let item = save();
        let click = json!({"action": "click", "x": item.x, "y": item.y});
        let mut desk = fake(vec![], 0, 0);
        desk.presses = answers.to_vec();
        let mut guard = Guard::default();
        guard.observation = Some(Observation { frame: 3, map: Vec::new(), listed: true, exact: false, focus: None, hands: None, app: None });
        let settled = Settled { watch: None, tried: false, place: Watched::default() };
        guard.ready(&click, Some(&item), &passed(3, None), settled, background, &mut |_| Ok(()), None, &mut desk)
    }

    #[test]
    fn presses_once_and_never_guesses() {
        assert!(matches!(press_save(&[], false), Ok(Outcome::Pressed(_))));
        // Put there anew: the same button is found and pressed.
        assert!(matches!(press_save(&[Press::Changed], false), Ok(Outcome::Pressed(_))));
        assert!(matches!(press_save(&[Press::Changed, Press::Changed], false), Err(STALE)));
        assert!(matches!(press_save(&[Press::Pointer], false), Ok(Outcome::Send(r)) if r.verify && r.watch.is_some()));
        assert!(matches!(press_save(&[Press::Unsent], false), Ok(Outcome::Send(r)) if r.unanswered));
        assert!(matches!(press_save(&[Press::Unsent], true), Err(NEEDS_FOCUS)));
        assert!(matches!(press_save(&[Press::Unknown], false), Err(UNCONFIRMED)));
    }

    #[test]
    fn asks_before_a_click_and_checks_again_after_allow() {
        let click = json!({"action": "click", "x": 20, "y": 15});
        let passed = ask_about(click.clone(), Review::All, 0, false).unwrap().unwrap();
        assert!(passed.allowed.is_some() && passed.frame == 3);
        // Saying no, or a screen that changed while answering, stops the step.
        assert!(matches!(ask_about(click.clone(), Review::All, 1, false), Err(CANCELLED)));
        assert!(matches!(ask_about(click.clone(), Review::All, 0, true), Err(STALE)));
        // With questions off it passes without one.
        assert!(ask_about(click, Review::Never, 1, false).unwrap().unwrap().allowed.is_none());
        // A scroll needs no look at all.
        assert!(ask_about(json!({"action": "scroll", "dy": 100}), Review::All, 0, false).unwrap().is_none());
    }

    fn save() -> Item {
        Item { name: "Save".into(), role: "button".into(), left: 10.0, top: 10.0, w: 20.0, h: 10.0, x: 20, y: 15, unique: true,
            window: "w".into(), control: json!({"x": 100, "y": 50, "width": 41, "height": 20}), at: None }
    }

    #[test]
    fn picks_and_points_only_at_the_same_control() {
        let mut guard = Guard::default();
        assert_eq!(guard.select(&save(), &mut fake(vec![], 0, 0)), Ok(()));
        assert!(guard.observation.as_ref().is_some_and(|o| o.exact && o.frame == 3 && o.map.len() == 1));
        assert_eq!(guard.select(&save(), &mut fake(vec![], 0, 1)), Err(STALE)); // it changed
        let mut desk = fake(vec![], 0, 0);
        assert!(Guard::point("point to the Save button", "en", &mut desk));
        assert_eq!(desk.time, 120_060); // middle dot 120, 60
        assert!(!Guard::point("point to the Open button", "en", &mut desk));
        assert!(!Guard::point("point to the Save button", "en", &mut fake(vec![], 0, 1)));
    }

    #[test]
    fn observes_once_per_picture_and_hands_over_fresh_frames() {
        let mut desk = fake(vec![], 0, 0);
        let mut guard = Guard { newest: Some(4), lost: true, unverified_click: true, strayed: true, ..Guard::default() };
        assert_eq!(guard.observe(Some(4), false, false, &mut desk), ""); // not shared
        assert!(!guard.lost && !guard.strayed && !guard.unverified && !guard.unverified_click);
        assert!(guard.observation.as_ref().is_some_and(|o| o.map.len() == 1 && o.app.as_deref() == Some("notes.exe")));
        assert!(guard.capture.as_ref().is_some_and(|c| c.frame == 4 && !c.used && c.refs.is_empty()));
        assert!(!guard.observe(Some(5), true, false, &mut desk).is_empty()); // shared: a list for the model
        assert_eq!(guard.observe(None, true, false, &mut desk), "");
        assert!(guard.observation.is_none() && guard.capture.is_none() && desk.time == 999);
        guard.cached = Some((7, 1000));
        assert_eq!((guard.take_frame(1100), guard.take_frame(1100)), (Some(7), None)); // only once
        guard.cached = Some((8, 1000));
        assert_eq!(guard.take_frame(1180), None); // too old
    }

    #[test]
    fn a_slow_app_gets_one_more_second() {
        let waiting = |proof, as_was: bool| Guard { awaited: Some(Box::new(move |_, _| proof)), unverified: true, as_was: as_was.then(save), ..Guard::default() };
        let mut guard = waiting(Some(Proof::Here), false);
        let mut desk = fake(vec![], 0, 0);
        guard.late(&mut desk);
        assert!(!guard.uncertain() && desk.time == 120); // seen twice
        let mut guard = waiting(None, false);
        let mut desk = fake(vec![], 0, 0);
        guard.late(&mut desk);
        assert!(guard.uncertain() && desk.time == 1000); // gave up after a second
        let mut guard = waiting(Some(Proof::Certain), true);
        guard.late(&mut fake(vec![], 0, 1));
        assert!(guard.uncertain()); // the app says nothing changed
    }

    #[test]
    fn refuses_stale_steps_and_repeats() {
        let click = json!({"action": "click", "x": 20, "y": 15});
        let typing = json!({"action": "type", "text": "hi"});
        let mut guard = Guard::default();
        assert_eq!(guard.may_send(&click), Ok(()));
        assert_eq!(guard.may_send(&json!({"action": "click_control", "ref": "a"})), Err(STALE));
        guard.strayed = true;
        assert_eq!((guard.may_send(&typing), guard.may_send(&click)), (Err(WAITING), Ok(())));
        assert_eq!(guard.not_again(&click, Some(&save())), Ok(()));
        guard.retry = guard.attempt.clone(); // that click did nothing
        assert_eq!(guard.not_again(&click, Some(&save())), Err(NO_EFFECT));
        assert!(guard.blocked);
        guard.retry_point = Some(signature(&click, None));
        assert_eq!(guard.not_again(&click, None), Err(STALE)); // same place, redrawn
        let mut guard = Guard::default();
        guard.stalled.push(Stalled { attempt: None, point: None, action: "scroll".into(), direction: 1 });
        assert_eq!(guard.not_again(&json!({"action": "scroll", "dy": 3}), None), Err(NO_EFFECT));
        assert_eq!(guard.not_again(&json!({"action": "scroll", "dy": -3}), None), Ok(()));
    }

    #[test]
    fn a_later_picture_can_still_confirm_a_step() {
        let waiting = |proof| Guard { awaited: Some(Box::new(move |_, _| proof)), unverified: true, unclear: 2, ..Guard::default() };
        let mut guard = waiting(Some(Proof::Elsewhere));
        assert!(guard.doubtful() && guard.uncertain());
        guard.notice(1, true, &mut fake(vec![], 0, 0)); // a change somewhere else does not count
        assert!(guard.uncertain());
        let mut guard = waiting(Some(Proof::Here));
        guard.notice(1, false, &mut fake(vec![], 0, 0)); // the app says it failed
        assert!(guard.uncertain());
        guard.notice(1, true, &mut fake(vec![], 0, 0));
        assert!(!guard.uncertain() && !guard.doubtful() && guard.unclear == 2);
        let mut guard = waiting(Some(Proof::Certain));
        guard.notice(1, true, &mut fake(vec![], 0, 0));
        assert_eq!(guard.unclear, 0);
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