// skyplan.rs: the tool a model uses to act on the screen, and the checks on the plan it sends back.
// A Rust translation of the last part of Opensky's app/commands.js, MIT, licence notice in THIRD_PARTY.md. Not used by the engine yet.

use crate::skycommands::{app_name, is_chord, normalize_shortcut, APPS, FOLDERS}; // names and keys
use serde_json::{json, Value}; // the plan arrives as JSON

// What one step may do.
const ACTIONS: [&str; 14] = ["open", "move", "click", "double_click", "right_click", "scroll", "press", "type", "label", "box", "line", "copy_region", "record", "wait"];
// What one step may cause. Everything but "none" is asked about first.
pub const EFFECTS: [&str; 7] = ["none", "pay", "delete", "run", "send", "move", "agree"];
pub const MAX_STEPS: usize = 8; // steps in one call
pub const MAX_ROUNDS: usize = 20; // calls in one request, then the person decides
// Said when the rounds run out.
pub const LONG_PAUSE: &str = "Paused · This is taking a while. Check the screen, then carry on if it’s going well.";
// Said about the other calls when several arrive at once.
pub const ONE_AT_A_TIME: &str = "Not sent. Send one call at a time and inspect the new screen before the next one.";
// Told to the model after an app that is not listed.
pub const OPEN_HINT: &str = "Use open only for listed app and folder names. It cannot search. For an unlisted app, use a clearly identified icon on the current screen or explain the limitation. Never substitute a different app. For a website, open browser, press primary+l, type its address and press enter.";
// Told to the model after a key that does not exist.
pub const SHORTCUT_HINT: &str = "Use press for one key or chord such as down, enter, primary+l or primary+c. Modifiers (primary for Cmd or Ctrl, ctrl, alt, shift, meta) cannot be pressed alone.";
// Told to the model after a missing effect.
const EFFECT_HINT: &str = "Give every step an effect from the list, also a label or a box. Use none if it causes nothing.";
// Told to the model after a bad place.
const POSITION_HINT: &str = "Give x and y from 0 to 1000 on the latest image. For copy_region give x, y, w and h of the requested image. To copy text, use the app's Copy command. If the target is unclear, ask the user.";
// What the effect field means. The wording was measured by Opensky: do not change it lightly.
const EFFECT_HELP: &str = "What this step itself causes. Go by what the user asked for and what the screen says, not only by the name of the button. none: nothing from this list, such as opening, playing, choosing or typing. pay: spends money, such as buying, booking, ordering or subscribing. delete: removes anything. send: sends, posts, publishes or shares. move: moves or renames files. run: runs a command or a script. agree: accepts terms, installs something or gives access. Accepting cookies is none, not agree. Islet asks the person first, except for none.";

// Why a plan cannot run.
#[derive(Debug, Clone, PartialEq)]
pub struct PlanError {
    pub message: String,      // what is wrong
    pub hint: Option<String>, // what the model should change
    pub retry: bool,          // may the model be asked for a new plan?
}

// A mistake the model may correct.
fn wrong(message: &str, hint: Option<&str>) -> PlanError {
    PlanError { message: message.to_string(), hint: hint.map(str::to_string), retry: true }
}

// A refusal that must never lead to another try.
fn refused() -> PlanError {
    PlanError { message: "Unsupported action".to_string(), hint: None, retry: false }
}

// The answer to a call that cannot run.
pub fn plan_again(error: &PlanError) -> String {
    let message = error.message.strip_suffix('.').unwrap_or(&error.message); // one full stop only
    let mut parts = vec![format!("Nothing ran. {message}.")]; // the reason first
    parts.extend(error.hint.clone()); // then the hint, when there is one
    parts.push("Do not repeat earlier actions. Send a corrected plan in a new desktop call, or answer if no action is needed.".to_string());
    parts.join(" ")
}

