// Checks one Opensky setting before it is stored, ported from app/options.js (MIT).
// Each setting has its own check, so a window cannot store anything else.
// Not used by the engine yet.

use crate::skylanguages::language_code; // the codes we support
use serde_json::{Map, Value}; // settings are JSON

// Is this a good value for this setting? None means there is no such setting.
fn good(name: &str, value: &Value) -> Option<bool> {
    let text = value.as_str(); // the value as text, if it is text
    let one_of = |list: &[&str]| text.is_some_and(|t| list.contains(&t));
    Some(match name {
        "voice" | "autoListen" | "wake" | "localVoice" | "slow" | "shareControls" | "oneWindow" | "automaticUpdates" => value.is_boolean(),
        "reviewMode" => one_of(&["matters", "all", "never"]),
        "speed" => one_of(&["", "priority", "ultrafast"]),
        "pointerMode" => one_of(&["sensitive", "standard", "controller"]),
        "language" => text.is_some_and(|t| language_code(t) == t),
        "preferences" => text.is_some_and(|t| t.encode_utf16().count() <= 3000),
        "show" => one_of(&["bar", "dock", "both"]),
        "setupStep" => text.is_some_and(|t| (1..=20).contains(&t.len()) && t.bytes().all(|b| b.is_ascii_lowercase())),
        _ => return None,
    })
}

/// Gives back the settings with one changed, or an error that changes nothing.
pub fn set_option(config: &Map<String, Value>, name: &str, value: Value) -> Result<Map<String, Value>, &'static str> {
    if good(name, &value) != Some(true) {
        return Err("That setting couldn’t be changed.");
    }
    let mut next = config.clone(); // the old settings stay untouched
    next.insert(name.to_string(), value);
    if name == "reviewMode" {
        next.insert("asksLess".to_string(), Value::Bool(true)); // their own choice, so an update leaves it
    }
    Ok(next)
}

#[cfg(test)] // only built when testing
mod tests {
    use super::*; // everything above
    use serde_json::json;

    #[test]
    fn only_good_values_are_stored() {
        let empty = Map::new();
        assert_eq!(set_option(&empty, "reviewMode", json!("all")).unwrap()["asksLess"], true);
        assert!(set_option(&empty, "voice", json!("yes")).is_err());
        assert!(set_option(&empty, "key", json!(true)).is_err());
        assert!(set_option(&empty, "setupStep", json!("Two")).is_err());
    }
}
