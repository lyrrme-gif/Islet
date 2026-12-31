// skycommands.rs: how spoken or typed words become a command. A Rust translation of Opensky's app/commands.js, MIT, licence notice in THIRD_PARTY.md.
// Ported so far: app nicknames, key names, local(), cleanTranscript, navigation and the follow-up after a scroll. Not used by the engine yet.

use crate::skylanguages::{quick_command, spoken, without_command_prefix}; // tidy the words, the phrasebook
use crate::skyshortcuts::shortcut; // fixed phrases
use regex::Regex; // text patterns
use std::sync::LazyLock; // build a pattern once
use std::time::{Duration, Instant}; // how long ago the last scroll was

// Names people and models use for the same program ("google chrome" means chrome).
const APP_ALIASES: [(&str, &str); 17] = [("safari", "browser"), ("web browser", "browser"), ("default browser", "browser"), ("google chrome", "chrome"), ("microsoft edge", "edge"), ("microsoft word", "word"), ("microsoft excel", "excel"), ("microsoft teams", "teams"), ("visual studio code", "vscode"), ("vs code", "vscode"), ("finder", "files"), ("file explorer", "files"), ("system settings", "settings"), ("system preferences", "settings"), ("photo booth", "camera"), ("apple music", "music"), ("windows explorer", "files")];
// Other spellings of key names, and the one we keep.
const KEY_ALIASES: [(&str, &str); 45] = [("control", "ctrl"), ("ctl", "ctrl"), ("cmd", "primary"), ("command", "primary"), ("win", "meta"), ("windows", "meta"), ("super", "meta"), ("os", "meta"), ("gui", "meta"), ("option", "alt"), ("opt", "alt"), ("return", "enter"), ("cr", "enter"), ("esc", "escape"), ("del", "delete"), ("bs", "backspace"), ("spacebar", "space"), ("space bar", "space"), ("arrowup", "up"), ("arrow_up", "up"), ("arrow up", "up"), ("arrowdown", "down"), ("arrow_down", "down"), ("arrow down", "down"), ("arrowleft", "left"), ("arrow_left", "left"), ("arrow left", "left"), ("arrowright", "right"), ("arrow_right", "right"), ("arrow right", "right"), ("pgup", "pageup"), ("page_up", "pageup"), ("page up", "pageup"), ("prior", "pageup"), ("pgdn", "pagedown"), ("page_down", "pagedown"), ("page down", "pagedown"), ("next", "pagedown"), ("equal", "="), ("equals", "="), ("minus", "-"), ("dash", "-"), ("hyphen", "-"), ("comma", ","), ("period", ".")];
// The rest of the same list.
const MORE_KEY_ALIASES: [(&str, &str); 7] = [("dot", "."), ("slash", "/"), ("forwardslash", "/"), ("bracketleft", "["), ("leftbracket", "["), ("bracketright", "]"), ("rightbracket", "]")];
// The keys that hold others down.
const MODIFIERS: [&str; 5] = ["primary", "ctrl", "alt", "shift", "meta"];
// Keys with a word for a name.
const NAMED_KEYS: [&str; 13] = ["space", "enter", "tab", "escape", "backspace", "delete", "home", "end", "left", "right", "up", "down", "pageup"];

// Capitals and doubled spaces do not matter.
fn tidy(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase()
}

// The program meant by a name.
pub fn app_name(text: &str) -> String {
    let name = tidy(text);
    let name = name.strip_suffix(".app").unwrap_or(&name);
    APP_ALIASES.iter().find(|(from, _)| *from == name).map_or(name, |(_, to)| to).to_string()
}

// Write a shortcut one way. Empty parts stay, so "ctrl++a" is refused later instead of being repaired.
pub fn normalize_shortcut(value: &str) -> String {
    tidy(value)
        .split('+')
        .map(str::trim)
        .map(|part| KEY_ALIASES.iter().chain(MORE_KEY_ALIASES.iter()).find(|(from, _)| *from == part).map_or(part, |(_, to)| to))
        .collect::<Vec<_>>()
        .join("+")
}

