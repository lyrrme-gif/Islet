// The real "Controls" of the safety check: every call it makes, put together from the parts.
// The calls follow Opensky (app/main.js, where the Guard is set up), MIT, see THIRD_PARTY.md.
#![allow(dead_code)] // not used by the engine yet

use crate::skyframes::Frames; // the pictures of this request
use crate::skyguard::{Rect, STALE}; // a place on the screen, and "the target changed"
use crate::skyguardclass::{Allowed, ClickWatch, Controls, Desk, Hands, Press, Question, Seen, STOPPED}; // what the safety check asks for
use crate::skymap::Item; // one control of the list
use crate::skyscroll::{compare, Wheel}; // did the page scroll?
use crate::{skycontrols, skypress}; // looking, and pressing
use serde_json::Value; // the step and window records
use std::time::{Duration, Instant}; // "a moment ago"

const BAR_GONE: Duration = Duration::from_millis(1000); // how long a closed card can still be in a picture

// What only the app around the safety check can do.
pub struct Host {
    pub ask: Box<dyn FnMut(&str, bool) -> bool>, // show the Allow card: words, and "this could cost something"
    pub island: Box<dyn FnMut() -> Option<Rect>>, // where the island is now, in thousandths of the screen
    pub secret: Box<dyn FnMut() -> bool>,        // may the box with the keyboard hold a password? True when unsure
}

// One request's Controls.
pub struct RealControls<D: Desk> {
    desk: D,                          // keyboard, counts, waiting, Stop, time
    frames: Frames,                   // pictures
    screen: Rect,                     // the screen the pictures show, in real dots
    host: Host,                       // the Allow card and the island
    bar: Option<(Rect, Instant)>,     // where the card was, and when it closed
    pub wheel: Option<(f64, f64, Option<(f64, f64)>)>, // set by the sender: where it scrolled, and where the mouse rests
    pub expected: Option<String>,     // set by the sender: the program it opened
}

// Host.secret for real: is the box with the keyboard a password box? When Windows cannot tell, yes.
pub fn may_be_password() -> bool {
    std::thread::spawn(|| unsafe {
        let automation = crate::screencontrols::start().ok()?;
        automation.GetFocusedElement().ok()?.CurrentIsPassword().ok().map(|secret| secret.as_bool())
    })
    .join()
    .ok()
    .flatten()
    .unwrap_or(true)
}

// The sentence on the card.
fn card_words(question: &Question, hide: bool) -> String {
    let action = question.step["action"].as_str().unwrap_or("");
    let name = question.item.map(|item| item.name.as_str()).filter(|name| !name.is_empty());
    let mut words = if action == "type" {
        match question.words.as_str() {
            "" => "Type text".to_string(),
            _ if hide => "Type hidden text".to_string(),
            text => format!("Type \u{201c}{text}\u{201d}"),
        }
    } else if action == "press" {
        format!("Press the {} key", question.step["text"].as_str().unwrap_or("?"))
    } else {
        let verb = if action.contains("click") { "Click" } else { action };
        match name {
            Some(name) => format!("{verb} \u{201c}{name}\u{201d}"),
            None => format!("{verb} on the screen"),
        }
    };
    if let Some(app) = &question.app {
        words = format!("{words} in {app}");
    }
    format!("{words}?")
}

impl<D: Desk> RealControls<D> {
    pub fn new(desk: D, screen: Rect, host: Host) -> Self {
        RealControls { desk, frames: Frames::default(), screen, host, bar: None, wheel: None, expected: None }
    }
}

// The keyboard and clock part is the desk's job.
impl<D: Desk> Desk for RealControls<D> {
    fn follow(&mut self, screen: Rect) {
        self.screen = screen; // pictures and places are about this monitor now
        self.bar = None; // the old card place means nothing here
        self.desk.follow(screen);
    }
    fn ask(&mut self) -> Option<Seen> {
        self.desk.ask()
    }
    fn warm(&mut self) -> Option<bool> {
        self.desk.warm()
    }
    fn wait(&mut self, ms: u64) {
        self.desk.wait(ms)
    }
    fn stopped(&self) -> bool {
        self.desk.stopped()
    }
    fn now(&self) -> u64 {
        self.desk.now()
    }
    fn hands(&mut self) -> Hands {
        self.desk.hands()
    }
}

