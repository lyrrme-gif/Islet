// skyshortcuts.rs: phrases that each mean one key press, scroll or click. A Rust translation of Opensky's app/shortcuts.js (Windows keys only), MIT, licence notice in THIRD_PARTY.md.

use crate::skycommands::Step; // the kinds of command
use regex::Regex; // text patterns
use std::sync::LazyLock; // build a pattern once

// Phrase and the keys it presses.
const KEYS: [(&str, &str); 29] = [
    ("new tab", "primary+t"), ("open a new tab", "primary+t"), ("open new tab", "primary+t"), // new tab
    ("next tab", "ctrl+tab"), ("previous tab", "ctrl+shift+tab"), ("last tab", "primary+9"), // move between tabs
    ("reopen closed tab", "primary+shift+t"), ("reopen the last tab", "primary+shift+t"), // bring a tab back
    ("address bar", "primary+l"), ("select the address bar", "primary+l"), ("focus the address bar", "primary+l"), // address bar
    ("find on page", "primary+f"), ("find on this page", "primary+f"), // search the page
    ("zoom in", "primary+="), ("zoom out", "primary+-"), ("reset zoom", "primary+0"), ("actual size", "primary+0"), // zoom
    ("page down", "pagedown"), ("page up", "pageup"), ("select all", "primary+a"), // pages and selecting
    ("copy selection", "primary+c"), ("copy the selection", "primary+c"), ("copy selected text", "primary+c"), // copy
    ("bold the selection", "primary+b"), ("bold selected text", "primary+b"), // bold
    ("italicize the selection", "primary+i"), ("italicize selected text", "primary+i"), // italic
    ("underline the selection", "primary+u"), ("underline selected text", "primary+u"), // underline
];
// Phrases whose Windows keys differ from the Mac ones.
const NAVIGATION: [(&str, &str); 11] = [
    ("go back", "alt+left"), ("go forward", "alt+right"), ("switch apps", "alt+tab"), // back, forward, other app
    ("scroll to the top", "ctrl+home"), ("scroll to the bottom", "ctrl+end"), // ends of a page
    ("start of line", "home"), ("end of line", "end"), // ends of a line
    ("select to the start of the line", "shift+home"), ("select to the end of the line", "shift+end"), // select to an end
    ("select previous word", "ctrl+shift+left"), ("select next word", "ctrl+shift+right"), // select a word
];

// "go to the next tab"
static RELATIVE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(?:go|switch) to (?:the )?((?:next|previous|last) tab)$").unwrap());
// "tab 3"
static TAB: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(?:go to |switch to )?tab ([1-9])$").unwrap());
// "press the left arrow"
static ARROW: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^press (?:the )?(left|right|up|down) arrow(?: key)?$").unwrap());
// "scroll down a bit"
static SCROLL: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^scroll (up|down)(?: (a (?:little(?: bit)?|bit)(?: more)?|more|again|[0-9]+))?$").unwrap());
// "right click", "double-click"
static CLICK: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(?:right|double)[ -]click$").unwrap());
// "take a screenshot"
static SHOT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(?:take a |copy a )?screenshot$").unwrap());

// The command for a tidied phrase, if it is one of these.
pub fn shortcut(text: &str) -> Option<Step> {
    let press = |keys: &str| Some(Step::Press(keys.to_string())); // make a key press
    if let Some((_, keys)) = NAVIGATION.iter().chain(KEYS.iter()).find(|(phrase, _)| *phrase == text) {
        return press(keys); // a fixed phrase
    }
    if let Some(found) = RELATIVE.captures(text) {
        return shortcut(&found[1]); // same as "next tab"
    }
    if let Some(found) = TAB.captures(text) {
        return press(&format!("primary+{}", &found[1])); // tab number
    }
    if let Some(found) = ARROW.captures(text) {
        return press(&found[1]); // the arrow key
    }
    if let Some(found) = SCROLL.captures(text) {
        // How far: a little, a normal amount, or the number said.
        let dy = match found.get(2).map(|m| m.as_str()) {
            Some(amount) if amount.starts_with("a ") => 200,
            None | Some("more") | Some("again") => 600,
            Some(number) => number.parse().unwrap_or(i64::MAX), // too many digits = as far as possible
        };
        return Some(Step::Scroll(if &found[1] == "up" { -dy } else { dy })); // up is negative
    }
    if CLICK.is_match(text) {
        return Some(if text.starts_with("right") { Step::RightClick } else { Step::DoubleClick });
    }
    SHOT.is_match(text).then_some(Step::Screenshot) // a picture of the whole screen
}
