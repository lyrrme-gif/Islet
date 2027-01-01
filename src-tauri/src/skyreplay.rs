// Replaying a saved workflow on the screen, ported from replay() in Opensky's app/workflows.js (MIT, see THIRD_PARTY.md).
// It turns each saved line into the one concrete step to send, just before sending it. It sends nothing itself.
#![allow(dead_code)] // not used by the engine yet

use crate::skymap::{find_label, hit, Item, Target}; // controls on the screen
use crate::skyworkflows::Line; // one saved step
use serde_json::{json, Value}; // steps are JSON

const NOT_ONE: &str = "Expected one matching control in the active window."; // no match, or several
const CHANGED: &str = "The workflow target changed."; // not the control we saw
const MOVED: &str = "The active window changed."; // another window

// Everything that touches the outside world.
pub trait World {
    fn check(&mut self) -> Result<(), String>; // stopped, or the person took over?
    fn now(&self) -> u64; // a clock in milliseconds
    fn wait(&mut self, ms: u64); // pause
    fn map(&mut self) -> Vec<Item>; // the named controls in front, read now
    fn window(&mut self) -> Option<String>; // the window in front
    fn matches(&mut self, item: &Item) -> bool; // is this control still exactly there?
}

// A condition or click that must still hold: the saved line and the control it was bound to.
type Required = (Value, Option<(&'static [&'static str], bool)>, Item);

// What one workflow run remembers between its steps.
#[derive(Default)]
pub struct Replay {
    window: Option<String>, // the window the last wait or expect saw
    pending: Vec<Required>, // conditions the next click depends on
    required: Vec<Required>, // what must still hold after an approval question
}

// The one control with this name.
fn labelled<'a>(items: &'a [Item], step: &Value) -> Option<&'a Item> {
    find_label(items, &Target { label: step["text"].as_str()?.to_string(), button: None })
}

// Is the control in the wanted state ("checked", "selected" ...)?
fn satisfied(item: &Item, (roles, value): (&[&str], bool)) -> bool {
    roles.contains(&item.role.as_str()) && item.control["state"] == json!(value)
}

// All items must belong to the window we started in.
fn same_window(items: &[Item], window: &Option<String>) -> Result<(), String> {
    match window {
        Some(window) if items.iter().any(|item| item.window != *window) => Err(MOVED.into()),
        _ => Ok(()),
    }
}

// The control must still be the very same one, right now.
fn confirm(world: &mut impl World, item: &Item) -> Result<(), String> {
    if !world.matches(item) {
        return Err(CHANGED.into());
    }
    world.check()
}

// A condition belongs to the original control, not just its name. Returns the controls whose state was checked.
fn require<'a>(items: &'a [Item], required: &[Required]) -> Result<Vec<&'a Item>, String> {
    let mut states = Vec::new();
    for (step, condition, original) in required {
        let item = labelled(items, step).ok_or(CHANGED)?;
        let same = item.window == original.window && item.control["id"] == original.control["id"] && item.role == original.role;
        let holds = match condition {
            Some(condition) => satisfied(item, *condition),
            None => hit(items, original.x as f64, original.y as f64) == Some(item), // still on top at that spot
        };
        if !same || !holds {
            return Err(CHANGED.into());
        }
        if condition.is_some() {
            states.push(item);
        }
    }
    Ok(states)
}

// Pause, checking every 50 ms. The end time stays, so slow checks do not stretch it.
fn pause(world: &mut impl World, ms: u64) -> Result<(), String> {
    let until = world.now() + ms;
    while world.now() < until {
        world.wait((until - world.now()).min(50));
        world.check()?;
    }
    Ok(())
}

impl Replay {
    // The step to send for this line. None = nothing to send (it only waited or checked).
    pub fn resolve(&mut self, line: &Line, world: &mut impl World) -> Result<Option<Value>, String> {
        world.check()?;
        self.required.clear();
        let action = line.step["action"].as_str().unwrap_or("");
        match action {
            "wait" => return pause(world, 400).map(|()| None),
            "wait for" | "expect" => return self.look_for(line, action == "wait for", world).map(|()| None),
            "label" => return Ok(Some(line.step.clone())), // only draws on the screen
            _ => {}
        }
        let named = action == "click" && line.step["text"].is_string();
        if !named && self.window.is_none() {
            return Ok(Some(line.step.clone())); // nothing to hold it to
        }
        let items = world.map();
        world.check()?;
        same_window(&items, &self.window)?;
        if self.window.is_some() && items.is_empty() {
            return Err(MOVED.into());
        }
        self.window = None;
        let mut required = std::mem::take(&mut self.pending);
        require(&items, &required)?;
        let mut click = None;
        if named {
            let item = labelled(&items, &line.step).ok_or(NOT_ONE)?;
            if hit(&items, item.x as f64, item.y as f64) != Some(item) {
                return Err(NOT_ONE.into()); // something lies over it
            }
            confirm(world, item)?;
            required.push((line.step.clone(), None, item.clone()));
            click = Some(json!({ "action": "click", "x": item.x, "y": item.y }));
        }
        self.required = required;
        Ok(click.or_else(|| Some(line.step.clone())))
    }

