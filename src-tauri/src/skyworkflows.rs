// Saved workflows ("save workflow", "run workflow"), ported from Opensky's app/workflows.js (MIT).
// Replaying the steps is in skyreplay.rs, the learning commands are in skylearning.rs.
// Not used by the engine yet.

use crate::skycommands::{clean_transcript, local, Step}; // local command reading
use crate::skylanguages::{without_command_prefix, without_trailing_punctuation}; // word tidying
use crate::skyplan::{validate, MAX_STEPS}; // step checks
use regex::Regex; // text patterns
use serde_json::{json, Map, Value}; // the saved file is JSON
use std::sync::LazyLock; // build a pattern once

// Builds a pattern once and keeps it.
macro_rules! pattern {
    ($text:expr) => {{
        static P: LazyLock<Regex> = LazyLock::new(|| Regex::new($text).unwrap());
        &*P
    }};
}

const NAME_HELP: &str = "Check the workflow name and arguments."; // used twice
const LONG_NAME: &str = "Expected a control name up to 96 characters."; // used twice

/// One step of a saved workflow.
#[derive(Debug)]
pub struct Line {
    pub step: Value, // the action and what it needs
    pub field: Option<String>, // the input that fills its text
    pub condition: Option<(&'static [&'static str], bool)>, // control kinds and wanted state
}

/// A workflow after reading its lines.
#[derive(Debug)]
pub struct Template {
    pub lines: Vec<Line>, // the steps in order
    pub fields: Vec<String>, // the inputs it asks for
    pub uses_states: bool, // it uses "checked", "selected", ...
}

/// What a workflow command leads to.
#[derive(Debug)]
pub enum Outcome {
    Listed(String), // only show this
    Changed(String), // show this and write the file again
    Run(Vec<Line>), // carry out these steps
}

/// Is the text about workflows at all? These never go to the model.
pub fn is_workflow(text: &str) -> bool {
    let said = without_command_prefix(text.trim()); // drop "please" and friends
    pattern!(r"(?i)^(?:(?:save|delete|run)\s+workflow|list\s+workflows)\b").is_match(&said)
}

// The kinds and state behind a state word.
fn condition(word: &str) -> Option<(&'static [&'static str], bool)> {
    const TAB: &[&str] = &["tab", "radio"]; // things that are selected
    const BOX: &[&str] = &["checkbox", "switch"]; // things that are ticked
    const MENU: &[&str] = &["menuitem"]; // things that open
    match word {
        "selected" => Some((TAB, true)),
        "unselected" => Some((TAB, false)),
        "checked" => Some((BOX, true)),
        "unchecked" => Some((BOX, false)),
        "expanded" => Some((MENU, true)),
        "collapsed" => Some((MENU, false)),
        _ => None, // not a state word
    }
}

// The same step the way a model's plan writes it.
fn as_json(step: Step) -> Value {
    match step {
        Step::Type(text) => json!({"action": "type", "text": text}),
        Step::Label(text) => json!({"action": "label", "text": text}),
        Step::Open(text) => json!({"action": "open", "text": text}),
        Step::Press(text) => json!({"action": "press", "text": text}),
        Step::Scroll(dy) => json!({"action": "scroll", "dy": dy}),
        Step::Click => json!({"action": "click"}),
        Step::RightClick => json!({"action": "right_click"}),
        Step::DoubleClick => json!({"action": "double_click"}),
        Step::Screenshot => json!({"action": "screenshot"}),
        Step::Record(seconds) => json!({"action": "record", "seconds": seconds}),
    }
}

// The text of a step, or nothing.
fn text_of(step: &Value) -> &str {
    step["text"].as_str().unwrap_or("")
}

// Is this a usable name of a control?
fn good_name(text: &str) -> bool {
    !text.trim().is_empty() && text.encode_utf16().count() <= 96
}