impl<D: Desk> Controls for RealControls<D> {
    fn bounds(&mut self) -> Option<Rect> {
        Some(self.screen) // the shared screen, in dots
    }
    // Read the window at that dot without raising it.
    fn list_at(&mut self, at: (i64, i64)) -> Vec<Item> {
        skycontrols::list_at(self.screen, at)
    }
    fn pressed(&mut self, since: u64) -> bool {
        skycontrols::pressed(since)
    }
    fn put_back(&mut self, mouse: (f64, f64)) -> bool {
        skypress::put_back(mouse)
    }
    fn in_front(&mut self) -> Option<String> {
        skycontrols::in_front()
    }
    fn lag(&self) -> u64 {
        skycontrols::LAG
    }
    fn picture(&self, frame: u64) -> Option<&crate::skypatch::Picture> {
        self.frames.picture(frame)
    }
    fn bar_was(&mut self) -> Option<Rect> {
        self.bar.filter(|(_, closed)| closed.elapsed() < BAR_GONE).map(|(place, _)| place)
    }
    fn untouched(&mut self, since: u64) -> bool {
        skycontrols::untouched(since)
    }
    fn matches(&mut self, item: &Item) -> bool {
        skycontrols::matches(item)
    }
    fn read(&mut self) -> Option<u64> {
        self.frames.read(self.screen)
    }
    fn list_named(&mut self) -> Vec<Item> {
        skycontrols::list(self.screen, true)
    }
    fn list(&mut self, named: bool) -> Vec<Item> {
        skycontrols::list(self.screen, named)
    }
    // Every read is a fresh walk on its own thread, so nothing stays open.
    fn close(&mut self) {}
    fn front_app(&mut self) -> Option<String> {
        skycontrols::front_app()
    }
    fn still_as_was(&mut self, item: &Item) -> bool {
        skycontrols::still_as_was(item)
    }
    // Only numbered choices draw labels, and those are not built yet.
    fn show_label(&mut self, _text: &str, _at: (i64, i64), _dot: (i64, i64)) {}
    fn window_now(&mut self) -> Option<Value> {
        skycontrols::window_now()
    }

    fn approve(&mut self, question: &Question) -> Option<Allowed> {
        let hide = !question.words.is_empty() && (self.host.secret)();
        let words = card_words(question, hide);
        let before = self.desk.hands().clicks;
        let yes = (self.host.ask)(&words, question.strict || question.kind.is_some());
        // The card has just closed but the island has not shrunk yet: remember where it was.
        self.bar = (self.host.island)().map(|place| (place, Instant::now()));
        let after = self.desk.hands().clicks;
        // The one click on Allow is ours, not the person taking over. Key presses are never excused.
        let clicks = match (before, after) {
            (Some(before), Some(after)) => after.saturating_sub(before).min(1),
            _ => 0,
        };
        yes.then_some(Allowed { clicks, strokes: 0 })
    }

    fn longest(&self) -> Option<f64> {
        Some(skycontrols::longest(self.screen))
    }

    fn scroll_changed(&mut self, before: u64, after: u64, dy: f64) -> Option<bool> {
        let Some((x, y, mouse)) = self.wheel else { return Some(false) };
        let (Some(a), Some(b)) = (self.frames.picture(before), self.frames.picture(after)) else { return Some(false) };
        compare(a, b, Wheel { x, y, dy, mouse })
    }

    fn at_app(&mut self) -> Option<bool> {
        skycontrols::at_app(self.expected.as_deref())
    }

    fn press(&mut self, item: &Item, watch: Option<&ClickWatch>, check: &mut dyn FnMut(bool) -> Result<(), &'static str>) -> Result<Press, &'static str> {
        // A direct press moves no pointer, so with "Slower mouse" it travels there first, to be seen.
        crate::skyglide::to(crate::skyglide::dots((self.screen.x, self.screen.y, self.screen.w, self.screen.h), item.x as f64, item.y as f64))?;
        let desk = &mut self.desk;
        skypress::press(item, &mut || {
            if desk.stopped() {
                return Err(STOPPED);
            }
            check(false)?;
            match watch {
                Some(watch) if !watch.holds(skycontrols::in_front().as_deref(), desk.hands()) => Err(STALE),
                _ => Ok(()),
            }
        })
    }
}

// Checks run by "cargo test skyreal".
#[cfg(test)]
mod tests {
    use super::*;
    use crate::skydesk::RealDesk; // with a fake keyboard
    use crate::skyhands::Counter;
    use serde_json::json;
    use std::{cell::RefCell, rc::Rc};

    #[test]
    fn the_card_says_what_will_happen_and_the_allow_click_is_excused() {
        let screen = Rect { x: 0.0, y: 0.0, w: 1000.0, h: 1000.0 };
        let button = Rc::new(std::cell::Cell::new(0i16)); // the fake left mouse button
        let asked = Rc::new(RefCell::new(Vec::new()));
        let (mouse, said, clicked) = (button.clone(), asked.clone(), button.clone());
        let desk = RealDesk::new(Counter::new(move |key| if key == 1 { mouse.replace(0) } else { 0 }), || None, screen, Default::default());
        let host = Host {
            ask: Box::new(move |words, danger| {
                said.borrow_mut().push((words.to_string(), danger));
                clicked.set(1); // the person clicks Allow
                true
            }),
            island: Box::new(move || Some(screen)),
            secret: Box::new(|| true),
        };
        let mut controls = RealControls::new(desk, screen, host);
        assert!(controls.bar_was().is_none());
        let step = json!({ "action": "type", "text": "x" });
        let question = Question { step: &step, item: None, kind: None, app: Some("notepad.exe".into()), words: "my secret".into(), strict: false, frame: 1 };
        assert_eq!(controls.approve(&question), Some(Allowed { clicks: 1, strokes: 0 }));
        assert_eq!(asked.borrow()[0], ("Type hidden text in notepad.exe?".to_string(), false));
        assert!(controls.bar_was().is_some());
        assert_eq!(controls.scroll_changed(1, 2, 100.0), Some(false)); // nothing was scrolled
        let click = json!({ "action": "click" });
        let question = Question { step: &click, item: None, kind: Some("pay"), app: None, words: String::new(), strict: false, frame: 1 };
        assert_eq!(card_words(&question, false), "Click on the screen?");
    }
}
