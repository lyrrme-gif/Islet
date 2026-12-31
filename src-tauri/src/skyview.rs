// What the model sees: the whole screen or a close-up of one part.
// Ported from Opensky's app/zoom.js (MIT). It takes no pictures and sends nothing.
#![allow(dead_code)] // the engine does not use it yet

use crate::skyplan::{self, PlanError}; // plan checks already ported
use serde_json::{json, Value}; // steps are JSON

const DETAIL: &str = "Close-up only. Use 0 to 1000 across this image, starting at its top left. Ignore earlier coordinates. Answer, give ONE action at a point in this image, or wait to return to the full screen. Never guess.";
const FIRST: &str = "Only the first close-up was taken. Send one zoom at a time. ";
const FULL: &str = "Full screen again. Use full-screen coordinates.";
const OUTDATED: &str = "That part of the screen changed in the meantime, so there is no close-up. This is the full screen now. Decide again from it without the same close-up. Use full-screen coordinates.";
const SHAPE: &str = "A zoom comes alone in steps, with effect none and whole numbers for x, y, w and h. Keep w and h between 10 and 500, and x + w and y + h at most 1000. To enlarge something in the app itself, use the app's own button or shortcut.";
const NESTED: &str = "This already is a close-up. Act at one point in it, or wait to return to the full screen.";
const ONE_STEP: &str = "This is a close-up. Send one move, click, double_click, right_click, label, box or line at a point in it, or one wait to return to the full screen. Anything else needs the full screen.";
const USED: &str = "There are no close-ups left for this request. Decide from the full screen.";

// A part of the screen, 0 to 1000 on each axis.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Region {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

// What the model asked for.
#[derive(Debug)]
pub enum Next {
    Zoom(Region), // only look closer
    Steps(Value), // checked steps in full-screen places
}

// Why it cannot be done.
#[derive(Debug)]
pub enum Refusal {
    Closeup(PlanError), // a mistake with a close-up
    Plan(PlanError),    // any other mistake in the steps
    Position,           // a point outside the picture that was sent
}

fn closeup(message: &str) -> Refusal {
    Refusal::Closeup(PlanError { message: message.to_string(), hint: None, retry: true })
}

// A region the model may ask for: whole numbers, not too small, not too big.
pub fn valid_region(step: &Value) -> Option<Region> {
    let whole = |name: &str| step[name].as_f64().filter(|n| n.fract() == 0.0); // whole numbers only
    let (x, y, w, h) = (whole("x")?, whole("y")?, whole("w")?, whole("h")?);
    let size = |n: f64| (10.0..=500.0).contains(&n); // 10 to 500
    (x >= 0.0 && y >= 0.0 && size(w) && size(h) && x + w <= 1000.0 && y + h <= 1000.0)
        .then_some(Region { x, y, w, h })
}

// The part around a point, chosen by Islet itself. Width and height are real pixels.
pub fn around(width: f64, height: f64, x: f64, y: f64) -> Region {
    let shrunk = (width.max(height) / 1440.0).max(1.0); // how much the whole picture shrank
    let span = |at: f64, size: f64, length: f64| {
        let long = ((size * shrunk).min(1440.0) * 1000.0 / length).round().min(500.0); // part length
        (((at - long / 2.0).max(0.0)).min(1000.0 - long).round(), long) // kept on the screen
    };
    let (x, w) = span(x, 360.0, width);
    let (y, h) = span(y, 270.0, height);
    Region { x, y, w, h }
}

// Is the point still inside the part that was sent, also after rounding to a pixel?
fn inside(value: f64, start: f64, size: f64, length: Option<f64>) -> bool {
    let Some(length) = length else { return value < start + size }; // no pixel size known
    let pixel = (value * length / 1000.0).round(); // where the mouse would land
    pixel >= start * length / 1000.0 - 1e-8 && pixel < (start + size) * length / 1000.0 - 1e-8
}

// Turn a point in the close-up into a point on the whole screen.
fn translate(step: &Value, crop: Region, pixels: Option<(f64, f64)>) -> Result<Value, Refusal> {
    let action = step["action"].as_str().unwrap_or("");
    if action == "wait" {
        return Ok(step.clone()); // waiting has no place
    }
    let mark = matches!(action, "box" | "line"); // drawings have a size too
    if !mark && !matches!(action, "move" | "click" | "double_click" | "right_click" | "label") {
        return Err(closeup(ONE_STEP)); // typing and keys need the full screen
    }
    let number = |name: &str| step[name].as_f64().ok_or(Refusal::Position);
    let x = crop.x + number("x")? * crop.w / 1000.0;
    let y = crop.y + number("y")? * crop.h / 1000.0;
    let mut point = step.clone();
    point["x"] = json!(x);
    point["y"] = json!(y);
    if mark {
        point["w"] = json!((number("w")? * crop.w / 1000.0).min(1000.0 - x));
        point["h"] = json!((number("h")? * crop.h / 1000.0).min(1000.0 - y));
    } else if !inside(x, crop.x, crop.w, pixels.map(|p| p.0)) || !inside(y, crop.y, crop.h, pixels.map(|p| p.1)) {
        return Err(Refusal::Position);
    }
    Ok(point)
}