/// Reads the lines of a workflow. `allow_states` is for the newer saved form.
pub fn compile(lines: &Value, allow_states: bool) -> Result<Template, String> {
    let list = lines.as_array().filter(|l| !l.is_empty() && l.len() <= MAX_STEPS); // 1 to 8 lines
    let list = list.ok_or_else(|| format!("Expected 1–{MAX_STEPS} workflow steps."))?;
    let mut out = Template { lines: Vec::new(), fields: Vec::new(), uses_states: false }; // the result
    for value in list {
        let line = value.as_str().filter(|l| l.encode_utf16().count() <= 5000); // text, not too long
        let line = line.ok_or("Expected a local command.")?;
        let command = line.trim(); // no spaces at the ends
        if command.eq_ignore_ascii_case("wait") {
            out.lines.push(Line { step: json!({"action": "wait"}), field: None, condition: None });
            continue;
        }
        let target = pattern!(r"(?i)^(click|wait for|expect) (.+)$").captures(command); // names a control
        let mut step = match &target {
            Some(found) => json!({"action": found[1].to_lowercase(), "text": found[2].trim()}),
            None => as_json(local(command, "auto").ok_or("Unknown workflow step.")?),
        };
        let mut wanted = None; // the state to wait for
        let is_click = step["action"] == "click"; // a click takes its words as they are
        if allow_states && target.is_some() && !is_click {
            // Only the saved line is read this way. A filled-in input never is.
            let text = text_of(&step).to_string();
            let first = text.split(char::is_whitespace).next().unwrap_or(""); // the first word
            let word = first.to_lowercase();
            if condition(&word).is_some() || word == "named" {
                out.uses_states = true;
                step["text"] = json!(text[first.len()..].trim()); // the rest is the name
                wanted = condition(&word); // "named" sets no state
            }
        }
        let text = text_of(&step);
        if target.is_some() && !good_name(text) {
            return Err(LONG_NAME.into());
        }
        let is_type = step["action"] == "type"; // typing can take an input
        let found = pattern!(r"(?i)^\{\{([a-z][a-z0-9_]{0,31})\}\}$").captures(text); // {{name}}
        let field = match found {
            Some(f) if target.is_some() || is_type => Some(f[1].to_string()),
            _ if is_type || line.contains(['{', '}']) => return Err("Use a separate input such as type {{query}}.".into()),
            _ => None,
        };
        if let Some(name) = &field {
            if !out.fields.contains(name) {
                out.fields.push(name.clone()); // ask for each input once
            }
        }
        if target.is_none() {
            let mut one = json!([step]); // check it like a model's plan
            validate(&mut one).map_err(|_| "Unknown workflow step.")?;
            step = one[0].take(); // keep the checked spelling
        }
        out.lines.push(Line { step, field, condition: wanted });
    }
    Ok(out)
}

/// Puts the inputs into their places. Commands are already read, so an input
/// can only become the text of its own step.
pub fn bind(template: Template, argument: Option<&str>, single: Option<&str>) -> Result<Vec<Line>, String> {
    let Template { mut lines, fields, .. } = template;
    let inputs: Option<Value> = match single {
        Some(value) if fields.len() == 1 => Some(json!({ fields[0].as_str(): value })), // "with words"
        Some(_) => None, // one value cannot fill several inputs
        None => match argument {
            Some(text) => Some(serde_json::from_str(text).map_err(|_| "Check the workflow JSON.")?),
            None => Some(json!({})), // no inputs given
        },
    };
    let fits = |map: &Map<String, Value>| {
        map.len() == fields.len()
            && fields.iter().all(|k| {
                map.get(k)
                    .and_then(Value::as_str)
                    .is_some_and(|v| !v.trim().is_empty() && v.encode_utf16().count() <= 5000)
            })
    };
    let Some(map) = inputs.as_ref().and_then(Value::as_object).filter(|m| fits(m)) else {
        return Err(if fields.is_empty() {
            "This workflow takes no inputs.".into()
        } else {
            format!("Expected inputs · {}", fields.join(", "))
        });
    };
    for line in &mut lines {
        if let Some(field) = line.field.take() {
            line.step["text"] = map[&field].clone(); // fill it in
        }
        let action = line.step["action"].as_str().unwrap_or("");
        let named = ["click", "wait for", "expect"].contains(&action); // names a control
        if named && line.step.get("text").is_some() && !good_name(text_of(&line.step)) {
            return Err(LONG_NAME.into());
        }
    }
    Ok(lines)
}

