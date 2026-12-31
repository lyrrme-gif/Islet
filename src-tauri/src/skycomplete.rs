// skycomplete.rs: are these words a whole built-in command, so it can run after a short pause?
// A Rust translation of Opensky's app/complete.js, MIT, licence notice in THIRD_PARTY.md. It only says how long to wait, it runs nothing.

use crate::skycommands::{is_navigation, LocalCommands, Step}; // the understood step
use crate::skylanguages::spoken; // tidies the words
use crate::skynumbers::{number_command, Choice}; // "show numbers"
use std::time::Instant; // for the "a little more" follow-up

// "Click" can go on with "the second tab", and typed words may only be the start: those wait.
pub fn complete(text: &str, commands: &LocalCommands, language: &str, now: Instant) -> bool {
    if matches!(number_command(text, false, language), Some(Choice::Show | Choice::Hide)) {
        return true;
    }
    let step = commands.peek(text, language, now); // what it would do, without using it up
    match &step {
        Some(Step::Scroll(_) | Step::Open(_) | Step::Screenshot) => true,
        Some(found @ Step::Press(_)) => is_navigation(found) || !spoken(text).split(|c: char| !c.is_ascii_alphanumeric() && c != '_').next().is_some_and(|w| w == "press"),
        _ => false,
    }
}

// Simple checks of which words are finished.
#[cfg(test)]
mod tests {
    use super::*;

    // From Opensky's test/early-transcription.test.js.
    #[test]
    fn only_a_whole_command_skips_the_longer_wait() {
        let now = Instant::now(); // one clock for the whole test
        let mut commands = LocalCommands::default();
        commands.completed(&Step::Scroll(600), now); // a scroll just ran
        for text in ["Scroll down", "a little more", "Open Chrome", "New tab", "go back", "Take a screenshot", "Press the left arrow key", "Show numbers", "向下滚动", "打开 Chrome"] {
            assert!(complete(text, &commands, "auto", now), "{text}");
        }
        for text in ["Click", "Double click", "Click 3", "Type hello", "Label the", "Press a", "Press enter", "Press delete", "Record 10", "Open the sample document", "Scroll down to the map", "What does this", ""] {
            assert!(!complete(text, &commands, "auto", now), "{text}");
        }
        // Looking at the words did not use up the follow-up.
        assert_eq!(commands.take("a little more", "auto", now), Some(Step::Scroll(200)));
    }
}
