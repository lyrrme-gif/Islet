// engineundo.rs: "UNDO THAT" FOR THE VOICE ENGINE (task 139, P13). Every simple action the engine does (volume, brightness, a switch, pause / play, a timer, a reminder, a list item, a calendar event, an app's volume, an island setting) leaves a small note here: how to take it back. "Undo that" (the tool undo_that) takes the newest note and does it. The notes for Rust actions hold the opposite order ("set volume back to 35"); the notes for page actions are only a marker, because the page keeps the real way back (src/engineActions.ts, the hidden tool undo_page). The list keeps the last 10 and lives only while the app runs. Nothing here asks a question: undo runs at once.

// JSON values and the json! macro.
use serde_json::{json, Value};
// One list shared by every thread.
use std::sync::Mutex;
// The result sentence of a tool.
use crate::enginetools::Outcome;

// How many notes are kept.
const MAX_NOTES: usize = 10;

// One way back.
pub enum Entry {
    // A Rust action: run this tool with these arguments to undo it.
    Native { tool: &'static str, args: Value },
    // A page action: the page keeps the way back itself.
    Page,
}

// The newest note is last.
static STACK: Mutex<Vec<Entry>> = Mutex::new(Vec::new());

// Take the list even if a thread once crashed while holding it.
fn stack() -> std::sync::MutexGuard<'static, Vec<Entry>> {
    STACK.lock().unwrap_or_else(|e| e.into_inner())
}

// The page tools that can be undone. The page gives each of these an undo (see the actions in src/engineTools/); the two lists must stay the same.
pub const PAGE_UNDOABLE: &[&str] = &["timer_set", "reminder_set", "todo_add", "todo_done", "event_add", "app_volume", "island_set"];

// Tools that only look or work something out. They change nothing, so they leave the undo list alone. Any OTHER tool that worked but cannot be undone clears the list: "undo that" must never reach back past something it cannot take back (it would undo the wrong thing).
const HARMLESS: &[&str] = &["get_status", "now_playing", "memory_list", "listen_summary", "pc_stats", "disk_space", "battery", "prayer_times", "network_speed", "top_apps", "speed_test", "todo_list", "event_list", "weather_get", "calculate", "clipboard_read", "selected_text", "translate", "translate_mode", "shazam_identify", "timer_control", "undo_that"];

// Forget every way back (a thing that cannot be undone just happened).
pub fn clear() {
    stack().clear();
}

// True when a tool that worked but has no way back must wipe the list.
pub fn wipes_list(name: &str) -> bool {
    !HARMLESS.contains(&name)
}

// Add a note (the oldest falls off when there are too many).
pub fn push(entry: Entry) {
    let mut list = stack();
    list.push(entry);
    if list.len() > MAX_NOTES {
        list.remove(0);
    }
}

// The opposite action of a media order, if there is one (next / previous cannot be taken back).
fn media_inverse(action: &str) -> Option<&'static str> {
    match action {
        "play" => Some("pause"),
        "pause" => Some("play"),
        "toggle" => Some("toggle"),
        _ => None,
    }
}

// Work out the way back BEFORE a Rust tool runs (while the old value is still there). None = this tool cannot be undone (or the old value is unknown).
pub fn inverse(name: &str, args: &Value) -> Option<Entry> {
    match name {
        // Volume, mute and brightness: put the old level back.
        "volume_set" | "volume_change" => Some(Entry::Native { tool: "volume_set", args: json!({ "percent": crate::controls::read_all().volume }) }),
        "mute" => Some(Entry::Native { tool: "mute", args: json!({ "on": crate::controls::read_all().muted }) }),
        "brightness_set" | "brightness_change" => crate::controls::read_all().brightness.map(|b| Entry::Native { tool: "brightness_set", args: json!({ "percent": b }) }),
        // The switches: put the old position back.
        "wifi_set" => crate::controls::read_all().wifi.map(|on| Entry::Native { tool: "wifi_set", args: json!({ "on": on }) }),
        "bluetooth_set" => crate::controls::read_all().bluetooth.map(|on| Entry::Native { tool: "bluetooth_set", args: json!({ "on": on }) }),
        "night_light_set" => crate::controls::read_all().night_light.map(|on| Entry::Native { tool: "night_light_set", args: json!({ "on": on }) }),
        "focus_set" => Some(Entry::Native { tool: "focus_set", args: json!({ "on": crate::controls::read_all().focus }) }),
        // Power mode: 0 = saver, 1 = balanced, 2 = performance.
        "power_mode_set" => crate::controls::read_all().power_mode.map(|m| Entry::Native { tool: "power_mode_set", args: json!({ "mode": match m { 0 => "saver", 1 => "balanced", _ => "performance" } }) }),
        // Music: the opposite order.
        "media" => args.get("action").and_then(|v| v.as_str()).and_then(media_inverse).map(|a| Entry::Native { tool: "media", args: json!({ "action": a }) }),
        // A page tool that can be undone: just a marker.
        other if PAGE_UNDOABLE.contains(&other) => Some(Entry::Page),
        // Everything else (opening an app, reading, ...) cannot be undone.
        _ => None,
    }
}

// Undo the newest thing. Always gives back a sentence.
pub fn undo() -> Outcome {
    // Take the newest note (and let go of the list before doing the work).
    let entry = stack().pop();
    match entry {
        // Nothing was done yet (or it cannot be undone).
        None => Outcome { ok: false, text: "There is nothing to undo.".to_string() },
        // A Rust action: do the opposite, without writing a new note.
        Some(Entry::Native { tool, args }) => {
            let out = crate::enginetools::run_plain(tool, &args);
            Outcome { ok: out.ok, text: if out.ok { format!("Undone. {}", out.text) } else { out.text } }
        }
        // A page action: ask the page to take its own back.
        Some(Entry::Page) => crate::enginepage::call("undo_page", &json!({})),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // The undo list keeps the newest last and forgets the oldest.
    #[test]
    fn list_keeps_ten_newest_first_out() {
        // Start clean (tests share the list, so this test only checks its own pushes).
        stack().clear();
        for _ in 0..12 {
            push(Entry::Page);
        }
        assert_eq!(stack().len(), MAX_NOTES);
        stack().clear();
    }

    // Music orders have opposites, skipping does not.
    #[test]
    fn media_opposites() {
        assert_eq!(media_inverse("pause"), Some("play"));
        assert_eq!(media_inverse("play"), Some("pause"));
        assert_eq!(media_inverse("toggle"), Some("toggle"));
        assert_eq!(media_inverse("next"), None);
    }

    // Looking tools keep the list; changing tools without a way back wipe it.
    #[test]
    fn wiping_rules() {
        assert!(!wipes_list("weather_get"));
        assert!(!wipes_list("todo_list"));
        assert!(wipes_list("open_app"));
        assert!(wipes_list("clipboard_write"));
    }

    // Tools that cannot be undone leave no note; page tools leave a marker.
    #[test]
    fn what_can_be_undone() {
        assert!(inverse("open_app", &json!({})).is_none());
        assert!(inverse("get_status", &json!({})).is_none());
        assert!(matches!(inverse("timer_set", &json!({})), Some(Entry::Page)));
        assert!(matches!(inverse("media", &json!({ "action": "pause" })), Some(Entry::Native { tool: "media", .. })));
        assert!(inverse("media", &json!({ "action": "next" })).is_none());
    }
}