// "My Search" is saved as "my-search".
fn named(words: &str) -> String {
    words.trim().to_lowercase().split_whitespace().collect::<Vec<_>>().join("-")
}

/// Carries out a workflow command on the saved list.
/// `voice`: it was spoken. `draft`: it was sent from a save draft.
pub fn workflow(text: &str, voice: bool, draft: bool, saved: &mut Map<String, Value>) -> Result<Outcome, String> {
    let raw = without_command_prefix(text.trim()); // drop polite words
    let line = if voice { clean_transcript(&raw, "auto") } else { raw };
    let command = without_trailing_punctuation(&line).trim_end().to_string();
    // A draft is only ever a save. A changed verb must not run, delete or list.
    if draft && !pattern!(r"(?i)^save\s+workflow\s+").is_match(&line) {
        return Err(NAME_HELP.into());
    }
    if pattern!(r"(?i)^list\s+workflows(?:,?\s+please)?$").is_match(&command) {
        let mut names: Vec<&str> = saved.keys().map(String::as_str).collect();
        names.sort_unstable();
        let shown = if names.is_empty() { "No saved workflows".to_string() } else { names.join(", ") };
        return Ok(Outcome::Listed(shown));
    }
    // Read values first. Only retry a bare name, never a half "with ..." input.
    let full = pattern!(r"(?i)^(save|delete|run)\s+workflow\s+([a-z][a-z0-9 -]*?)(?: (?:with (.+)|([\[\{].*)))?$");
    let short = pattern!(r"(?i)^(run|delete)\s+workflow\s+([a-z][a-z0-9 -]*?)(?:\s*,\s*please)?$");
    let has_with = pattern!(r"(?i)\swith(?:\s|$)").is_match(&command);
    let found = full
        .captures(&line)
        .or_else(|| if has_with { None } else { short.captures(&command) })
        .ok_or(NAME_HELP)?;
    let verb = found[1].to_lowercase();
    let single = found.get(3).map(|m| m.as_str()); // after "with"
    let argument = found.get(4).map(|m| m.as_str()); // a JSON value
    if voice && verb != "run" {
        return Err("Type changes to saved workflows in the bar.".into());
    }
    let mut name = named(&found[2]);
    // "Please" can end a saved name. If it doesn't, it is politeness.
    // Deleting has no undo, so there it counts only after a comma.
    if verb == "run" && !saved.contains_key(&name) {
        name = named(&pattern!(r"(?i)\s+please\s*$").replace(&found[2], ""));
    }
    if !pattern!(r"^[a-z][a-z0-9-]{0,47}$").is_match(&name) {
        return Err("Use a short workflow name with letters, numbers or hyphens.".into());
    }
    let exists = saved.contains_key(&name);
    if verb == "save" {
        if exists {
            return Err("This workflow already exists.".into());
        }
        let lines: Value = serde_json::from_str(argument.unwrap_or("")).map_err(|_| "Check the workflow JSON.")?;
        let template = compile(&lines, true)?; // refuse a bad one before saving
        let title = std::iter::once(name.clone()).chain(template.fields).collect::<Vec<_>>().join(" · ");
        // The newer form marks state words, so an old label is never read as one.
        let kept = if template.uses_states { json!({"version": 2, "steps": lines}) } else { lines };
        saved.insert(name, kept);
        return Ok(Outcome::Changed(format!("Saved {title}")));
    }
    if !exists {
        return Err("Workflow not found.".into());
    }
    if verb == "delete" {
        if single.is_some() || argument.is_some() {
            return Err("Specify only a workflow name.".into());
        }
        saved.remove(&name);
        return Ok(Outcome::Changed(format!("Deleted {name}")));
    }
    let kept = &saved[&name];
    let template = if kept["version"] == 2 { compile(&kept["steps"], true)? } else { compile(kept, false)? };
    Ok(Outcome::Run(bind(template, argument, single)?))
}

// ---- The workflow file (workflows.json in the app's data folder). ----

/// The message when the file could not be written.
pub const CANNOT_SAVE: &str = "Couldn\u{2019}t save the workflow. Check that Islet can write to its data folder.";