// Is it one key, or up to four held keys and one key? Held keys alone do not count.
pub fn is_chord(value: &str) -> bool {
    let lower = value.to_lowercase();
    let parts: Vec<&str> = lower.split('+').map(str::trim).collect();
    let Some((key, held)) = parts.split_last() else { return false };
    let one_sign = key.len() == 1 && key.chars().all(|c| c.is_ascii_alphanumeric() || ",./=[]-".contains(c));
    held.len() <= 4 && held.iter().all(|h| MODIFIERS.contains(h)) && (one_sign || NAMED_KEYS.contains(key) || *key == "pagedown")
}

// One understood command.
#[derive(Debug, Clone, PartialEq)]
pub enum Step {
    Type(String),  // type this text
    Label(String), // put this label on the screen
    Open(String),  // open this app or folder
    Press(String), // press these keys
    Scroll(i64),   // scroll, negative is up
    Click,         // click
    RightClick,    // right click
    DoubleClick,   // double click
    Screenshot,    // copy the whole screen
    Record(u64),   // record for this many seconds
}

// Folders that may be opened by name.
pub const FOLDERS: [&str; 5] = ["desktop", "downloads", "documents", "pictures", "videos"];
// Apps that may be opened by name (the last six come from the Windows app list).
pub const APPS: [&str; 21] = ["calendar", "mail", "calculator", "notes", "files", "browser", "settings", "music", "camera", "spotify", "chrome", "slack", "discord", "textedit", "notepad", "edge", "word", "excel", "vscode", "whatsapp", "teams"];

// "type hello"
static TYPE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^type ([\s\S]+)$").unwrap());
// "label this"
static LABEL: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^label ([\s\S]+)$").unwrap());
// "open Chrome" in Chinese
static CHINESE_CHROME: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^(?:打开|打開|开启|開啟) *(?:Google +)?Chrome[。！.!]?$").unwrap());
// "press the left key" in Chinese
static CHINESE_ARROW: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^按下?向([左右上下])[键鍵][。！.!]?$").unwrap());
// "open my pictures folder"
static OPEN: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^open (?:up )?(?:(?:my|the) )?([a-z ]+?)(?: (app|folder))?$").unwrap());
// "press enter"
static PRESS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^press ([\s\S]+)$").unwrap());
// "left arrow key" means "left"
static ARROW_NAME: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(left|right|up|down) arrow(?: key)?$").unwrap());
// "record 10 seconds"
static RECORD: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^record ([0-9]+)(?: seconds?)?$").unwrap());
// A period that is itself a key: "primary+." or "press ."
static PERIOD_KEY: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[+\s]\.$").unwrap());
// The end marks of a sentence.
static END_MARKS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[.!?。]+$").unwrap());
// A line that ends with "with"
static ENDS_WITH: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)\swith$").unwrap());
// "run workflow ..."
static RUN_WORKFLOW: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^run\s+workflow\s+").unwrap());

// Speech writes "Ctrl-C" for "Ctrl C": a hyphen after a letter and before a letter or number becomes a space.
fn split_hyphens(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect(); // one by one
    let joins = |i: usize| i > 0 && chars[i - 1].is_ascii_alphabetic() && chars.get(i + 1).is_some_and(|c| c.is_ascii_alphanumeric()); // is this hyphen between words?
    chars.iter().enumerate().map(|(i, &c)| if c == '-' && joins(i) { ' ' } else { c }).collect()
}

// Put back the plus signs speech leaves out: "command shift+p" -> "primary+shift+p".
fn add_pluses(press: &str) -> String {
    let parts = press.split('+').map(|part| {
        let mut words: Vec<&str> = part.split(' ').collect(); // the words of this part
        let mut held: Vec<String> = Vec::new(); // held keys found at the front
        while held.len() < 4 && words.len() > 1 {
            let key = normalize_shortcut(words[0]); // usual spelling
            if !MODIFIERS.contains(&key.as_str()) {
                break; // not a held key, so the key name starts here
            }
            held.push(key);
            words.remove(0);
        }
        let joined = words.join(" "); // the key name
        let name = ARROW_NAME.replace(&joined, "$1"); // "left arrow" -> "left"
        held.push(normalize_shortcut(&name));
        held.join("+")
    });
    parts.collect::<Vec<_>>().join("+")
}

