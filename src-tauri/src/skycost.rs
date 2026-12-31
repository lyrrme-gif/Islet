// skycost.rs: decides whether a mistake would cost something. A Rust translation of Opensky's app/controls/cost.js, MIT, licence notice in THIRD_PARTY.md.
// The word lists are in skycost.json (made from Opensky's own patterns). Windows only, so the Mac branches are left out.
#![allow(dead_code)] // used once the Guard is here

use fancy_regex::Regex; // text patterns that can also look behind and ahead
use serde_json::Value; // steps and word lists are JSON
use std::collections::HashMap; // name -> pattern
use std::sync::LazyLock; // build once
use unicode_normalization::UnicodeNormalization; // one spelling for letters with marks

// What a model may claim a step does.
pub const DECLARED: [&str; 6] = ["pay", "delete", "run", "send", "move", "agree"];
// The first match wins, so the most expensive reading is the one we ask about.
const ORDER: [&str; 7] = ["pay", "delete", "run", "send", "record", "move", "agree"];

// All the patterns, built from the data file.
struct Words {
    latin: Vec<(String, Regex)>,      // whole words, per kind, in order
    unspaced: HashMap<String, Regex>, // scripts written without spaces
    other: HashMap<String, Regex>,    // every single pattern, by name
}

// Builds the patterns the first time they are needed.
static WORDS: LazyLock<Words> = LazyLock::new(|| {
    let data: Value = serde_json::from_str(include_str!("skycost.json")).expect("skycost.json"); // read the lists
    let build = |v: &Value| Regex::new(v.as_str().expect("a pattern")).expect("a valid pattern"); // text -> pattern
    let latin = data["latin"].as_array().expect("latin").iter().map(|p| (p[0].as_str().expect("a kind").to_string(), build(&p[1]))).collect(); // [kind, pattern] pairs
    let unspaced = data["unspaced"].as_object().expect("unspaced").iter().map(|(k, v)| (k.clone(), build(v))).collect(); // kind -> pattern
    let other = data.as_object().expect("lists").iter().filter(|(_, v)| v.is_string()).map(|(k, v)| (k.clone(), build(v))).collect(); // the plain ones
    Words { latin, unspaced, other }
});

// Does the named pattern match? "unsure" is the answer if the search gives up; callers pick the careful one.
fn has(name: &str, text: &str, unsure: bool) -> bool {
    WORDS.other[name].is_match(text).unwrap_or(unsure)
}

// An app can send a letter as two characters, unusual spaces, or marks that nobody sees.
fn plain(written: &str) -> String {
    let seen: String = written
        .nfc() // join letters with their marks
        .filter(|c| !matches!(c, '\u{ad}' | '\u{200b}' | '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}' | '\u{2066}'..='\u{2069}' | '\u{feff}')) // drop the unseen marks
        .collect();
    seen.split_whitespace().collect::<Vec<_>>().join(" ") // single spaces, trimmed
}

// "Accept" alone counts, unless it is about cookies.
fn accepting(name: &str, around: &[&str]) -> bool {
    if has("aboutCookies", name, false) {
        return false; // a cookie button
    }
    if has("terms", name, true) {
        return true; // accepts terms by name
    }
    // Plain "Accept", with nothing about cookies next to it.
    has("accepts", name, true) && !around.iter().any(|o| has("aboutCookies", o, false) || has("refusesAll", o, false))
}

// What a button's name says it does. "around" has the names of what is near it.
pub fn named(written: &str, around: &[&str]) -> Option<&'static str> {
    let name = plain(written);
    if name.is_empty() || has("harmless", &name, false) {
        return None; // nothing, or only opens a page or sorts
    }
    for (kind, pattern) in &WORDS.latin {
        let spaced = pattern.is_match(&name).unwrap_or(true); // a search that gives up asks
        let joined = WORDS.unspaced.get(kind).is_some_and(|p| p.is_match(&name).unwrap_or(true)); // no-space scripts
        if spaced || joined {
            if kind == "agree" && has("cookies", &name, false) {
                return None; // allowing cookies can be undone
            }
            return ORDER.iter().copied().find(|k| k == kind); // the same word, as a fixed text
        }
    }
    accepting(&name, around).then_some("agree")
}

// A link as long as a headline is content, unless the word is at one of its ends.
fn content(role: &str, name: &str) -> bool {
    if role != "link" {
        return false; // only links
    }
    let words: Vec<&str> = name.split_whitespace().collect();
    let joined = name.chars().any(|c| matches!(c, '\u{1100}'..='\u{11ff}' | '\u{3040}'..='\u{30ff}' | '\u{3400}'..='\u{9fff}' | '\u{ac00}'..='\u{d7af}')); // Asian scripts
    let letters: Vec<char> = name.chars().collect();
    if joined && letters.len() > 20 {
        let start: String = letters[..8].iter().collect(); // first 8
        let end: String = letters[letters.len() - 8..].iter().collect(); // last 8
        return named(&start, &[]).is_none() && named(&end, &[]).is_none();
    }
    if words.len() > 8 {
        let start = words[..3].join(" "); // first three words
        let end = words[words.len() - 2..].join(" "); // last two
        return named(&start, &[]).is_none() && named(&end, &[]).is_none();
    }
    name.eq_ignore_ascii_case("wissen") // German news sites name their science page so
}

