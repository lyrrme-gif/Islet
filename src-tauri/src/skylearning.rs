// "Learn workflow": turns actions you did into lines that can be saved,
// ported from Opensky's app/workflow-learning.js (MIT). Not used by the engine yet.
// Typed text and control names are never stored: they become inputs like {{text}}.

use crate::skycommands::{local, Step}; // local command reading
use crate::skylanguages::{without_command_prefix, without_trailing_punctuation}; // word tidying
use crate::skyplan::MAX_STEPS; // lines in one workflow
use regex::Regex; // text patterns
use serde_json::{json, Value}; // steps and the save text

/// What a learning command asks for.
#[derive(Debug, PartialEq)]
pub enum Learning {
    Cancel, // stop learning
    Review, // show what was learned
    Learn(String), // start learning under this name
    Invalid, // starts like one but is wrong
}

// The only key phrases that may be written down. A single key can be part of
// something private, so text is never rebuilt from keys.
const PHRASES: [&str; 24] = [
    "find on page", "new tab", "next tab", "previous tab", "last tab", "address bar",
    "go back", "go forward", "zoom in", "zoom out", "reset zoom", "page up",
    "page down", "select all", "scroll to the top", "scroll to the bottom", "press tab", "press shift+tab",
    "press enter", "press escape", "press up", "press down", "press left", "press right",
];

/// Is it a learning command? Only a typed one may change what is learned.
pub fn learning_command(text: &str) -> Option<Learning> {
    let line = without_command_prefix(text.trim()); // drop polite words
    let matches = |pattern: &str, value: &str| Regex::new(pattern).unwrap().is_match(value);
    if !matches(r"(?i)^(learn|review|cancel)\s+workflows?\b", &line) {
        return None; // about something else
    }
    let command = without_trailing_punctuation(&line); // no end marks
    let command = Regex::new(r"(?i)\s*,\s*please$").unwrap().replace(&command, "").into_owned();
    if matches(r"(?i)^cancel\s+workflow(?:\s+please)?$", &command) {
        return Some(Learning::Cancel);
    }
    if matches(r"(?i)^review\s+workflow(?:\s+please)?$", &command) {
        return Some(Learning::Review);
    }
    let learn = Regex::new(r"(?i)^learn\s+workflow\s+([a-z](?:[a-z0-9 -]*[a-z0-9-])?)$").unwrap();
    let name = learn.captures(&command).map(|found| {
        let words: Vec<&str> = found[1].split(' ').filter(|w| !w.is_empty()).collect();
        words.join("-").to_lowercase() // "My Search" -> "my-search"
    });
    Some(match name {
        Some(name) if name.len() <= 48 => Learning::Learn(name),
        _ => Learning::Invalid,
    })
}

/// A workflow being learned.
pub struct Lesson {
    name: String, // what it will be saved as
    lines: Vec<String>, // the lines so far
    texts: u32, // text inputs used
    controls: u32, // control inputs used
    failed: bool, // something could not be written down
}

// "{{text}}", then "{{text2}}" and so on.
fn input(kind: &str, count: &mut u32) -> String {
    *count += 1; // one more of this kind
    let number = if *count == 1 { String::new() } else { count.to_string() };
    format!("{{{{{kind}{number}}}}}")
}

impl Lesson {
    /// Starts an empty lesson.
    pub fn new(name: &str) -> Self {
        Lesson { name: name.to_string(), lines: Vec::new(), texts: 0, controls: 0, failed: false }
    }

    // The line for one finished action, or nothing when it cannot be kept.
    fn template(&mut self, step: &Value) -> Option<String> {
        let text = step["text"].as_str(); // keys or app name
        match step["action"].as_str()? {
            "type" => Some(format!("type {}", input("text", &mut self.texts))), // never the text itself
            "click" => Some(format!("click {}", input("control", &mut self.controls))), // never the place
            "press" => PHRASES
                .iter()
                .rev() // the last phrase for the same keys wins
                .find(|p| matches!(local(p, "auto"), Some(Step::Press(keys)) if Some(keys.as_str()) == text))
                .map(|p| p.to_string()),
            "open" => {
                let command = format!("open {}", text?);
                let same = matches!(local(&command, "auto"), Some(Step::Open(app)) if Some(app.as_str()) == text);
                same.then_some(command) // only if it reads back the same
            }
            "scroll" => {
                if !step["x"].is_null() || !step["y"].is_null() {
                    return None; // a scroll at a place cannot be replayed
                }
                let dy = step["dy"].as_i64().filter(|n| *n != 0 && n.unsigned_abs() <= 3000)?;
                let way = if dy < 0 { "up" } else { "down" };
                Some(format!("scroll {way} {}", dy.unsigned_abs()))
            }
            "wait" => Some("wait".to_string()),
            _ => None,
        }
    }

    /// Adds actions after they were carried out.
    pub fn add(&mut self, steps: &[Value]) {
        if self.failed {
            return;
        }
        for step in steps {
            match self.template(step) {
                Some(line) if self.lines.len() < MAX_STEPS => self.lines.push(line),
                _ => {
                    // Dropping one step could turn the next key into another action.
                    self.lines.clear();
                    self.failed = true;
                    return;
                }
            }
        }
    }

    /// The save command to show for review, if anything useful was learned.
    pub fn draft(&self) -> Option<String> {
        if self.failed || !self.lines.iter().any(|line| line != "wait") {
            return None;
        }
        Some(format!("save workflow {} {}", self.name, json!(self.lines)))
    }
}

#[cfg(test)] // only built when testing
mod tests {
    use super::*; // everything above

    #[test]
    fn commands() {
        assert_eq!(learning_command("learn workflow My Search."), Some(Learning::Learn("my-search".into())));
        assert_eq!(learning_command("cancel workflow"), Some(Learning::Cancel));
        assert_eq!(learning_command("learn workflows"), Some(Learning::Invalid));
        assert_eq!(learning_command("open chrome"), None);
    }

    #[test]
    fn lesson_keeps_no_private_text() {
        let mut lesson = Lesson::new("a");
        lesson.add(&[json!({"action": "type", "text": "secret"}), json!({"action": "scroll", "dy": -600})]);
        assert_eq!(lesson.draft().unwrap(), r#"save workflow a ["type {{text}}","scroll up 600"]"#);
        lesson.add(&[json!({"action": "press", "text": "7"})]); // cannot be kept
        assert!(lesson.draft().is_none());
    }
}