// Words that can be understood without asking the model. None = leave it to the model.
pub fn local(input: &str, language: &str) -> Option<Step> {
    if let Some(found) = TYPE.captures(input.trim_start()) {
        if !found[1].trim().is_empty() {
            return Some(Step::Type(found[1].to_string())); // the text exactly as said
        }
    }
    if let Some(found) = LABEL.captures(input.trim()) {
        return Some(Step::Label(found[1].to_string()));
    }
    if ["auto", "zh", "zh-Hans", "zh-Hant"].contains(&language) {
        if CHINESE_CHROME.is_match(input.trim()) {
            return Some(Step::Open("chrome".to_string()));
        }
        if let Some(found) = CHINESE_ARROW.captures(input.trim()) {
            // Which of left, right, up, down.
            let arrow = match &found[1] {
                "左" => "left",
                "右" => "right",
                "上" => "up",
                _ => "down",
            };
            return Some(Step::Press(arrow.to_string()));
        }
    }
    let text = spoken(input); // small letters, no polite words
    if let Some(found) = OPEN.captures(&text) {
        let kind = found.get(2).map(|m| m.as_str()); // "app", "folder" or neither
        // Speech sometimes drops the s of "my Downloads folder".
        let name = if kind == Some("folder") && &found[1] == "download" { "downloads".to_string() } else { app_name(&found[1]) };
        if (kind != Some("app") && FOLDERS.contains(&name.as_str())) || (kind != Some("folder") && APPS.contains(&name.as_str())) {
            return Some(Step::Open(name)); // only listed names
        }
    }
    if let Some(step) = shortcut(&text) {
        return Some(step);
    }
    let one_spaced = input.split_whitespace().collect::<Vec<_>>().join(" "); // one space between words
    // Try the words as said, then without polite words, then fully tidied.
    for candidate in [input.trim().to_string(), without_command_prefix(&one_spaced), text.clone()] {
        let Some(chord) = PRESS.captures(&candidate) else { continue }; // must start with "press"
        let mut press = normalize_shortcut(&split_hyphens(&chord[1]));
        if press.contains(' ') {
            press = add_pluses(&press);
        }
        if is_chord(&press) {
            return Some(Step::Press(press)); // only a real key or shortcut
        }
    }
    if text == "click" {
        return Some(Step::Click);
    }
    if let Some(found) = RECORD.captures(&text) {
        return Some(Step::Record(found[1].parse().unwrap_or(u64::MAX)));
    }
    quick_command(input, language) // last: the phrasebook
}

// Tidy what speech recognition wrote, without losing a period that is a key.
pub fn clean_transcript(input: &str, language: &str) -> String {
    let line = input.trim();
    if PERIOD_KEY.is_match(line) && matches!(local(line, language), Some(Step::Press(keys)) if keys.ends_with('.')) {
        return line.to_string(); // the period is the key
    }
    let cleaned = END_MARKS.replace(line, "").trim_end().to_string(); // cut the end marks
    if ENDS_WITH.is_match(&cleaned) && RUN_WORKFLOW.is_match(&without_command_prefix(&cleaned)) {
        return line.to_string(); // "run workflow x with ..." keeps its dots
    }
    cleaned
}

// Shortcuts that only move around (zoom, tabs, pages, arrows).
static MOVING_KEYS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(?:primary\+[0-9tfl=-]|ctrl\+(?:shift\+)?tab|pageup|pagedown|left|right|up|down)$").unwrap());
// "a little more" after a scroll
static MORE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(?:a little more|a bit more|scroll a little more)$").unwrap());
// The same in Chinese
static CHINESE_MORE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(?:再滚动一点|再滾動一點|再捲動一點)[。！？.!?]?$").unwrap());
// "press next" or "press prior": a person means a button with that name
static PRESS_NEXT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^press (?:next|prior)$").unwrap());

