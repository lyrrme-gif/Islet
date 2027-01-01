// Rules of a Gemini Live conversation, ported from app/gemini.js (MIT). Only the parts that
// need no web socket. Not used by the engine yet.
// Left out: the socket, its time limits and the turn loop (they come with the live connection).

use crate::skycerts::untrusted; // was the certificate refused?
use crate::skygemini_wire::used_up; // has the account run out?
use regex::Regex; // text patterns
use std::collections::HashSet; // where pieces were joined
use std::sync::LazyLock; // build a pattern once

pub const LIMIT_REACHED: &str = "Gemini Live rate limit reached. Try again shortly.";
const STOPPED: &str = "Gemini Live stopped. Try again soon.";
pub const SPACING_LIMIT: usize = 16384; // longer answers are not repaired

/// Google can split a word just like two words. Put a space back at a join only when the
/// visible text agrees letter for letter. Never used to understand a command.
/// `splits` are the places (in characters) where transcript pieces were joined.
pub fn final_reply(reply: &str, written: Option<&str>, splits: &HashSet<usize>) -> String {
    let keep = reply.to_string(); // the answer as it is
    let Some(written) = written.filter(|w| !w.is_empty() && !splits.is_empty() && w.chars().count() > reply.chars().count()) else { return keep };
    let wanted: Vec<char> = reply.chars().collect(); // the spoken answer
    let (mut at, mut last) = (0, ' '); // how far we matched, and the previous letter
    for (i, letter) in written.chars().enumerate() {
        if wanted.get(at) == Some(&letter) {
            at += 1; // the same letter
        } else if letter != ' ' || (i > 0 && last == ' ') || !splits.contains(&at) {
            return keep; // a real difference
        }
        last = letter;
    }
    if at == wanted.len() { written.to_string() } else { keep }
}

/// The connection did not open. `error` is the system's words, never shown: it can hold the key.
pub fn opening_failure(error: &str) -> &'static str {
    if untrusted(error) {
        "Could not verify the Gemini Live server certificate. Check your device clock or contact your network administrator."
    } else if error.contains("refused") || error.contains("ECONNREFUSED") {
        "The Gemini Live connection was refused. Check your network or proxy settings."
    } else if ["ENETUNREACH", "EHOSTUNREACH", "ENETDOWN", "unreachable"].iter().any(|c| error.contains(c)) {
        "Could not reach Gemini Live. Check your network or proxy settings."
    } else {
        "Gemini Live connection failed. Try again."
    }
}

/// The server refused the connection with this web status.
pub fn refused_status(status: u16) -> String {
    match status {
        401 => "Check your Gemini Live provider key.".into(),
        402 => "OpenRouter needs more credits.".into(),
        403 => "Check your API key and access to this Live model.".into(),
        429 => LIMIT_REACHED.into(),
        503 => "Gemini Live is temporarily unavailable. Try again shortly.".into(),
        _ => format!("Gemini Live refused the connection ({status})."),
    }
}

/// Why a conversation ended, from the closing code and the reason.
pub fn ending(code: u16, reason: &str, model: &str) -> String {
    static NOT_THE_KEY: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)invalid argument|not implemented|session not").expect("fixed pattern"));
    if used_up(reason) {
        return LIMIT_REACHED.into();
    }
    if (code == 1007 || code == 1008) && !NOT_THE_KEY.is_match(reason) {
        return format!("Check your API key and access to {model}.");
    }
    // 1006 means the connection broke off without a word.
    if code != 0 && code != 1006 { STOPPED.into() } else { "Gemini Live disconnected. Start again to reconnect.".into() }
}

#[cfg(test)] // only built for tests
mod tests {
    use super::*; // the code above

    #[test]
    fn repairs_only_a_split_word() {
        let splits = HashSet::from([3]); // joined after three letters
        assert_eq!(final_reply("theend", Some("the end"), &HashSet::from([3])), "the end");
        assert_eq!(final_reply("theend", Some("th eend"), &splits), "theend"); // not a join
        assert_eq!(final_reply("theend", Some("the  end"), &splits), "theend"); // two spaces
        assert_eq!(final_reply("theend", None, &splits), "theend");
    }

    #[test]
    fn says_why_it_ended() {
        assert_eq!(ending(1011, "quota exceeded", "m"), LIMIT_REACHED);
        assert_eq!(ending(1008, "denied", "m"), "Check your API key and access to m.");
        assert_eq!(ending(1008, "Invalid argument", "m"), STOPPED);
        assert!(ending(1006, "", "m").contains("disconnected"));
        assert!(refused_status(418).contains("418"));
    }
}
