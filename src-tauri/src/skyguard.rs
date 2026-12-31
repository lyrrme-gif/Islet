// skyguard.rs: the small helpers of the safety check. A Rust translation of lines 1-196 of Opensky's app/controls/guard.js, MIT, licence notice in THIRD_PARTY.md.
// The Guard itself (line 197 on) is not ported yet, and nothing uses this file yet.
#![allow(dead_code)] // used once the Guard is here

use crate::skyplan::next_look; // how many steps may run before a new picture
use regex::Regex; // text patterns
use serde_json::{json, Value}; // a step arrives as JSON
use std::sync::LazyLock; // build once

// What the model is told after a step.
pub const UNCERTAIN: &str = "No visible change. Inspect the next image. Do not repeat this input or assume it worked.";
pub const UNCERTAIN_CLICK: &str = "No visible change near the click. Inspect the new image for effects elsewhere. Do not repeat the click or assume it worked.";
pub const NEARBY: &str = "The window changed, but not near the click. Check in the new image whether the click did that before you decide what comes next.";
pub const ELSEWHERE: &str = "Something else may have the keyboard now. Inspect the new image before continuing.";
pub const CHANGED: &str = "The screen changed. Check the result in the new image before continuing.";
// Said to the person when the run stops.
pub const STALE: &str = "Paused — The target changed. Ask again.";
pub const NEEDS_FOCUS: &str = "Paused — Click the window on the shared screen, then carry on.";
// An answer this late (ms) may be about a control that wasn't chosen yet when the picture was taken.
pub const LATE: u64 = 400;
// This many scrolls in a row can change what's there without a clear direction.
pub const MOST_UNCLEAR: usize = 5;

// Keys that only move around.
static SAFE_KEY: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^(?:tab|shift\+tab|escape|left|right|up|down|home|end|pageup|pagedown|primary\+[lfta=\-1-9]|ctrl\+(?:shift\+)?tab)$").unwrap());

// A text field of a step, or "" when it is missing.
fn word<'a>(step: &'a Value, name: &str) -> &'a str {
    step[name].as_str().unwrap_or("")
}

// Is this a plain click in the middle of a button? (x, y) is the button's middle; "pressable" comes from the control map.
pub fn center_button(step: &Value, pressable: bool, x: f64, y: f64) -> bool {
    let near = |name: &str, middle: f64| step[name].as_f64().is_some_and(|v| (v - middle).abs() <= 1.0); // within 1
    word(step, "action") == "click" && pressable && near("x", x) && near("y", y)
}

// Only a plain click has a predictable effect on these controls. Gives the state to expect afterwards.
pub fn expected_state(step: &Value, role: &str, state: Option<bool>) -> Option<bool> {
    let on = state?; // no state, no guess
    if word(step, "action") != "click" {
        return None;
    }
    match role {
        "radio" | "tab" => Some(true), // stays selected
        "checkbox" | "switch" | "menuitem" => Some(!on), // flips
        _ => None,
    }
}

// Must this step be checked first? A control's name comes from the other app and cannot show what was meant.
pub fn needs_review(step: &Value) -> bool {
    let action = word(step, "action");
    if action.contains("click") {
        return true; // every kind of click
    }
    if action == "press" {
        return !SAFE_KEY.is_match(word(step, "text")); // unknown keys
    }
    ["record", "copy_region", "type"].contains(&action)
}

// Only the steps before the next picture is needed, and what to say about the rest.
pub fn up_to_next_look(steps: &[Value]) -> (&[Value], Option<String>) {
    let end = next_look(steps);
    if end == steps.len() {
        return (steps, None); // all of them
    }
    let note = format!("Step {} and later were not sent. A click needs a picture from after the last change. Inspect the new image and decide about the rest again.", end + 1);
    (&steps[..end], Some(note))
}