// Is it a move that is safe to run here after a short pause?
pub fn is_navigation(step: &Step) -> bool {
    match step {
        Step::Scroll(_) | Step::Open(_) => true,     // scrolling and opening
        Step::Press(keys) => MOVING_KEYS.is_match(keys), // only the moving shortcuts
        _ => false,                                  // everything else is not
    }
}

// Remembers the last scroll, so "a little more" knows which way to go.
#[derive(Default)]
pub struct LocalCommands {
    previous: Option<(Instant, i64)>, // when it happened, and -1 (up) or 1 (down)
}

impl LocalCommands {
    // Forget the last scroll.
    pub fn reset(&mut self) {
        self.previous = None;
    }

    // Understand the words and use up the follow-up.
    pub fn take(&mut self, input: &str, language: &str, now: Instant) -> Option<Step> {
        let step = self.peek(input, language, now); // the answer
        self.reset(); // one chance only
        step
    }

    // The same answer, without using up the follow-up.
    pub fn peek(&self, input: &str, language: &str, now: Instant) -> Option<Step> {
        let words = spoken(input); // small letters, no polite words
        if let Some((at, direction)) = self.previous {
            let soon = now.duration_since(at) < Duration::from_secs(15); // still fresh?
            let chinese = ["auto", "zh", "zh-Hans", "zh-Hant"].contains(&language) && CHINESE_MORE.is_match(input.trim());
            if soon && (MORE.is_match(&words) || chinese) {
                return Some(Step::Scroll(direction * 200)); // a small scroll, same way
            }
        }
        if PRESS_NEXT.is_match(&words) {
            return None; // leave it to the model
        }
        local(input, language)
    }

    // Call after a command ran, so a scroll can be followed up.
    pub fn completed(&mut self, step: &Step, now: Instant) {
        if let Step::Scroll(amount) = step {
            if *amount != 0 {
                self.previous = Some((now, amount.signum()));
            }
        }
    }
}

// Checks for the follow-up and the moving commands.
#[cfg(test)]
mod follow_up_tests {
    use super::*;

    #[test]
    fn a_little_more_follows_a_scroll_once() {
        let start = Instant::now(); // a made-up clock starting here
        let mut commands = LocalCommands::default();
        assert_eq!(commands.peek("a little more", "auto", start), None); // nothing to follow
        commands.completed(&Step::Scroll(-600), start);
        assert_eq!(commands.take("a little more。", "auto", start), Some(Step::Scroll(-200)));
        assert_eq!(commands.take("a little more", "auto", start), None); // used up
        commands.completed(&Step::Scroll(600), start);
        assert_eq!(commands.peek("再滚动一点。", "zh", start), Some(Step::Scroll(200)));
        assert_eq!(commands.peek("a bit more", "auto", start + Duration::from_secs(15)), None); // too late
    }

    #[test]
    fn only_moves_count_as_navigation() {
        assert_eq!(LocalCommands::default().peek("press next", "auto", Instant::now()), None);
        assert!(is_navigation(&Step::Press("ctrl+shift+tab".to_string())));
        assert!(is_navigation(&Step::Open("chrome".to_string())));
        assert!(!is_navigation(&Step::Press("enter".to_string())));
        assert!(!is_navigation(&Step::Click));
    }
}

// Checks run by "cargo test skycommands".
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn names_and_keys() {
        assert_eq!(app_name("  Google   Chrome.app"), "chrome");
        assert_eq!(app_name("Spotify"), "spotify");
        assert_eq!(normalize_shortcut("Control + Page Down"), "ctrl+pagedown");
        assert!(is_chord("ctrl+shift+p") && is_chord("enter") && is_chord("primary+."));
        assert!(!is_chord("ctrl") && !is_chord("ctrl++a") && !is_chord("+delete") && !is_chord("hello"));
    }
}

// Cases ported from Opensky's test/shortcuts.test.js and test/languages.test.js.
#[cfg(test)]
mod local_tests {
    use super::*;