// The tool described to the model. With references it may click a listed control; with zoom it may look closer.
pub fn model_tool(references: bool, zoom_instructions: &str) -> Value {
    let number = json!({ "type": "number", "minimum": 0, "maximum": 1000 }); // a place or a size
    let names: Vec<&str> = APPS.iter().chain(FOLDERS.iter()).copied().collect(); // what may be opened
    let mut actions: Vec<&str> = ACTIONS.to_vec(); // the usual actions
    if !zoom_instructions.is_empty() {
        actions.push("zoom"); // a close-up
    }
    if references {
        actions.push("click_control"); // click by reference
    }
    let mut properties = json!({ // the fields of one step
        "action": { "type": "string", "enum": actions },
        "x": number, "y": number, "w": number, "h": number,
        "text": { "type": "string", "description": format!("Literal typing, label, shortcut or app name: {}", names.join(", ")) },
        "dy": { "type": "integer", "minimum": -3000, "maximum": 3000, "description": "Scroll by an integer from -3000 to 3000. Positive scrolls down. In a small list, use less than its height so nothing is skipped." },
        "seconds": { "type": "number", "description": "Recording length, 1–15 seconds" },
        "effect": { "type": "string", "enum": EFFECTS, "description": EFFECT_HELP },
    });
    if references {
        properties["ref"] = json!({ "type": "string", "description": "Only for click_control. Copy the exact ref from the latest full view. Use that step alone with effect and no coordinates." });
    }
    let description = format!("Perform 1–{MAX_STEPS} ordered actions per call, including waits. All positions and dimensions use 0 to 1000 on each axis. For copy_region give x, y, w and h of the requested image. To copy text, use the app's Copy command. Inspect the new screen before the next batch.{zoom_instructions}");
    json!({ // the whole tool
        "type": "function", "name": "desktop", "description": description,
        "parameters": { "type": "object", "required": ["steps"], "properties": { "steps": {
            "type": "array", "minItems": 1, "maxItems": MAX_STEPS,
            "items": { "type": "object", "required": ["action", "effect"], "properties": properties },
        } } },
    })
}

// A field that is really there (missing and null are the same).
fn field<'a>(step: &'a Value, name: &str) -> Option<&'a Value> {
    step.get(name).filter(|value| !value.is_null())
}

// The action of a step, or nothing.
fn action(step: &Value) -> &str {
    step.get("action").and_then(Value::as_str).unwrap_or("")
}

// Does it point at a control by reference?
pub fn uses_reference(step: &Value) -> bool {
    action(step) == "click_control" || step.get("ref").is_some()
}

// The single click by reference in a plan, if there is one. Anything odd around it is refused.
pub fn reference_step(steps: &Value) -> Result<Option<&Value>, PlanError> {
    if uses_reference(steps) {
        return Err(refused()); // a step where the list should be
    }
    let Some(list) = steps.as_array() else { return Ok(None) };
    if !list.iter().any(uses_reference) {
        return Ok(None); // an ordinary plan
    }
    let step = &list[0];
    let reference = step.get("ref").and_then(Value::as_str).unwrap_or(""); // like c0123456789ab-7
    let good_ref = reference.strip_prefix('c').and_then(|rest| rest.split_once('-')).is_some_and(|(id, number)| {
        id.len() == 12 && id.chars().all(|c| matches!(c, '0'..='9' | 'a'..='f')) // twelve hex signs
            && matches!(number.len(), 1 | 2) && number.chars().all(|c| c.is_ascii_digit()) && !number.starts_with('0') // 1 to 99
    });
    let effect = step.get("effect").and_then(Value::as_str).unwrap_or("");
    let extra = step.as_object().is_some_and(|o| o.keys().any(|k| !["action", "ref", "effect"].contains(&k.as_str())));
    if list.len() != 1 || action(step) != "click_control" || !good_ref || !EFFECTS.contains(&effect) || extra {
        return Err(refused());
    }
    Ok(Some(step))
}

// Check a model's plan, with or without a reference. "can_bind" = the person allowed it and the view is fresh.
pub fn model_steps(steps: &mut Value, can_bind: bool) -> Result<(), PlanError> {
    if reference_step(steps)?.is_none() {
        return validate_model(steps);
    }
    if can_bind { Ok(()) } else { Err(refused()) }
}