// What a step did, so the same try is not made twice.
#[derive(Clone, Debug, PartialEq)]
pub enum Signature {
    At { action: String, x: f64, y: f64 }, // a click on no known control
    Text(String),                          // everything else, written as a list
}

// "item" is the clicked control, as (window, control id), when there is one.
pub fn signature(step: &Value, item: Option<(&Value, &Value)>) -> Signature {
    let action = word(step, "action");
    if action.contains("click") {
        return match (item, step["x"].as_f64(), step["y"].as_f64()) {
            (Some((window, id)), _, _) => Signature::Text(json!([action, window, id]).to_string()), // that control
            (None, Some(x), Some(y)) => Signature::At { action: action.to_string(), x, y }, // that place
            _ => Signature::Text(json!([action]).to_string()), // no place known
        };
    }
    let what = if action == "scroll" { &step["dy"] } else { &step["text"] }; // how far, or which text
    Signature::Text(json!([action, what]).to_string())
}

// Is this the same try again? Two places count as the same when less than 5 apart.
pub fn repeats(attempt: &Signature, retry: Option<&Signature>) -> bool {
    match (attempt, retry) {
        (Signature::At { action, x, y }, Some(Signature::At { action: a, x: rx, y: ry })) => action == a && (x - rx).abs() < 5.0 && (y - ry).abs() < 5.0,
        _ => retry == Some(attempt),
    }
}

// The plain click at the same place.
pub fn as_click(step: &Value) -> Value {
    json!({ "action": "click", "x": step["x"], "y": step["y"] })
}

// A place on the screen, in thousandths of the screen like a step.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub x: f64, // left
    pub y: f64, // top
    pub w: f64, // width
    pub h: f64, // height
}
// The whole screen.
pub const EVERYTHING: Rect = Rect { x: 0.0, y: 0.0, w: 1000.0, h: 1000.0 };

// Turn screen dots into thousandths. "bounds" is the screen in dots.
pub fn place(dots: Rect, bounds: Rect) -> Rect {
    Rect {
        x: (dots.x - bounds.x) * 1000.0 / bounds.w,
        y: (dots.y - bounds.y) * 1000.0 / bounds.h,
        w: dots.w * 1000.0 / bounds.w,
        h: dots.h * 1000.0 / bounds.h,
    }
}

// Has it stayed put? Less than a thousandth is rounding.
pub fn still(a: Option<Rect>, b: Option<Rect>) -> bool {
    match (a, b) {
        (Some(a), Some(b)) => [a.x - b.x, a.y - b.y, a.w - b.w, a.h - b.h].iter().all(|d| d.abs() < 1.0),
        _ => false,
    }
}

// The part of "a" that can be seen inside "b".
pub fn overlap(a: Option<Rect>, b: Option<Rect>) -> Option<Rect> {
    let (a, b) = (a?, b?);
    let x = a.x.max(b.x).max(0.0); // left edge of the shared part
    let y = a.y.max(b.y).max(0.0); // top edge
    let w = (a.x + a.w).min(b.x + b.w).min(1000.0) - x; // its width
    let h = (a.y + a.h).min(b.y + b.h).min(1000.0) - y; // its height
    (w > 0.0 && h > 0.0).then_some(Rect { x, y, w, h })
}

// What has the keyboard.
#[derive(Clone, Debug, Default)]
pub struct Focus {
    pub window: Option<String>,        // the window's name tag
    pub source: Option<String>,        // or the screen-share's name tag
    pub field: Option<(String, Rect)>, // the box that takes the keys: its id and place
    pub frame: Option<Rect>,           // the window's place
}

// The same window? One shared, non-empty name tag is enough.
pub fn same_window(a: &Focus, b: &Focus) -> bool {
    let same = |x: &Option<String>, y: &Option<String>| x.as_deref().is_some_and(|x| !x.is_empty()) && x == y;
    same(&a.window, &b.window) || same(&a.source, &b.source)
}