    // A person can take a while over a question. Check again just before the input.
    pub fn recheck(&self, world: &mut impl World) -> Result<(), String> {
        if self.required.is_empty() {
            return Ok(());
        }
        let items = world.map();
        world.check()?;
        for item in require(&items, &self.required)? {
            confirm(world, item)?;
        }
        Ok(())
    }

    // "wait for" looks for up to 4 seconds, "expect" looks once.
    fn look_for(&mut self, line: &Line, waiting: bool, world: &mut impl World) -> Result<(), String> {
        let until = world.now() + 4000;
        loop {
            let items = world.map();
            world.check()?;
            if line.condition.is_some() {
                // A window can be known before its controls have loaded.
                let window = items.first().map(|item| item.window.clone()).or_else(|| world.window());
                if window.is_some() && self.window.is_some() && window != self.window {
                    return Err(MOVED.into());
                }
                self.window = self.window.take().or(window);
            }
            same_window(&items, &self.window)?;
            require(&items, &self.pending)?;
            if let Some(item) = labelled(&items, &line.step).filter(|item| line.condition.is_none_or(|c| satisfied(item, c))) {
                confirm(world, item)?;
                self.window.get_or_insert_with(|| item.window.clone());
                if line.condition.is_some() {
                    self.pending.push((line.step.clone(), line.condition, item.clone()));
                }
                return Ok(());
            }
            if !waiting || world.now() >= until {
                return Err(NOT_ONE.into());
            }
            pause(world, 150)?;
        }
    }
}

// Tests, run with: cargo test skyreplay. The screen is a stand-in: nothing real happens.
#[cfg(test)]
mod tests {
    use super::*; // the code above
    use crate::skymap::{control_map, Frame}; // making items

    // A fake screen with one list of controls and its own clock.
    struct Fake {
        items: Vec<Item>,
        time: u64,
    }

    impl World for Fake {
        fn check(&mut self) -> Result<(), String> {
            Ok(())
        }
        fn now(&self) -> u64 {
            self.time
        }
        fn wait(&mut self, ms: u64) {
            self.time += ms; // time passes at once
        }
        fn map(&mut self) -> Vec<Item> {
            self.items.clone()
        }
        fn window(&mut self) -> Option<String> {
            Some("w".into())
        }
        fn matches(&mut self, _: &Item) -> bool {
            true
        }
    }

    // A screen with one Save button.
    fn screen() -> Fake {
        let snapshot = json!({"window": "w", "controls": [{"id": "1", "role": "button", "name": "Save", "x": 100, "y": 100, "width": 80, "height": 30}]});
        let items = control_map(&snapshot, Frame { x: 0.0, y: 0.0, width: 1000.0, height: 1000.0 }, false);
        Fake { items, time: 0 }
    }

    // One saved line.
    fn line(action: &str, text: &str) -> Line {
        Line { step: json!({ "action": action, "text": text }), field: None, condition: None }
    }

    #[test]
    fn a_name_becomes_a_click_in_the_middle() {
        let step = Replay::default().resolve(&line("click", "save"), &mut screen()).unwrap().unwrap();
        assert_eq!((step["action"].as_str(), step["x"].as_i64()), (Some("click"), Some(140)));
    }

    #[test]
    fn waiting_gives_up_after_four_seconds() {
        let mut world = screen();
        assert_eq!(Replay::default().resolve(&line("wait for", "Open"), &mut world), Err(NOT_ONE.to_string()));
        assert!(world.time >= 4000);
    }

    #[test]
    fn another_window_stops_the_run() {
        let mut replay = Replay::default();
        let mut world = screen();
        assert_eq!(replay.resolve(&line("expect", "Save"), &mut world), Ok(None));
        world.items[0].window = "other".into();
        assert_eq!(replay.resolve(&line("click", "Save"), &mut world), Err(MOVED.to_string()));
    }
}