// The state of one request.
#[derive(Default)]
pub struct View {
    pub count: u8,              // close-ups the model used
    pub left: bool,             // this request goes on without close-ups
    pub region: Option<Region>, // set while the picture is a close-up
    pixels: Option<(f64, f64)>, // size of that screen in pixels
    several: bool,              // it sent more than one zoom at once
    leaving: bool,              // say once that close-ups are over
    own: bool,                  // the close-up was Islet's own idea
}

impl View {
    pub fn can_zoom(&self) -> bool {
        self.region.is_none() && !self.left && self.count < 3 // three per request
    }

    // Islet's own close-up does not use up the model's three.
    pub fn aim(&mut self, part: Region) -> Option<Region> {
        self.own = self.region.is_none() && valid_region(&json!({ "x": part.x, "y": part.y, "w": part.w, "h": part.h })).is_some();
        self.own.then_some(part)
    }

    // A new picture was taken (`part` = close-up). Returns the words that go with it.
    pub fn shown(&mut self, part: Option<Region>, pixels: Option<(f64, f64)>, outdated: bool) -> String {
        let own = self.own;
        self.own = own && part.is_some();
        let words = if part.is_some() {
            format!("{}{DETAIL}", if self.several { FIRST } else { "" })
        } else if outdated && !own {
            OUTDATED.to_string()
        } else {
            let back = (self.region.is_some() && !own).then_some(FULL); // it was on a close-up
            let over = self.leaving.then_some(USED);
            [back, over].into_iter().flatten().collect::<Vec<_>>().join(" ")
        };
        self.leaving = false;
        self.region = part;
        self.pixels = pixels;
        words
    }

    // Read the model's steps.
    pub fn resolve(&mut self, mut batch: Value) -> Result<Next, Refusal> {
        let zooms = |s: &Value| s["action"] == "zoom";
        if let Some(list) = batch.as_array().filter(|l| l.iter().any(|s| zooms(s))) {
            if self.region.is_some() {
                return Err(closeup(NESTED));
            }
            if !self.can_zoom() {
                return Err(closeup(USED));
            }
            self.several = list.len() > 1; // only the first goes ahead
            let step = &list[0];
            let plain = step.as_object().is_some_and(|o| {
                o.keys().all(|k| matches!(k.as_str(), "action" | "x" | "y" | "w" | "h" | "effect"))
            });
            let part = valid_region(step).filter(|_| list.iter().all(|s| zooms(s)) && step["effect"] == "none" && plain);
            let part = part.ok_or_else(|| closeup(SHAPE))?;
            self.count += 1;
            return Ok(Next::Zoom(part));
        }
        skyplan::model_steps(&mut batch, self.region.is_none()).map_err(Refusal::Plan)?;
        let Some(crop) = self.region else { return Ok(Next::Steps(batch)) };
        let [step] = batch.as_array().map_or(&[][..], Vec::as_slice) else { return Err(closeup(ONE_STEP)) };
        let mut moved = json!([translate(step, crop, self.pixels)?]);
        skyplan::validate(&mut moved).map_err(Refusal::Plan)?; // check the moved point too
        Ok(Next::Steps(moved))
    }

    // After the same close-up mistake again: go on with the full screen only.
    pub fn leave(&mut self, refusal: &Refusal) -> bool {
        let about = matches!(refusal, Refusal::Closeup(_)) || (self.region.is_some() && matches!(refusal, Refusal::Plan(_)));
        if self.left || !about {
            return false;
        }
        self.left = true;
        self.leaving = true;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn zoom() -> Value {
        json!([{ "action": "zoom", "x": 400, "y": 300, "w": 200, "h": 200, "effect": "none" }])
    }

    #[test]
    fn part_around_a_point() {
        assert_eq!(around(1920.0, 1080.0, 500.0, 500.0), Region { x: 375.0, y: 334.0, w: 250.0, h: 333.0 });
    }

    #[test]
    fn a_click_in_a_close_up_lands_on_the_screen() {
        let mut view = View::default();
        let Ok(Next::Zoom(part)) = view.resolve(zoom()) else { panic!("no zoom") };
        view.shown(Some(part), None, false);
        let click = json!([{ "action": "click", "x": 500, "y": 500, "effect": "none" }]);
        let Ok(Next::Steps(steps)) = view.resolve(click) else { panic!("no steps") };
        assert_eq!((steps[0]["x"].as_f64(), steps[0]["y"].as_f64()), (Some(500.0), Some(400.0)));
        assert!(matches!(view.resolve(zoom()), Err(Refusal::Closeup(_)))); // no zoom inside a zoom
    }

    #[test]
    fn three_close_ups_then_full_screen() {
        let mut view = View::default();
        for _ in 0..3 {
            assert!(view.resolve(zoom()).is_ok());
        }
        let refusal = view.resolve(zoom()).unwrap_err();
        assert!(view.leave(&refusal));
        assert!(!view.leave(&refusal)); // only once
        assert_eq!(view.shown(None, None, false), USED);
    }
}
