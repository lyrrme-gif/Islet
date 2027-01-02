// skynumbers.rs: "show numbers", "click 7", and which button keeps which number.
// A Rust translation of Opensky's app/controls/numbers.js, MIT, licence notice in THIRD_PARTY.md. Not used by the engine yet.
// Running a choice is at the bottom (Numbers).

use crate::skylanguages::spoken; // tidies the words
use crate::skyguardclass::{Controls, Guard, STOPPED}; // the safety check
use serde_json::Value; // the step to send
use regex::Regex; // text patterns
use std::sync::LazyLock; // build once

const LIMIT: usize = 48; // the most numbers ever shown

// What was asked. Pick(0) means "a number was meant but not understood": guess nothing, ask no model.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Choice {
    Show,
    Hide,
    Pick(usize),
}

// "zero" to "forty nine"; the place in the list is the value.
static WORDS: LazyLock<Vec<String>> = LazyLock::new(|| {
    let mut words: Vec<String> = "zero one two three four five six seven eight nine ten eleven twelve thirteen fourteen fifteen sixteen seventeen eighteen nineteen".split(' ').map(String::from).collect();
    for tens in ["twenty", "thirty", "forty"] {
        words.push(tens.to_string()); // the round number
        for one in 1..10 {
            words.push(format!("{tens} {}", words[one])); // "twenty one"
        }
    }
    words
});
// The same in Chinese.
static CHINESE: LazyLock<Vec<String>> = LazyLock::new(|| {
    let mut numbers: Vec<String> = "零一二三四五六七八九".chars().map(String::from).collect();
    for tens in ["十", "二十", "三十", "四十"] {
        numbers.push(tens.to_string()); // the round number
        for one in 1..10 {
            numbers.push(format!("{tens}{}", numbers[one])); // tens then ones
        }
    }
    numbers
});
// After a number, these still sound like a choice with something added.
const ADDED: [&str; 12] = ["and", "or", "then", "plus", "once", "twice", "again", "now", "also", "but", "before", "after"];
const ADDED_MORE: [&str; 2] = ["button", "buttons"];