// An editor can name only the spot at its cursor instead of the whole box.
pub fn tiny(area: Option<Rect>) -> bool {
    area.is_some_and(|a| a.w < 10.0 || a.h < 6.0)
}

// What has to look the same before keys are sent.
#[derive(Clone, Debug, PartialEq)]
pub enum KeyArea {
    Screen,              // the whole screen (also when the system couldn't say)
    Elsewhere,           // keys would now go somewhere else: nothing may be sent
    Field(Option<Rect>), // the box that gets them
    Window(Rect),        // its whole window
}

// "touched" = the person did something in between.
pub fn key_area(seen: Option<&Focus>, now: Option<&Focus>, touched: bool) -> KeyArea {
    let (Some(seen), Some(now)) = (seen, now) else { return KeyArea::Screen };
    if !same_window(seen, now) {
        return KeyArea::Elsewhere;
    }
    if let (Some((id, at)), Some((now_id, now_at))) = (&seen.field, &now.field) {
        if id != now_id || !still(Some(*at), Some(*now_at)) {
            return KeyArea::Elsewhere; // another box, or it moved
        }
        let frame = seen.frame.unwrap_or(EVERYTHING);
        let area = overlap(Some(*at), Some(frame));
        // A browser can name the whole page for a moment: that says too little, so the window counts.
        // So it does after the person did something, and for the spot at a cursor.
        if !touched && !tiny(area) && area.is_none_or(|a| a.w * a.h <= frame.w * frame.h / 2.0) {
            return KeyArea::Field(area);
        }
    }
    let (Some(a), Some(b)) = (seen.frame, now.frame) else { return KeyArea::Screen };
    if !still(Some(a), Some(b)) {
        return KeyArea::Elsewhere; // the window moved
    }
    overlap(Some(a), Some(EVERYTHING)).map_or(KeyArea::Screen, KeyArea::Window)
}

// Is the point inside? The right and bottom edges are outside.
pub fn contains(area: Rect, x: f64, y: f64) -> bool {
    x >= area.x && x < area.x + area.w && y >= area.y && y < area.y + area.h
}
// Is the whole box on the screen?
pub fn within(area: Rect) -> bool {
    area.x >= 0.0 && area.y >= 0.0 && area.x + area.w <= 1000.0 && area.y + area.h <= 1000.0
}
// Does "area" cover more than half of "whole"?
pub fn mostly(area: Option<Rect>, whole: Rect) -> bool {
    area.is_some_and(|a| 2.0 * a.w * a.h > whole.w * whole.h)
}

// Where the keys go in a window, or None if only the window tells. A text box can be scrolled out of view.
pub fn keys_at(area: Rect, window: Rect) -> Option<Rect> {
    let x = area.x.max(window.x);
    let y = area.y.max(window.y);
    let w = (area.x + area.w).min(window.x + window.w) - x;
    let h = (area.y + area.h).min(window.y + window.h) - y;
    let seen = (w > 0.0 && h > 0.0).then_some(Rect { x, y, w, h });
    if mostly(seen, window) { None } else { seen }
}

// Do the keys clearly go to another window or box than before?
pub fn left(from: Option<&Focus>, to: Option<&Focus>) -> bool {
    let (Some(from), Some(to)) = (from, to) else { return false };
    !same_window(from, to) || matches!((&from.field, &to.field), (Some(a), Some(b)) if a.0 != b.0)
}

// A spreadsheet edits a cell in a box of its own, right on top of the cell: that is not "elsewhere".
pub fn elsewhere_now(from: Option<&Focus>, to: Option<&Focus>) -> bool {
    let (Some(a), Some(b)) = (from, to) else { return false };
    let at = |f: &Focus| f.field.as_ref().map(|field| field.1); // the box's place
    left(from, to) && (!same_window(a, b) || overlap(at(a), at(b)).is_none())
}