// Return and Space press whatever is focused, so they need to know where.
fn submits(step: &Value, app: Option<&str>) -> Option<&'static str> {
    let Some(app) = app else { return Some("unknown") }; // no idea where
    if has("terminals", app, true) {
        return Some("run"); // runs a command
    }
    if has("messengers", app, true) {
        return Some("send"); // sends a message
    }
    (step["effect"].as_str() != Some("none")).then_some("unknown")
}

// What a key press could cost.
fn key(step: &Value, app: Option<&str>) -> Option<&'static str> {
    let chord = step["text"].as_str().unwrap_or("").to_lowercase();
    if chord == "enter" || chord == "space" {
        return submits(step, app);
    }
    if chord == "shift+enter" {
        return None; // only a new line
    }
    if chord.ends_with("+enter") {
        return Some("send");
    }
    let mut held: Vec<&str> = chord.split('+').collect(); // the keys of the chord
    let last = held.pop().unwrap_or(""); // the one that is not held
    if last == "delete" || last == "backspace" {
        if chord == "backspace" {
            return None; // erases a letter
        }
        if chord == "delete" && app.is_some_and(|a| !has("files", a, false)) {
            return None; // outside the file manager it erases a letter
        }
        return Some("delete");
    }
    if !has("commands", &chord, false) {
        return (!has("editing", &chord, false)).then_some("unknown");
    }
    let ctrl = held.contains(&"ctrl");
    let primary = ctrl || held.contains(&"primary"); // on Windows both mean Ctrl
    let alt = held.contains(&"alt");
    if last == "d" && primary && held.contains(&"shift") && app.is_some_and(|a| has("mail", a, true)) {
        return Some("send"); // the mail apps' send shortcut
    }
    if last == "v" && primary && alt {
        return Some("move"); // moves copied files
    }
    // A pasted line break runs the command in front of it.
    if last == "v" && primary && !alt {
        return match app {
            None => Some("unknown"),
            Some(a) => has("terminals", a, true).then_some("run"),
        };
    }
    None
}

// Why this step could cost something, or None if it couldn't. "item" is (role, name) of the control; "app" the program.
pub fn cost(step: &Value, item: Option<(&str, &str)>, around: &[&str], app: Option<&str>) -> Option<&'static str> {
    let mut found: Vec<&str> = Vec::new(); // every reason seen
    let item = item.filter(|(role, _)| *role != "listitem"); // a list entry's name is content
    let action = step["action"].as_str().unwrap_or("");
    let effect = step["effect"].as_str();
    if action == "record" {
        found.push("record");
    }
    if let Some(said) = DECLARED.iter().find(|d| effect == Some(**d)) {
        found.push(said); // the model's own claim only adds
    }
    if action == "click" || action == "double_click" {
        let kind = item.and_then(|(_, name)| named(name, around));
        match (kind, item) {
            (Some(kind), Some((role, name))) if effect != Some("none") || !content(role, name) => found.push(kind),
            (None, None) if effect != Some("none") => found.push("unknown"), // nobody knows what this click does
            _ => {}
        }
    }
    if action == "press" {
        found.extend(key(step, app));
    }
    if action == "type" && step["text"].as_str().is_some_and(|t| t.contains(['\r', '\n'])) {
        found.extend(submits(step, app)); // a line break presses Enter
    }
    ORDER.iter().copied().find(|k| found.contains(k)).or_else(|| found.contains(&"unknown").then_some("unknown"))
}

// For money, deletion, commands and unknown keys the voice must say the question's number too.
pub fn needs_number(step: &Value, kind: &str) -> bool {
    ["pay", "delete", "run"].contains(&kind) || (kind == "unknown" && !step["action"].as_str().unwrap_or("").contains("click"))
}

#[cfg(test)]
mod tests {
    use super::*; // everything above

    // The expected answers were made by running Opensky's JavaScript.
    fn cases() -> Value {
        serde_json::from_str(include_str!("skycost_cases.json")).expect("cases")
    }

    // A list of texts from JSON.
    fn texts(v: &Value) -> Vec<&str> {
        v.as_array().map(|a| a.iter().filter_map(Value::as_str).collect()).unwrap_or_default()
    }

    #[test]
    fn button_names_match_the_original() {
        let all = cases();
        let wrong: Vec<String> = all["names"].as_array().unwrap().iter().filter_map(|c| {
            let got = named(c[0].as_str().unwrap(), &texts(&c[1]));
            (got != c[2].as_str()).then(|| format!("{c} got {got:?}"))
        }).collect();
        assert!(wrong.is_empty(), "{} wrong: {:#?}", wrong.len(), &wrong[..wrong.len().min(15)]);
    }

    #[test]
    fn steps_match_the_original() {
        let all = cases();
        let wrong: Vec<String> = all["steps"].as_array().unwrap().iter().filter_map(|c| {
            let item = c[1].is_object().then(|| (c[1]["role"].as_str().unwrap_or(""), c[1]["name"].as_str().unwrap_or("")));
            let got = cost(&c[0], item, &texts(&c[2]), c[3].as_str());
            (got != c[4].as_str()).then(|| format!("{c} got {got:?}"))
        }).collect();
        assert!(wrong.is_empty(), "{} wrong: {:#?}", wrong.len(), &wrong[..wrong.len().min(15)]);
    }
}
