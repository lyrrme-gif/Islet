// Hears "Allow 47" or the other button while a question is open, ported from Opensky's
// app/controls/answer.js (MIT). Only the reading of the words is here.
// Left out: the part that listens to the microphone (needs Opensky's speech code).
// Not used by the engine yet.

use crate::skylanguages::{once, quick_command, spoken, spoken_stop}; // Opensky's word tidying
use crate::skycommands::Step; // what a quick phrase does
use regex::Regex; // text patterns
use std::sync::LazyLock; // build a pattern once
use unicode_normalization::UnicodeNormalization; // one way to write each letter

/// What was heard about the open question.
#[derive(Debug, PartialEq)]
pub enum Heard {
    Allow, // yes
    Refuse, // no
    Down, // turn a long text down
    Up, // turn a long text up
}

/// The words that answer a question.
pub struct Words<'a> {
    pub yes: &'a str, // the allow button
    pub no: &'a str, // the refuse button
    pub number: u32, // the number to say
    pub strict: bool, // the number is required
}

// Words that always refuse: English, Korean, Chinese.
const REFUSALS: [&str; 18] = [
    "no", "cancel", "stop", "dont", "no thanks", "dont do it", // English
    "아니", "아니요", "아니오", "안 돼", "하지 마", "취소", // Korean
    "不", "不要", "不用", "不行", "否", "取消", // Chinese
];

// Small letters, no apostrophes, and only letters and digits between single spaces.
fn bare(text: &str) -> String {
    static OTHER: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[^\p{L}\p{M}\p{N}]+").unwrap()); // marks and spaces
    let lower = text.nfkc().collect::<String>().to_lowercase().replace(['\'', '’'], ""); // same letters
    OTHER.replace_all(&lower, " ").trim().to_string() // one space between words
}

// The number in "Allow 47". Some(None) is "Allow" alone, None is anything else.
// Speech models write some languages without the space.
fn number_said(said: &str, yes: &str) -> Option<Option<u32>> {
    let text = said.replace(' ', ""); // ignore spaces
    for word in [bare(yes).replace(' ', ""), "allow".to_string()] {
        let Some(rest) = text.strip_prefix(&word) else { continue }; // not this word
        if rest.is_empty() {
            return Some(None); // only "allow"
        }
        if rest.chars().all(|c| c.is_ascii_digit()) {
            return rest.parse().ok().map(Some); // "allow" and a number
        }
    }
    None
}

/// Reads an answer. "Allow 47" counts only as the whole sentence, and without the
/// number only for a question that isn't strict. Saying no is easier on purpose.
pub fn spoken_answer(text: &str, words: &Words) -> Option<Heard> {
    let said = bare(text); // what was said, tidied
    if said.is_empty() {
        return None; // nothing
    }
    let tidy = bare(&spoken(text)); // without polite words
    let again = once(&tidy); // "no, no, no" is one "no"
    let no = bare(words.no); // the refuse label
    if [said.as_str(), again].iter().any(|s| *s == no || REFUSALS.contains(s)) {
        return Some(Heard::Refuse);
    }
    if spoken_stop(text) {
        return Some(Heard::Refuse); // "stop" in any language
    }
    if let Some(Step::Scroll(dy)) = quick_command(text, "auto") {
        return Some(if dy > 0 { Heard::Down } else { Heard::Up }); // "scroll down" / "scroll up"
    }
    match number_said(&said, words.yes)? {
        Some(n) if n == words.number => Some(Heard::Allow), // the right number
        None if !words.strict => Some(Heard::Allow), // "allow" is enough here
        _ => None, // wrong or missing number
    }
}

/// Which button of a message somebody named, given (label, is it a dismiss button).
/// It has to be the whole sentence, or it is a new request.
pub fn spoken_button(text: &str, buttons: &[(&str, bool)]) -> Option<usize> {
    let said = bare(&spoken(text)); // what was said
    buttons.iter().position(|(label, dismiss)| {
        said == bare(label) || (*dismiss && ["ok", "okay", "close"].contains(&said.as_str()))
    })
}

#[cfg(test)] // only built when testing
mod tests {
    use super::*; // everything above

    const WORDS: Words = Words { yes: "Allow", no: "Don’t send", number: 47, strict: false };

    #[test]
    fn answers() {
        assert_eq!(spoken_answer("Allow 47.", &WORDS), Some(Heard::Allow));
        assert_eq!(spoken_answer("allow", &WORDS), Some(Heard::Allow));
        assert_eq!(spoken_answer("allow 48", &WORDS), None);
        assert_eq!(spoken_answer("No, no, no", &WORDS), Some(Heard::Refuse));
        assert_eq!(spoken_answer("don't send", &WORDS), Some(Heard::Refuse));
        assert_eq!(spoken_answer("please allow 47 and more", &WORDS), None);
    }

    #[test]
    fn strict_needs_the_number() {
        let strict = Words { strict: true, ..WORDS };
        assert_eq!(spoken_answer("allow", &strict), None);
        assert_eq!(spoken_answer("Allow47", &strict), Some(Heard::Allow));
    }

    #[test]
    fn buttons() {
        let buttons = [("Try again", false), ("Dismiss", true)];
        assert_eq!(spoken_button("try again", &buttons), Some(0));
        assert_eq!(spoken_button("okay", &buttons), Some(1));
        assert_eq!(spoken_button("open notes", &buttons), None);
    }
}
