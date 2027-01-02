// The one sender: checks a step, sends it, then looks what happened. Follows Opensky's step loop
// (app/main.js, from guard.before to guard.after), MIT, see THIRD_PARTY.md.
// NOT here yet: opening programs, windows behind, drawing labels, screenshots, recording.
#![allow(dead_code)] // not used by the engine yet

use crate::skyguard::Rect; // a place on the screen
use crate::skyguardclass::{Before, Controls, Desk, Guard, Review, Sent}; // the safety check
use crate::skyreal::RealControls; // the real calls
use crate::{skyinput, skypress}; // real input
use serde_json::Value; // the step

const UNSUPPORTED: &str = "Islet cannot do that kind of step yet.";

// What sends the input. A test uses a fake one.
pub trait Input {
    fn click(&mut self, at: (i32, i32), right: bool, count: u32) -> Result<(), &'static str>;
    fn point(&mut self, at: (i32, i32));
    fn scroll(&mut self, dy: i32) -> Result<(), &'static str>;
    fn keys(&mut self, text: &str) -> Result<(), &'static str>;
    fn text(&mut self, text: &str, check: &mut dyn FnMut() -> Result<(), &'static str>) -> Result<(), &'static str>;
    fn open(&mut self, name: &str) -> Result<Option<String>, &'static str>; // gives the program expected in front
    fn copy(&mut self, part: Rect) -> Result<(), &'static str>; // a picture of that part goes on the clipboard
}

// The part of the screen a step names (x, y, w, h in thousandths), in real screen dots. None = not all four given.
fn part(step: &Value, screen: Rect) -> Option<Rect> {
    let get = |name: &str| step[name].as_f64().filter(|v| (0.0..=1000.0).contains(v)); // one number of the step
    let (x, y, w, h) = (get("x")?, get("y")?, get("w")?, get("h")?); // all four are needed
    let left = (screen.w * x / 1000.0).floor().min(screen.w - 1.0); // never past the right edge
    let top = (screen.h * y / 1000.0).floor().min(screen.h - 1.0); // never past the bottom edge
    let width = (screen.w * w / 1000.0).floor().max(1.0).min(screen.w - left); // at least one dot, inside the screen
    let height = (screen.h * h / 1000.0).floor().max(1.0).min(screen.h - top); // the same for the height
    Some(Rect { x: screen.x + left, y: screen.y + top, w: width, h: height }) // placed on the shared screen
}

// The real one.
pub struct RealInput;

impl Input for RealInput {
    fn open(&mut self, name: &str) -> Result<Option<String>, &'static str> {
        crate::skyopen::open(name)
    }
    fn copy(&mut self, part: Rect) -> Result<(), &'static str> {
        let failed = "The screenshot could not be copied."; // one message for every way it can fail
        std::thread::sleep(std::time::Duration::from_millis(55)); // let the card leave the screen first
        let mut frames = crate::skyframes::Frames::default(); // a fresh camera, full sharpness
        let number = frames.read(part).ok_or(failed)?; // take the picture
        let picture = frames.picture(number).ok_or(failed)?; // its dots
        crate::skyclipboard::copy_picture(picture).map_err(|_| failed) // put it on the clipboard
    }
    fn click(&mut self, at: (i32, i32), right: bool, count: u32) -> Result<(), &'static str> {
        crate::skyglide::to(at)?; // slower mouse, when it is on
        skyinput::click(at, right, count)
    }
    fn point(&mut self, at: (i32, i32)) {
        let _ = crate::skyglide::to(at); // only a hover: a broken-off glide does no harm
        skypress::put_back((at.0 as f64, at.1 as f64));
    }
    fn scroll(&mut self, dy: i32) -> Result<(), &'static str> {
        skyinput::scroll(dy)
    }
    fn keys(&mut self, text: &str) -> Result<(), &'static str> {
        skyinput::press_keys(text)
    }
    fn text(&mut self, text: &str, check: &mut dyn FnMut() -> Result<(), &'static str>) -> Result<(), &'static str> {
        skyinput::type_text(text, check)
    }
}

// A step's place (thousandths of the shared screen) in real screen dots. None = the step has no place.
fn spot(step: &Value, screen: Rect) -> Option<(i32, i32)> {
    let along = |name: &str, start: f64, length: f64| {
        let value = step[name].as_f64().filter(|v| (0.0..=1000.0).contains(v))?;
        Some((start + (value * length / 1000.0).floor().min(length - 1.0)) as i32) // never one past the edge
    };
    Some((along("x", screen.x, screen.w)?, along("y", screen.y, screen.h)?))
}