// Check every step before any of them runs. Key and app names are rewritten to the one spelling.
pub fn validate(steps: &mut Value) -> Result<(), PlanError> {
    let text_given = steps.is_string(); // some models send the list as text
    let count = steps.as_array().map_or(0, Vec::len);
    if count == 0 || count > MAX_STEPS {
        let hint = format!("Give steps as a JSON array of objects, not as text. {EFFECT_HINT}");
        return Err(wrong(&format!("Expected 1–{MAX_STEPS} actions"), text_given.then_some(hint.as_str())));
    }
    for step in steps.as_array_mut().into_iter().flatten() {
        if uses_reference(step) {
            return Err(refused());
        }
        let name = action(step).to_string();
        if !ACTIONS.contains(&name.as_str()) {
            return Err(wrong("Unsupported action", Some("Use only the actions that the tool lists.")));
        }
        // Some models call the keys "key".
        if name == "press" && field(step, "text").is_none() && step.get("key").is_some_and(Value::is_string) {
            if let Some(object) = step.as_object_mut() {
                if let Some(key) = object.remove("key") {
                    object.insert("text".to_string(), key);
                }
            }
        }
        if ["open", "type", "press", "label"].contains(&name.as_str()) {
            let text = step.get("text").and_then(Value::as_str).unwrap_or("");
            if text.is_empty() || text.encode_utf16().count() > 5000 {
                return Err(wrong("Invalid text", Some("open, type, press and label need text, up to 5000 characters.")));
            }
            if name == "open" {
                let app = app_name(text); // "Google Chrome" -> chrome
                if !APPS.contains(&app.as_str()) && !FOLDERS.contains(&app.as_str()) {
                    return Err(wrong("Unsupported app", Some(OPEN_HINT)));
                }
                step["text"] = Value::String(app);
            } else if name == "press" {
                let keys = normalize_shortcut(text); // one spelling
                if !is_chord(&keys) {
                    return Err(wrong("Unsupported shortcut", Some(SHORTCUT_HINT)));
                }
                step["text"] = Value::String(keys);
            }
        }
        let number = |key: &str| step.get(key).and_then(Value::as_f64); // a field as a number
        let whole = |key: &str| number(key).filter(|n| n.fract() == 0.0); // only whole numbers
        if name == "scroll" && !whole("dy").is_some_and(|n| n.abs() <= 3000.0) {
            return Err(wrong("Invalid scroll amount", Some("Give dy as a whole number from -3000 to 3000.")));
        }
        if name == "record" && !whole("seconds").is_some_and(|n| (1.0..=15.0).contains(&n)) {
            return Err(wrong("Record 1–15 seconds", Some("Give seconds as a whole number.")));
        }
        let placed = ["move", "label", "line", "box", "copy_region"].contains(&name.as_str()); // these need a place
        let inside = |key: &str| number(key).is_some_and(|n| (0.0..=1000.0).contains(&n));
        if (placed || field(step, "x").is_some() || field(step, "y").is_some()) && !(inside("x") && inside("y")) {
            return Err(wrong("Invalid position", Some(POSITION_HINT)));
        }
        if ["box", "line", "copy_region"].contains(&name.as_str()) {
            let fits = |start: &str, size: &str| number(size).is_some_and(|s| s > 0.0 && number(start).unwrap_or(0.0) + s <= 1000.0);
            if !(fits("x", "w") && fits("y", "h")) {
                if name == "copy_region" && (field(step, "w").is_none() || field(step, "h").is_none()) {
                    return Err(wrong("Invalid region", Some(POSITION_HINT)));
                }
                return Err(wrong("Invalid region", Some("Give x, y, w and h from 0 to 1000, with w and h above 0 and the whole region inside the image.")));
            }
        }
    }
    Ok(())
}

// Does the step change what is on the screen?
pub fn mutates(step: &Value) -> bool {
    action(step).contains("click") || ["type", "press", "scroll", "open"].contains(&action(step))
}

// How many steps run before the model has to look again (a click after a change waits).
pub fn next_look(steps: &[Value]) -> usize {
    let mut changes = false; // has the screen changed yet?
    steps.iter().position(|step| {
        if changes && action(step).contains("click") {
            return true;
        }
        changes |= mutates(step);
        false
    }).unwrap_or(steps.len())
}

// A model's plan must also name an effect per step, and say where a named click goes.
pub fn validate_model(steps: &mut Value) -> Result<(), PlanError> {
    validate(steps)?;
    let list = steps.as_array().map(Vec::as_slice).unwrap_or_default();
    if list.iter().any(|step| !step.get("effect").and_then(Value::as_str).is_some_and(|e| EFFECTS.contains(&e))) {
        return Err(wrong("The model sent an invalid response.", Some(EFFECT_HINT)));
    }
    let mut moved = false; // did the plan move the mouse there itself?
    for step in &list[..next_look(list)] {
        let named = step.get("text").and_then(Value::as_str).is_some_and(|t| !t.trim().is_empty());
        if action(step).contains("click") && field(step, "x").is_none() && named && !moved {
            return Err(wrong("Invalid position", Some(POSITION_HINT)));
        }
        moved |= action(step) == "move";
    }
    Ok(())
}