    // Shorter ways to write the expected answers.
    fn open(name: &str) -> Option<Step> {
        Some(Step::Open(name.to_string()))
    }
    fn press(keys: &str) -> Option<Step> {
        Some(Step::Press(keys.to_string()))
    }

    #[test]
    fn opens_only_listed_names() {
        for (input, name) in [("Hey Opensky, can you open Chrome?", "chrome"), ("Hey, Open Sky, can you open Chrome?", "chrome"), ("Opensky, please open my Downloads folder.", "downloads"), ("Open my download folder.", "downloads"), ("Could you open pictures, please?", "pictures"), ("Please can you open Chrome?", "chrome"), ("Open Safari", "browser"), ("Open up Finder.", "files"), ("open the calculator app", "calculator"), ("Can you open System Settings?", "settings")] {
            assert_eq!(local(input, "auto"), open(name), "{input}");
        }
        for input in ["open ../Documents", "open the chrome folder", "open https://example.com", "don't open Chrome", "open the downloads app", "open my download", "open my download folder and delete the contents", "open the safari folder", "open app", "open up", "open google chrome and safari", "click and scroll down", "press enter then click", "Please don't press primary+.", "Please press primary+. then click", "Could you press primary+", "scroll more", "scroll up if needed", "double click the second one", "scroll down, then go back up", "go to the next tab and close it"] {
            assert_eq!(local(input, "auto"), None, "{input}");
        }
    }

    #[test]
    fn presses_spoken_shortcuts() {
        for (input, keys) in [("press control+enter", "ctrl+enter"), ("press Option + Arrow Right", "alt+right"), ("Hey Opensky, press cmd+tab.", "primary+tab"), ("Press Command A", "primary+a"), ("Press Shift Tab.", "shift+tab"), ("Press Command Shift + P", "primary+shift+p"), ("Press Ctrl + Shift Page Down.", "ctrl+shift+pagedown"), ("Press Ctrl+Left Arrow", "ctrl+left"), ("Please press Alt + Left Arrow Key.", "alt+left"), ("Press Command-Up-Arrow", "primary+up"), ("press command .", "primary+."), ("Press Ctrl-C.", "ctrl+c"), ("Press Alt-Tab, please.", "alt+tab"), ("Press Page-Down.", "pagedown"), ("Press Ctrl -.", "ctrl+-"), ("go back", "alt+left"), ("go to the next tab", "ctrl+tab"), ("switch to tab 3", "primary+3")] {
            assert_eq!(local(input, "auto"), press(keys), "{input}");
        }
        for input in ["press command", "press a b", "press shift tab twice", "press control a and click", "don't press command a", "press ctrl ++ a", "press command shift +", "press ctrl++left arrow", "press a-b", "press ctrl-", "press shift", "press f5"] {
            assert_eq!(local(input, "auto"), None, "{input}");
        }
    }

    #[test]
    fn other_languages_and_typing() {
        assert_eq!(local("打开chrome", "auto"), open("chrome"));
        assert_eq!(local("按向左键。", "zh"), press("left"));
        assert_eq!(local("打开chrome", "en"), None);
        assert_eq!(local("向上滚动", "zh-Hans"), Some(Step::Scroll(-600)));
        assert_eq!(local("Abre a calculadora", "pt-PT"), open("calculator"));
        assert_eq!(local("مَرِّرْ لِلْأَسْفَلِ", "ar"), Some(Step::Scroll(600)));
        assert_eq!(local("افتح المتصفح", "de"), None);
        assert_eq!(local("scroll down", "ja"), Some(Step::Scroll(600)));
        assert_eq!(local("type café 日本語!", "hi"), Some(Step::Type("café 日本語!".to_string())));
        assert_eq!(local("scroll up a little", "auto"), Some(Step::Scroll(-200)));
    }

    #[test]
    fn keeps_a_period_that_is_a_key() {
        assert_eq!(clean_transcript(" Scroll down. ", "auto"), "Scroll down");
        assert_eq!(clean_transcript("press primary+.", "auto"), "press primary+.");
        assert_eq!(clean_transcript("run workflow note with ...", "auto"), "run workflow note with ...");
    }
}