/// Carries out a workflow command on the saved file: reads it, and writes it again after a change.
pub fn workflow_file(directory: &std::path::Path, text: &str, voice: bool, draft: bool) -> Result<Outcome, String> {
    let file = directory.join("workflows.json"); // where the workflows live
    let mut saved: Map<String, Value> = match std::fs::read_to_string(&file) {
        Ok(content) => serde_json::from_str(&content).map_err(|_| "Check the saved workflows.")?, // must be a JSON object
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Map::new(), // nothing saved yet
        Err(_) => return Err("Check the saved workflows.".into()), // there, but unreadable: never overwrite it
    };
    let outcome = workflow(text, voice, draft, &mut saved)?; // do what was asked
    if matches!(outcome, Outcome::Changed(_)) { // only a save or delete changes the file
        std::fs::create_dir_all(directory).map_err(|_| CANNOT_SAVE)?; // the folder is not there on a new PC
        crate::skysave::save_file(&file, Value::Object(saved).to_string().as_bytes()).map_err(|_| CANNOT_SAVE)?; // safe replace
    }
    Ok(outcome) // what to show or run
}

#[cfg(test)]
mod folder_tests {
    // The first save makes the data folder.
    #[test]
    fn saves_into_a_missing_folder() {
        let base = std::env::temp_dir().join(format!("islet-wf-{}", std::process::id()));
        let directory = base.join("new");
        super::workflow_file(&directory, r#"save workflow go ["press ctrl+f"]"#, false, false).unwrap();
        assert!(directory.join("workflows.json").exists());
        let _ = std::fs::remove_dir_all(base);
    }
}

#[cfg(test)]
mod file_tests {
    use super::*; // the code above

    #[test]
    fn saves_and_reads_back() {
        let directory = std::env::temp_dir().join(format!("islet-workflows-{}", std::process::id())); // a test folder
        std::fs::create_dir_all(&directory).unwrap(); // make it
        workflow_file(&directory, r#"save workflow go ["press ctrl+f"]"#, false, false).unwrap(); // first save
        let listed = workflow_file(&directory, "list workflows", false, false); // read it again
        assert!(matches!(listed, Ok(Outcome::Listed(names)) if names == "go")); // it is there
        std::fs::write(directory.join("workflows.json"), "broken").unwrap(); // spoil the file
        assert!(workflow_file(&directory, "list workflows", false, false).is_err()); // refused
        std::fs::remove_dir_all(&directory).unwrap(); // tidy up
    }
}

#[cfg(test)] // only built when testing
mod tests {
    use super::*; // everything above

    // Runs a typed command.
    fn typed(text: &str, saved: &mut Map<String, Value>) -> Result<Outcome, String> {
        workflow(text, false, false, saved)
    }

    #[test]
    fn save_run_delete() {
        let mut saved = Map::new();
        let save = r#"save workflow find it ["press ctrl+f", "type {{query}}", "expect checked Box"]"#;
        assert!(matches!(typed(save, &mut saved), Ok(Outcome::Changed(m)) if m == "Saved find-it · query"));
        assert!(typed(save, &mut saved).is_err()); // never overwritten
        let Ok(Outcome::Run(lines)) = typed("run workflow find it with cats", &mut saved) else { panic!() };
        assert_eq!(lines[1].step["text"], "cats");
        assert_eq!(lines[2].step["text"], "Box");
        assert!(lines[2].condition.is_some());
        assert!(typed("run workflow find it", &mut saved).is_err()); // input missing
        assert!(matches!(typed("list workflows", &mut saved), Ok(Outcome::Listed(m)) if m == "find-it"));
        assert!(workflow("delete workflow find it", true, false, &mut saved).is_err()); // not by voice
        assert!(typed("delete workflow find it", &mut saved).is_ok());
        assert!(saved.is_empty());
    }

    #[test]
    fn bad_lines() {
        assert!(compile(&json!([]), true).is_err());
        assert!(compile(&json!(["type hello"]), true).is_err()); // typing needs an input
        assert!(compile(&json!(["dance"]), true).is_err());
        assert!(is_workflow("run workflow x") && !is_workflow("open chrome"));
    }
}