// The same actions in nearly the same places: the model is going in circles.
pub fn repeats(before: &[Value], now: &[Value]) -> bool {
    let place = |step: &Value, key: &str| step.get(key).and_then(Value::as_f64).unwrap_or(0.0);
    before.len() == now.len() && now.iter().zip(before).all(|(step, old)| {
        ["action", "ref", "text", "dy"].iter().all(|key| step.get(key) == old.get(key))
            && ["x", "y"].iter().all(|key| (place(step, key) - place(old, key)).abs() <= 25.0)
    })
}

// Cases ported from Opensky's test/shortcuts, core and control-references tests.
#[cfg(test)]
mod tests {
    use super::*;

    // The message of a refused plan.
    fn why(mut steps: Value) -> String {
        validate(&mut steps).expect_err("should be refused").message
    }

    #[test]
    fn rewrites_keys_and_app_names() {
        let mut steps = json!([{ "action": "press", "key": "Cmd + L" }, { "action": "open", "text": "System Settings" }, { "action": "press", "text": "option+page_down" }]);
        validate(&mut steps).unwrap();
        assert_eq!(steps[0], json!({ "action": "press", "text": "primary+l" }));
        assert_eq!(steps[1]["text"], "settings");
        assert_eq!(steps[2]["text"], "alt+pagedown");
    }

    #[test]
    fn refuses_bad_steps() {
        for keys in ["f5", "shift", "alt+", "a+b", "ctrl+--help", "+delete", "ctrl++a", "plus", "ctrl-c", "command shift + p"] {
            assert_eq!(why(json!([{ "action": "press", "text": keys }])), "Unsupported shortcut", "{keys}");
        }
        for app in ["/tmp", "javascript:alert(1)", "ms-settings:", "Constructor"] {
            assert_eq!(why(json!([{ "action": "open", "text": app }])), "Unsupported app", "{app}");
        }
        for step in [json!({ "action": "box", "x": 900, "y": 30, "w": 200, "h": 5 }), json!({ "action": "type", "text": "" }), json!({ "action": "scroll", "dy": 3001 }), json!({ "action": "record", "seconds": 60 }), json!({ "action": "move" }), json!(null)] {
            why(json!([{ "action": "click" }, step]));
        }
        why(json!([]));
        why(json!(vec![json!({ "action": "wait" }); 9]));
    }

    #[test]
    fn a_named_click_needs_a_place() {
        let named = json!({ "action": "click", "text": "YouTube", "effect": "none" });
        assert_eq!(validate_model(&mut json!([named])).unwrap_err().message, "Invalid position");
        validate_model(&mut json!([{ "action": "move", "x": 50, "y": 60, "effect": "none" }, named])).unwrap();
        let mut plan = json!([{ "action": "click", "x": 300, "y": 200, "effect": "none" }, { "action": "type", "text": "Ana", "effect": "none" }, named]);
        validate_model(&mut plan).unwrap();
        assert_eq!(next_look(plan.as_array().unwrap()), 2);
        assert_eq!(validate_model(&mut json!([{ "action": "click" }])).unwrap_err().hint.as_deref(), Some(EFFECT_HINT));
    }

    #[test]
    fn references_come_alone_and_never_retry() {
        let good = json!({ "action": "click_control", "ref": "c0123456789ab-7", "effect": "none" });
        model_steps(&mut json!([good]), true).unwrap();
        for steps in [json!([good, good]), good.clone(), json!([{ "action": "click_control", "ref": "c000000000000-0", "effect": "none" }])] {
            assert!(!model_steps(&mut steps.clone(), true).unwrap_err().retry, "{steps}");
        }
        assert!(model_steps(&mut json!([good]), false).is_err());
        assert!(validate(&mut json!([good])).is_err());
    }

    #[test]
    fn tool_repeats_and_retry_text() {
        let tool = model_tool(true, "");
        let step = &tool["parameters"]["properties"]["steps"]["items"]["properties"];
        assert!(step["ref"].is_object() && step["action"]["enum"].as_array().unwrap().contains(&json!("click_control")));
        assert!(model_tool(false, "")["parameters"]["properties"]["steps"]["items"]["properties"]["ref"].is_null());
        assert!(repeats(&[json!({ "action": "click", "x": 100 })], &[json!({ "action": "click", "x": 120 })]));
        assert!(!repeats(&[json!({ "action": "click", "x": 100 })], &[json!({ "action": "click", "x": 200 })]));
        assert_eq!(plan_again(&wrong("Bad.", None)), "Nothing ran. Bad. Do not repeat earlier actions. Send a corrected plan in a new desktop call, or answer if no action is needed.");
    }
}