// Typing or key presses.
pub fn keys(step: &Value) -> bool {
    matches!(word(step, "action"), "type" | "press")
}
// Which kind of step: each key counts as its own kind.
pub fn kind_of(step: &Value) -> String {
    match word(step, "action") {
        "press" => format!("press {}", word(step, "text").trim().to_lowercase()),
        action => action.to_string(),
    }
}
// Said when nobody knows where the keys would go. "one_step" = the model can only send one step at a time.
pub fn click_first(step: &Value, one_step: bool) -> String {
    if word(step, "action") == "press" {
        let end = if one_step { ". Press them after that." } else { ", in the same call." };
        format!("Which window has the keyboard is not known now, even if one looks active. Use a visible button instead of the keys, or click the box they are for first{end}")
    } else {
        let end = if one_step { ". Type after that." } else { ", in the same call as the text." };
        format!("Which box has the keyboard is not known now, even if one looks selected. Click the box where the text belongs first{end}")
    }
}

// Checks run by "cargo test skyguard".
#[cfg(test)]
mod tests {
    use super::*;
    // A short way to make a box.
    fn r(x: f64, y: f64, w: f64, h: f64) -> Rect { Rect { x, y, w, h } }

    #[test]
    fn what_needs_a_look() {
        for step in [json!({"action":"click"}), json!({"action":"click_control"}), json!({"action":"press","text":"enter"}), json!({"action":"press","text":"primary+w"}), json!({"action":"type","text":"a"})] {
            assert!(needs_review(&step), "{step}");
        }
        for step in [json!({"action":"press","text":"Tab"}), json!({"action":"press","text":"ctrl+shift+tab"}), json!({"action":"scroll","dy":100})] {
            assert!(!needs_review(&step), "{step}");
        }
    }

    #[test]
    fn same_try_twice() {
        let click = |x: f64| signature(&json!({"action":"click","x":x,"y":10}), None);
        assert!(repeats(&click(10.0), Some(&click(14.0))));
        assert!(!repeats(&click(10.0), Some(&click(15.0))));
        assert!(!repeats(&click(10.0), None));
        let scroll = signature(&json!({"action":"scroll","dy":100}), None);
        assert!(repeats(&scroll, Some(&scroll.clone())));
    }

    #[test]
    fn where_keys_go() {
        let a = Focus { window: Some("1".into()), source: None, field: Some(("f".into(), r(100.0, 100.0, 200.0, 40.0))), frame: Some(r(0.0, 0.0, 800.0, 800.0)) };
        assert_eq!(key_area(Some(&a), Some(&a), false), KeyArea::Field(Some(r(100.0, 100.0, 200.0, 40.0))));
        assert_eq!(key_area(Some(&a), Some(&a), true), KeyArea::Window(r(0.0, 0.0, 800.0, 800.0)));
        assert_eq!(key_area(None, Some(&a), false), KeyArea::Screen);
        let other = Focus { window: Some("2".into()), ..a.clone() };
        assert_eq!(key_area(Some(&a), Some(&other), false), KeyArea::Elsewhere);
        assert!(elsewhere_now(Some(&a), Some(&other)));
        let cell = Focus { field: Some(("g".into(), r(110.0, 110.0, 50.0, 20.0))), ..a.clone() };
        assert!(left(Some(&a), Some(&cell)) && !elsewhere_now(Some(&a), Some(&cell)));
    }

    #[test]
    fn boxes() {
        assert_eq!(place(r(960.0, 540.0, 192.0, 108.0), r(0.0, 0.0, 1920.0, 1080.0)), r(500.0, 500.0, 100.0, 100.0));
        assert!(contains(r(0.0, 0.0, 10.0, 10.0), 0.0, 0.0) && !contains(r(0.0, 0.0, 10.0, 10.0), 10.0, 0.0));
        assert_eq!(keys_at(r(0.0, 0.0, 500.0, 2000.0), r(0.0, 0.0, 500.0, 500.0)), None);
        assert!(within(EVERYTHING) && !within(r(-1.0, 0.0, 1.0, 1.0)));
    }
}
