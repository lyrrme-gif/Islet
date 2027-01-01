// Listens for the answer while a question is open, ported from app/controls/answer.js (MIT).
// The caller turns clips into words. Not used yet. Left out: the level meter.
#![allow(dead_code)] // nothing calls it yet

use crate::skyanswer::{spoken_answer, Heard, Words}; // reading the words
use crate::skyquestion::EXAMPLES; // numbers shown as examples, which could be an echo
use crate::skyspeech::{Event, Speech}; // cutting the sound into clips

const TRIES: u32 = 3; // this many wrong numbers means no
const TOGETHER: u64 = 3000; // "Allow" then the number may come this far apart

pub struct Listener {
    speech: Speech, // cuts the sound
    rate: u32,      // samples per second
    quiet: u32,     // quiet blocks heard so far
    wrong: u32,     // wrong numbers so far
    joins: u64,     // until when a bare number still counts
}

// Small letters and digits with single spaces.
fn tidy(text: &str) -> String {
    let only: String = text.to_lowercase().chars().filter(|c| !"'\u{2019}".contains(*c)).map(|c| if c.is_alphanumeric() { c } else { ' ' }).collect();
    only.split_whitespace().collect::<Vec<_>>().join(" ")
}

impl Listener {
    pub fn new(rate: u32, number: u32) -> Self {
        let mut speech = Speech::new(rate); // the clip cutter
        speech.set_pause_blocks(if number > 0 { 28 } else { 18 }); // wait longer when a number is asked
        Listener { speech, rate, quiet: 0, wrong: 0, joins: 0 }
    }

    /// Feed 20 ms of sound. Gives a finished clip to be turned into words.
    pub fn push(&mut self, data: &[u8]) -> Option<Vec<u8>> {
        if data.len() != (self.rate / 25) as usize { return None } // not a 20 ms block
        if self.quiet < 8 {
            self.quiet = if self.speech.loud(data) { 0 } else { self.quiet + 1 }; // first wait until it is quiet
            return None;
        }
        self.speech.push(data).into_iter().find_map(|event| match event {
            Event::Submit { audio, .. } => Some(audio), // a whole clip
            _ => None,
        })
    }

    /// Judge a reading made with a hint. None means: read the clip again without the hint.
    pub fn hinted(&mut self, text: &str, words: &Words, now: u64) -> Option<Heard> {
        let strict = Words { yes: words.yes, no: words.no, number: words.number, strict: true }; // the number is required
        if let Some(heard) = spoken_answer(text, &strict) { return Some(heard) } // clear
        let said = tidy(text).replace(' ', ""); // without spaces
        let after = [tidy(words.yes).replace(' ', ""), "allow".to_string()].iter().find_map(|w| said.strip_prefix(w.as_str()).map(str::to_string)); // what follows "Allow"
        let number = after.as_deref().and_then(|rest| rest.parse::<u32>().ok()); // a number after it
        let half = after.as_deref() == Some("") || number.is_some_and(|n| EXAMPLES.contains(&n)); // only "Allow", or an example
        if now < self.joins && tidy(text) == words.number.to_string() { return Some(Heard::Allow) } // the rest of it
        self.joins = if half { now + TOGETHER } else { 0 };
        if number.is_some_and(|n| n > 0) && !half {
            self.wrong += 1; // a wrong number
            if self.wrong >= TRIES { return Some(Heard::Refuse) }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*; // the code above

    const WORDS: Words = Words { yes: "Allow", no: "Stop", number: 47, strict: false };

    #[test]
    fn joins_the_halves_and_gives_up_after_three() {
        let mut listener = Listener::new(16000, 47);
        assert_eq!(listener.hinted("Allow", &WORDS, 0), None);
        assert_eq!(listener.hinted("47", &WORDS, 1000), Some(Heard::Allow));
        assert_eq!(listener.hinted("allow 12", &WORDS, 9000), None);
        assert_eq!(listener.hinted("allow 13", &WORDS, 9000), None);
        assert_eq!(listener.hinted("allow 14", &WORDS, 9000), Some(Heard::Refuse));
    }
}