// Send one step's input. "check" runs between the parts of typed text.
fn deliver(step: &Value, screen: Rect, input: &mut impl Input, check: &mut dyn FnMut() -> Result<(), &'static str>) -> Result<(), &'static str> {
    let action = step["action"].as_str().unwrap_or("");
    let text = step["text"].as_str();
    match action {
        "click" | "click_control" | "double_click" | "right_click" => {
            let at = spot(step, screen).ok_or(UNSUPPORTED)?;
            input.click(at, action == "right_click", if action == "double_click" { 2 } else { 1 })
        }
        "move" => {
            input.point(spot(step, screen).ok_or(UNSUPPORTED)?);
            Ok(())
        }
        "scroll" => {
            let dy = step["dy"].as_f64().ok_or(UNSUPPORTED)?;
            input.point(spot(step, screen).ok_or(UNSUPPORTED)?); // the wheel goes to what is under the pointer
            input.scroll(dy.round() as i32)
        }
        "press" => input.keys(text.ok_or(UNSUPPORTED)?),
        "type" => input.text(text.ok_or(UNSUPPORTED)?, check),
        _ => Err(UNSUPPORTED),
    }
}

// One whole step. Returns the words for the model ("" = nothing to say). Call it off the main thread.
#[allow(clippy::too_many_arguments)]
pub fn step<D: Desk>(
    guard: &mut Guard,
    desk: &mut RealControls<D>,
    input: &mut impl Input,
    screen: Rect,
    step: &Value,
    more: Option<&Value>, // the step meant to follow
    mode: Review,         // how often the person wants to be asked
    check: &mut dyn FnMut(bool) -> Result<(), &'static str>, // is the step still wanted?
) -> Result<String, &'static str> {
    let action = step["action"].as_str().unwrap_or("").to_string();
    if !matches!(action.as_str(), "click" | "click_control" | "double_click" | "right_click" | "move" | "scroll" | "press" | "type" | "open" | "copy_region") {
        return Err(UNSUPPORTED); // refuse before anyone is asked
    }
    let keys = more.and_then(|m| m["action"].as_str()).filter(|a| matches!(*a, "type" | "press")).map(str::to_string);
    let before = guard.before(step, mode, false, false, check, None, desk)?;
    // A screenshot for the person presses nothing, so there is no change to wait for afterwards.
    if action == "copy_region" {
        check(false)?; // still wanted after the card?
        input.copy(part(step, screen).ok_or(UNSUPPORTED)?)?; // take it and copy it
        return Ok("Screenshot copied".to_string()); // what the model is told
    }
    // The scroll check needs to know where the wheel is turned.
    desk.wheel = None;
    if action == "scroll" {
        desk.wheel = step["x"].as_f64().zip(step["y"].as_f64()).map(|(x, y)| (x, y, None));
    }
    let mut sent = Sent { arrived: true, settle: true, keys, scroll: desk.wheel.is_some(), ..Sent::default() };
    let mut target = None;
    desk.expected = None; // only "open" names a program to wait for
    if action == "open" {
        sent.window = desk.in_front(); // to see if another window took its place
        sent.there = crate::skyopen::there(step["text"].as_str().unwrap_or(""), desk.front_app().as_deref());
    }
    match before {
        // Only the pointer moves: nothing changes, so there is nothing to look for afterwards.
        Before::Hover(_) => {
            deliver(step, screen, input, &mut || check(false))?;
            return Ok(String::new());
        }
        // The app already took the press.
        Before::Pressed(hands) => {
            (sent.handed, sent.clicks, sent.strokes) = (true, hands.clicks, hands.strokes);
            sent.at = Some(desk.now());
            desk.wait(55);
        }
        other => {
            if let Before::Send(mut ready) = other {
                // Opensky takes this last picture check only before a mouse click: a blinking cursor would fail a key press.
                if action.contains("click") {
                    guard.recheck(&mut ready, step, None, check, desk)?;
                }
                target = ready.target;
            }
            let stays = guard.stays(desk); // a click of theirs while typing stops it
            let hands = desk.hands();
            (sent.clicks, sent.strokes) = (hands.clicks, hands.strokes);
            sent.own_clicks = u64::from(action.contains("click")); // Windows counts a double click once
            check(false)?; // the last look before the input
            // Keys go to whatever is in front, so it must still be the same window, also between typed parts.
            let front = if matches!(action.as_str(), "type" | "press") { desk.in_front() } else { None };
            if action == "open" {
                desk.expected = input.open(step["text"].as_str().ok_or(UNSUPPORTED)?)?; // nothing is clicked or typed
                desk.wait(220); // give it a moment to start
            } else { deliver(step, screen, input, &mut || {
                check(false)?;
                if front.is_some() && crate::skycontrols::in_front() != front {
                    return Err(crate::skyguard::STALE);
                }
                stays.check(desk)
            })?; }
            sent.at = Some(desk.now());
            // Remember typed words for later questions, but never a password.
            if let (true, Some(text)) = (action == "type", step["text"].as_str()) {
                if !crate::skyreal::may_be_password() {
                    let (app, window, now) = (desk.front_app(), desk.window_now().unwrap_or_default(), desk.now());
                    guard.wrote(text, app.as_deref(), window, now);
                }
            }
        }
    }
    guard.after(step, more, &sent, &mut || check(false), None, target.as_ref(), false, desk)
}