static DIGITS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[1-9][0-9]?$").unwrap()); // 1 to 99
static ALL_DIGITS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[0-9]+$").unwrap()); // only digits
static NAME: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(?:[0-9]+(?:[a-z]+|%|:[0-9]+)|[a-z]{2,})$").unwrap()); // looks like a name
static CN_SHOW: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(?:显示编号|顯示編號)$").unwrap()); // show numbers
static CN_HIDE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(?:隐藏编号|隱藏編號)$").unwrap()); // hide numbers
static CN_PICK: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?s)^(?:点击编号|點擊編號) *(.*)$").unwrap()); // click number ...
static CN_CLICK: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(?:点击|點擊)").unwrap()); // click ...
static SHOW: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^show (?:the )?numbers$").unwrap());
static HIDE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^hide (?:the )?numbers$").unwrap());
static CLICK: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^click (?:number )?(.+)$").unwrap());
static CLICK_NUMBER: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^click number(?:(?-u:\b)|\p{Nd})").unwrap());
static PAUSED: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^([a-z]+)[.,;:!?]+(?: |$)").unwrap()); // "two, twice"
static CLICK_DIGIT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^click (?:[+\-#] ?)?\p{Nd}").unwrap());
static FIRST_WORD: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^([a-z]+)(?-u:\b)").unwrap());

// Is it a number word (up to "hundred")?
fn numeral(word: &str) -> bool {
    WORDS.iter().any(|w| w == word) || ["fifty", "sixty", "seventy", "eighty", "ninety", "hundred"].contains(&word)
}

// The number a value stands for, or 0 when it is not one of ours.
fn selection(value: &str, names: &[String]) -> usize {
    let index = if DIGITS.is_match(value) {
        value.parse().unwrap_or(0) // written as digits
    } else {
        names.iter().position(|n| n == value).unwrap_or(0) // written as a word
    };
    if index <= LIMIT { index } else { 0 }
}

// "click three dots" or "click 10:30" names something on the screen, it is no choice from the list.
fn names_something(value: &str) -> bool {
    let next = value.split(' ').find(|w| !numeral(w) && !ALL_DIGITS.is_match(w)).map(|w| w.replace('.', "")).unwrap_or_default(); // "p.m." -> "pm"
    NAME.is_match(&next) && !ADDED.contains(&next.as_str()) && !ADDED_MORE.contains(&next.as_str())
}

// Read the words. "active" = numbers are on the screen now. None = not about numbers.
pub fn number_command(input: &str, active: bool, language: &str) -> Option<Choice> {
    if ["auto", "zh", "zh-Hans", "zh-Hant"].contains(&language) {
        let trimmed = input.trim();
        let phrase = trimmed.strip_suffix(['。', '！', '.', '!']).unwrap_or(trimmed); // one final mark
        if CN_SHOW.is_match(phrase) {
            return Some(Choice::Show);
        }
        if CN_HIDE.is_match(phrase) {
            return Some(Choice::Hide);
        }
        if let Some(pick) = CN_PICK.captures(phrase) {
            return Some(Choice::Pick(selection(&pick[1], &CHINESE)));
        }
        if active && CN_CLICK.is_match(phrase) {
            return Some(Choice::Pick(0));
        }
    }
    let text = spoken(input); // small letters, no polite words
    if SHOW.is_match(&text) {
        return Some(Choice::Show);
    }
    if HIDE.is_match(&text) {
        return Some(Choice::Hide);
    }
    let Some(found) = CLICK.captures(&text) else {
        return (active && text == "click").then_some(Choice::Pick(0));
    };
    let value = found[1].replace('-', " "); // "twenty-one"
    let index = selection(&value, &WORDS);
    if index > 0 {
        return Some(Choice::Pick(index));
    }
    if active || CLICK_NUMBER.is_match(&text) {
        return Some(Choice::Pick(0));
    }
    // A pause inside "click two, twice" must not make it a name.
    if PAUSED.captures(&value).is_some_and(|p| numeral(&p[1])) {
        return Some(Choice::Pick(0));
    }
    if names_something(&value) {
        return None;
    }
    let starts_with_number = FIRST_WORD.captures(&value).is_some_and(|w| numeral(&w[1]));
    (CLICK_DIGIT.is_match(&text) || starts_with_number).then_some(Choice::Pick(0))
}

// A control that can get a number, and the number it got.
#[derive(Debug, Clone, PartialEq)]
pub struct Badge {
    pub role: String,  // button, link ...
    pub name: String,  // its label
    pub x: f64,        // where it is
    pub y: f64,
    pub number: usize, // 0 = none yet
}

// A button keeps its number when somebody asks again. If most buttons are new, the count starts over.
pub fn assign(targets: &[Badge], last: &[Badge]) -> Vec<Badge> {
    let same_kind = |a: &Badge, b: &Badge| a.role == b.role && a.name == b.name;
    let alone = |item: &Badge| [targets, last].iter().all(|list| list.iter().filter(|o| same_kind(o, item)).count() == 1); // only one with that name
    let mut taken: Vec<usize> = Vec::new(); // numbers already kept
    let mut kept: Vec<Option<usize>> = Vec::new(); // one per target
    for item in targets {
        let old = last.iter().find(|o| same_kind(o, item) && !taken.contains(&o.number) && ((o.x - item.x).hypot(o.y - item.y) <= 12.0 || alone(item)));
        let number = old.map(|o| o.number);
        taken.extend(number);
        kept.push(number);
    }
    if taken.len() * 2 < targets.len() {
        taken.clear(); // another page: start over
        kept = vec![None; targets.len()];
    }
    let mut free = 1; // the next unused number
    targets.iter().zip(kept).map(|(item, number)| {
        while taken.contains(&free) {
            free += 1;
        }
        let number = number.unwrap_or_else(|| {
            free += 1;
            free - 1
        });
        Badge { number, ..item.clone() }
    }).collect()
}

// Cases ported from Opensky's test/numbers.test.js.
// ---- Where the badges go (layout()). ----
use crate::skymap::{hit, pressable, Item}; // the controls on screen

const HALF: f64 = 14.0; // half a badge

// Each number goes beside its control when there is room, so the name stays readable; otherwise on its corner.
// "width" and "height" are the screen in page pixels. Returns the badge places and their controls, in the same order.
pub fn layout(items: &[Item], width: f64, height: f64, buttons_only: bool) -> (Vec<(i64, i64)>, Vec<Item>) {
    let mut ordered: Vec<&Item> = items.iter().collect();
    ordered.sort_by(|a, b| a.top.total_cmp(&b.top).then(a.left.total_cmp(&b.left))); // reading order
    // Every control as left, top, right, bottom in pixels.
    let boxes: Vec<[f64; 4]> = ordered.iter().map(|i| [i.left * width / 1000.0, i.top * height / 1000.0, (i.left + i.w) * width / 1000.0, (i.top + i.h) * height / 1000.0]).collect();
    let (mut points, mut targets): (Vec<(i64, i64)>, Vec<Item>) = (Vec::new(), Vec::new());
    for (i, item) in ordered.iter().enumerate() {
        if (buttons_only && !pressable(item)) || hit(items, item.x as f64, item.y as f64) != Some(*item) {
            continue; // not wanted, or covered by something else
        }
        let crowded = |x: f64, y: f64| points.iter().any(|&(px, py)| (px as f64 - x).abs() < 33.0 && (py as f64 - y).abs() < 32.0);
        let free = |&(x, y): &(f64, f64)| {
            x >= HALF + 2.0 && y >= HALF + 2.0 && x <= width - HALF - 2.0 && y <= height - HALF - 2.0 // on the screen
                && !crowded(x, y) // not on another badge
                && !boxes.iter().any(|b| x + HALF > b[0] && x - HALF < b[2] && y + HALF > b[1] && y - HALF < b[3]) // not on a control
        };
        let [left, top, right, bottom] = boxes[i];
        let (middle, center) = ((top + bottom) / 2.0, (left + right) / 2.0);
        // Left, right, below, above.
        let beside = [(left - HALF - 5.0, middle), (right + HALF + 5.0, middle), (center, bottom + HALF + 3.0), (center, top - HALF - 3.0)].into_iter().find(free);
        // A large button has room inside its top left corner, away from its label: there it is clearly its own.
        let inside = Some((left + HALF + 4.0, top + HALF + 4.0)).filter(|&(x, y)| right - left >= 100.0 && bottom - top >= 56.0 && !crowded(x, y) && x <= width - HALF - 2.0 && y <= height - HALF - 2.0);
        let beside = inside.or(beside);
        let (x, y) = beside.unwrap_or_else(|| (left.min(width - HALF - 2.0).max(HALF + 2.0), top.min(height - HALF - 2.0).max(HALF + 2.0))); // the corner
        let (x, y) = (x.round(), y.round());
        if beside.is_none() && crowded(x, y) {
            continue; // no place at all
        }
        points.push((x as i64, y as i64));
        targets.push((*item).clone());
        if targets.len() == LIMIT {
            break;
        }
    }
    (points, targets)
}

#[cfg(test)]
mod badge_tests {
    use super::*; // the code above
    use crate::skymap::{control_map, Frame}; // making items

    // Two buttons in a row on a 1000 x 1000 screen.
    fn two(names: [&str; 2]) -> Vec<Item> {
        let control = |id: usize, x: i32| serde_json::json!({"id": id.to_string(), "role": "button", "name": names[id], "x": x, "y": 100, "width": 80, "height": 30});
        control_map(&serde_json::json!({"window": "w", "controls": [control(0, 100), control(1, 300)]}), Frame { x: 0.0, y: 0.0, width: 1000.0, height: 1000.0 }, false)
    }

    #[test]
    fn a_large_button_holds_its_number() {
        let control = serde_json::json!({"id": "1", "role": "button", "name": "7", "x": 200, "y": 300, "width": 170, "height": 80});
        let items = control_map(&serde_json::json!({"window": "w", "controls": [control]}), Frame { x: 0.0, y: 0.0, width: 1000.0, height: 1000.0 }, false);
        assert_eq!(layout(&items, 1000.0, 1000.0, false).0, [(218, 318)]);
    }

    #[test]
    fn badges_sit_beside_their_buttons() {
        let items = two(["Save", "Open"]);
        let (points, targets) = layout(&items, 1000.0, 1000.0, false);
        assert_eq!(points[0], (81, 115)); // left of the first button
        assert_eq!(targets.iter().map(|t| t.name.as_str()).collect::<Vec<_>>(), vec!["Save", "Open"]);

    }
}
#[cfg(test)]
mod tests {
    use super::*;

    // Read with no numbers on the screen.
    fn read(text: &str) -> Option<Choice> {
        number_command(text, false, "auto")
    }

    #[test]
    fn exact_commands() {
        assert_eq!(read("Hey Islet, please show numbers."), Some(Choice::Show));
        assert_eq!(read("Hey Islet. Show numbers."), Some(Choice::Show));
        assert_eq!(read("Hide the numbers!"), Some(Choice::Hide));
        assert_eq!(read("Click 7."), Some(Choice::Pick(7)));
        assert_eq!(read("Click number twenty-one, please."), Some(Choice::Pick(21)));
        assert_eq!(read("click forty eight"), Some(Choice::Pick(48)));
        assert_eq!(number_command("click", true, "auto"), Some(Choice::Pick(0)));
        for text in ["click", "type click 7", "label show numbers", "click the Save button", "show page numbers"] {
            assert_eq!(read(text), None, "{text}");
        }
        for text in ["click fifty", "click 7 and scroll", "click 0", "click 07", "click 4.5", "click 999", "click number five twice"] {
            assert_eq!(read(text), Some(Choice::Pick(0)), "{text}");
        }
    }

    #[test]
    fn a_name_that_starts_with_a_number() {
        for text in ["Click three dots.", "Click Three.js.", "click 3 dots menu", "click one of the results", "click 5 stars", "click 3D view", "Click 10:30 AM.", "Click 2 p.m.", "click 16:9", "Click 100%."] {
            assert_eq!(read(text), None, "{text}");
            assert_eq!(number_command(text, true, "auto"), Some(Choice::Pick(0)), "{text}");
        }
        for text in ["click 7 then scroll", "click seven and nine", "click 7, 8", "click 7 button", "click 7.5"] {
            assert_eq!(read(text), Some(Choice::Pick(0)), "{text}");
        }
    }

    #[test]
    fn unclear_choices_are_never_guessed() {
        for text in ["click 100 results", "click 2-factor authentication", "click 2nd result", "click twenty-four hours", "click 50% off", "click 5:00 pm slot", "click one more time", "Click 9:00 a.m."] {
            assert_eq!(read(text), None, "{text}");
        }
        for text in ["click 5 or 6", "click seven twice", "click 7 again", "click seventy one", "click number three dots", "click number 10:30", "click 7 and 10:30", "click 7 then. scroll", "click 7: 8", "Click two, twice.", "Click two. Then scroll.", "Click one, two.", "click # 2", "click number2", "click fifty, then scroll", "click ２", "click ٢"] {
            assert_eq!(read(text), Some(Choice::Pick(0)), "{text}");
        }
    }

    #[test]
    fn chinese_needs_an_exact_choice() {
        for language in ["auto", "zh", "zh-Hans", "zh-Hant"] {
            let cases = [("显示编号。", Choice::Show), ("顯示編號", Choice::Show), ("隐藏编号", Choice::Hide), ("隱藏編號！", Choice::Hide), ("点击编号 2", Choice::Pick(2)), ("點擊編號十。", Choice::Pick(10)), ("点击编号二十一", Choice::Pick(21)), ("點擊編號四十八", Choice::Pick(48)), ("click 7", Choice::Pick(7))];
            for (text, want) in cases {
                assert_eq!(number_command(text, false, language), Some(want), "{language} {text}");
            }
        }
        for text in ["点击编号", "點擊編號零", "点击编号02", "點擊編號四十九", "点击编号49", "点击编号2.5", "點擊編號二再捲動"] {
            assert_eq!(read(text), Some(Choice::Pick(0)), "{text}");
        }
        for text in ["不要点击编号二", "点击保存", "显示编号并点击二", "type 显示编号"] {
            assert_eq!(read(text), None, "{text}");
        }
        assert_eq!(number_command("点击编号二", true, "en"), None);
        assert_eq!(number_command("顯示編號", false, "ko"), None);
        assert_eq!(number_command("点击保存", true, "zh"), Some(Choice::Pick(0)));
        assert_eq!(number_command("點擊二", true, "auto"), Some(Choice::Pick(0)));
    }

    // A button of the test page, at a height.
    fn at(name: &str, y: f64) -> Badge {
        Badge { role: "button".into(), name: name.into(), x: 100.0, y, number: 0 }
    }
    // The numbers, in the order of the list.
    fn numbers(list: &[Badge]) -> Vec<usize> {
        list.iter().map(|b| b.number).collect()
    }

    #[test]
    fn same_names_keep_numbers_by_place() {
        let row = [at("Open", 100.0), at("Open", 200.0), at("Open", 300.0)];
        let first = assign(&row, &[]);
        let gone = assign(&[row[0].clone(), row[2].clone()], &first);
        assert_eq!(numbers(&gone), [1, 3]);
        assert_eq!(numbers(&assign(&row, &gone)), [1, 2, 3]);
        let page = assign(&[at("Search", 50.0), at("News", 150.0), at("Back", 250.0)], &[]);
        let other = assign(&[at("Home", 50.0), at("Prices", 150.0), at("Back", 250.0)], &page);
        assert_eq!(numbers(&other), [1, 2, 3]); // another page starts over
    }

    #[test]
    fn a_button_keeps_its_number() {
        let badge = |name: &str, x: f64| Badge { role: "button".into(), name: name.into(), x, y: 0.0, number: 0 };
        let first = assign(&[badge("Save", 0.0), badge("Open", 100.0)], &[]);
        let next = assign(&[badge("New", 0.0), badge("Save", 50.0), badge("Open", 100.0)], &first);
        assert_eq!(next.iter().map(|b| b.number).collect::<Vec<_>>(), [3, 1, 2]);
        let other = assign(&[badge("A", 0.0), badge("B", 1.0), badge("Open", 100.0)], &first);
        assert_eq!(other.iter().map(|b| b.number).collect::<Vec<_>>(), [1, 2, 3]);
    }
}

// ---- Showing the numbers and acting on a chosen one (the Numbers class of numbers.js). ----

/// The badges disappear after this long, and their numbers stop working (milliseconds).
const LIFETIME: u64 = 20000;

/// The window that draws the badges, and the clock.
pub trait Badges {
    fn size(&mut self) -> (f64, f64);                  // the screen in page pixels
    fn show(&mut self, places: &[(i64, i64, usize)]); // draw each number at its place
    fn hide(&mut self);                                // remove them all
    fn now(&mut self) -> u64;                          // the time in ms
}

/// What a command led to.
#[derive(Debug, PartialEq)]
pub enum Ran {
    Said(&'static str), // just tell the person
    Click(Value),       // send this step through the safety check, as any click
}

/// The numbers on the screen now.
#[derive(Default)]
pub struct Numbers {
    targets: Vec<(usize, Item)>, // each number and its control; empty = none shown
    last: Vec<Badge>,            // remembered, so a button keeps its number
    expires: u64,                // when they stop working
}

impl Numbers {
    /// Are badges on the screen?
    pub fn active(&self) -> bool {
        !self.targets.is_empty() // any control means yes
    }

    /// Takes the badges away.
    pub fn clear(&mut self, badges: &mut impl Badges) {
        if self.active() { // only if something is shown
            self.targets.clear(); // forget the controls
            badges.hide(); // and the drawing
        }
    }

    /// Call now and then: old badges go away.
    pub fn tick(&mut self, badges: &mut impl Badges) {
        if badges.now() >= self.expires { // too old
            self.clear(badges); // remove them
        }
    }

    /// Carries out one command. "buttons_only" is for "One window only".
    pub fn run(&mut self, command: Choice, buttons_only: bool, guard: &mut Guard, desk: &mut impl Controls, badges: &mut impl Badges) -> Result<Ran, &'static str> {
        if command == Choice::Show { // number what is on the screen
            self.clear(badges); // old ones first
            let items = desk.list(false); // the controls now
            if desk.stopped() { // Stop was pressed
                return Err(STOPPED);
            }
            let (width, height) = badges.size(); // where they are drawn
            let (points, targets) = layout(&items, width, height, buttons_only); // a place for each
            if targets.is_empty() { // nothing usable
                return Ok(Ran::Said("No supported controls found in the active window."));
            }
            let wanted: Vec<Badge> = targets.iter().map(|i| Badge { role: i.role.clone(), name: i.name.clone(), x: i.x as f64, y: i.y as f64, number: 0 }).collect(); // still unnumbered
            self.last = assign(&wanted, &self.last); // give out numbers
            let places: Vec<(i64, i64, usize)> = points.iter().zip(&self.last).map(|(&(x, y), badge)| (x, y, badge.number)).collect(); // place + number
            self.targets = self.last.iter().map(|badge| badge.number).zip(targets).collect(); // number -> control
            self.expires = badges.now() + LIFETIME; // start the timer
            badges.show(&places); // draw
            return Ok(Ran::Said("Say or type \u{201c}click 1\u{201d} or \u{201c}hide numbers\u{201d}."));
        }
        let picked = match command { // which control is meant?
            Choice::Pick(number) if badges.now() < self.expires => self.targets.iter().find(|(n, _)| *n == number).map(|(_, item)| item.clone()),
            _ => None, // hide, or too late
        };
        self.clear(badges); // a list is used once
        let Some(item) = picked else { // nothing to click
            let words = if command == Choice::Hide { "Numbers hidden." } else { "No matching number. Try \u{201c}show numbers\u{201d}." };
            return Ok(Ran::Said(words));
        };
        guard.select(&item, desk)?; // bind the question to exactly this control
        guard.numbered(); // a number is always asked about first
        Ok(Ran::Click(serde_json::json!({ "action": "click", "x": item.x, "y": item.y }))) // the usual checks follow
    }
}

#[cfg(test)]
mod running_tests {
    use super::*; // the code above

    // Pretend badges that remember what was drawn.
    #[derive(Default)]
    struct Drawn {
        shown: usize, // how many are visible
        time: u64,    // the clock
    }

    impl Badges for Drawn {
        fn size(&mut self) -> (f64, f64) { (1000.0, 1000.0) } // a square screen
        fn show(&mut self, places: &[(i64, i64, usize)]) { self.shown = places.len() } // count them
        fn hide(&mut self) { self.shown = 0 } // none left
        fn now(&mut self) -> u64 { self.time } // read the clock
    }

    #[test]
    fn old_numbers_disappear() {
        let mut drawn = Drawn { shown: 1, time: LIFETIME }; // one badge, time is up
        let item = Item { name: "Save".into(), role: "button".into(), left: 10.0, top: 10.0, w: 20.0, h: 10.0, x: 20, y: 15, unique: true, window: "w".into(), control: Value::Null, at: None }; // a control
        let mut numbers = Numbers { targets: vec![(1, item)], last: vec![], expires: LIFETIME }; // shown before
        numbers.tick(&mut drawn); // check the time
        assert!(!numbers.active() && drawn.shown == 0); // gone
    }
}