// Checks run by "cargo test skysend". The input is fake: nothing is pressed.
#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_part_stays_on_its_screen() {
        let screen = Rect { x: 100.0, y: 0.0, w: 2000.0, h: 1000.0 }; // a second monitor
        let found = part(&json!({ "x": 500, "y": 500, "w": 1000, "h": 0 }), screen).unwrap(); // too wide, no height
        assert_eq!((found.x, found.y, found.w, found.h), (1100.0, 500.0, 1000.0, 1.0)); // cut at the edge, one dot high
        assert!(part(&json!({ "x": 1, "y": 1 }), screen).is_none()); // no size, no picture
    }

    // Writes down what it was asked to send.
    #[derive(Default)]
    struct Fake(Vec<String>);

    impl Input for Fake {
        fn open(&mut self, name: &str) -> Result<Option<String>, &'static str> {
            self.0.push(format!("open {name}"));
            Ok(None)
        }
        fn copy(&mut self, part: Rect) -> Result<(), &'static str> {
            self.0.push(format!("copy {} {} {} {}", part.x, part.y, part.w, part.h)); // only written down
            Ok(())
        }
        fn click(&mut self, at: (i32, i32), right: bool, count: u32) -> Result<(), &'static str> {
            self.0.push(format!("click {at:?} {right} {count}"));
            Ok(())
        }
        fn point(&mut self, at: (i32, i32)) {
            self.0.push(format!("point {at:?}"));
        }
        fn scroll(&mut self, dy: i32) -> Result<(), &'static str> {
            self.0.push(format!("scroll {dy}"));
            Ok(())
        }
        fn keys(&mut self, text: &str) -> Result<(), &'static str> {
            self.0.push(format!("keys {text}"));
            Ok(())
        }
        fn text(&mut self, text: &str, check: &mut dyn FnMut() -> Result<(), &'static str>) -> Result<(), &'static str> {
            check()?;
            self.0.push(format!("text {text}"));
            Ok(())
        }
    }

    #[test]
    fn each_step_sends_its_own_input() {
        let screen = Rect { x: 100.0, y: 0.0, w: 2000.0, h: 1000.0 };
        let mut input = Fake::default();
        for step in [
            json!({"action": "double_click", "x": 500, "y": 1000}),
            json!({"action": "scroll", "x": 0, "y": 0, "dy": 300}),
            json!({"action": "press", "text": "ctrl+s"}),
            json!({"action": "type", "text": "hi"}),
        ] {
            assert_eq!(deliver(&step, screen, &mut input, &mut || Ok(())), Ok(()));
        }
        assert_eq!(input.0, ["click (1100, 999) false 2", "point (100, 0)", "scroll 300", "keys ctrl+s", "text hi"]);
    }

    #[test]
    fn sends_nothing_when_unsure() {
        let screen = Rect { x: 0.0, y: 0.0, w: 1000.0, h: 1000.0 };
        let mut input = Fake::default();
        for step in [json!({"action": "open", "text": "x"}), json!({"action": "click"}), json!({"action": "click", "x": 2000, "y": 1})] {
            assert_eq!(deliver(&step, screen, &mut input, &mut || Ok(())), Err(UNSUPPORTED));
        }
        assert_eq!(deliver(&json!({"action": "type", "text": "a"}), screen, &mut input, &mut || Err("stop")), Err("stop"));
        assert!(input.0.is_empty());
    }
}
