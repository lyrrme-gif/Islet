// skyconversation.rs: is this a question about what was just said? Then it needs no look at the screen.
// A Rust translation of Opensky's app/conversation.js, MIT, licence notice in THIRD_PARTY.md. Not used by the engine yet.

use regex::Regex; // text patterns
use serde_json::{json, Value}; // messages for the model are JSON
use std::sync::LazyLock; // build a pattern once

// The only ways of asking that count as a follow-up.
static FOLLOW_UPS: LazyLock<[Regex; 6]> = LazyLock::new(|| {
    [
        r"^(?:what|which (?:one|option|name)) did (?:i|you|we) (?:just |originally )?(?:say|ask|mean|mention|choose|pick|recommend|call|decide|discuss)(?-u:\b)", // "what did I ask"
        r"^what (?:was|were) (?:my|your|our) (?:last|previous|original|first) (?:answer|question|message|choice)(?-u:\b)", // "what was my last question"
        r"^(?:what were we (?:talking about|discussing)|do you remember what (?:i|we) (?:said|asked|discussed))(?-u:\b)", // "what were we talking about"
        r"^(?:can you )?(?:repeat|rephrase|explain|summarize) (?:that answer|your (?:last |previous )?(?:answer|reply)|our conversation)(?-u:\b)", // "repeat that answer"
        r"^(?:(?:no|actually|sorry)[, ]+)?(?:i (?:meant|was (?:asking|talking) about|had that backwards)|that(?:'s| is) not what i (?:meant|asked)|you misunderstood (?:me|my question))(?-u:\b)", // a correction
        r"^why (?:did you |do you (?:keep )?)(?:misunderstand|misread) (?:me|my question)(?-u:\b)", // "why did you misunderstand me"
    ]
    .map(|pattern| Regex::new(pattern).unwrap())
});
// Words that mean the screen is needed.
static VISUAL: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?-u:\b)(?:screen|screenshot|display|visible|selected|highlighted|window|tab|page|link|button|dialog|menu|field|panel|cursor|icon|sidebar|error|heading|document|image|on the (?:left|right))(?-u:\b)").unwrap());
// Words that mean something must be done.
static ACTION: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?-u:\b)(?:click|press|select|open|close|launch|switch|scroll|type|copy|paste|move|drag|search|show|point|read|send|save|delete|run|play|do it|do that|try again|go to|bring up|navigate|take me|fill in)(?-u:\b)").unwrap());
// What the model is told for such a reply.
const ONLY_TALK: &str = "Answer briefly from the conversation. Use the user's latest correction to resolve references, even if it contradicts an earlier answer. If the conversation does not say, ask for clarification. No current screen or desktop actions are available for this reply.";

// The messages for a talk-only reply, or nothing when the normal screen path must be taken.
pub fn conversation(text: &str, history: &[Value], preferences: &str) -> Option<Vec<Value>> {
    if history.is_empty() {
        return None; // nothing to follow up on
    }
    let lower = text.trim().to_lowercase().replace('\u{2019}', "'"); // curly apostrophes become straight
    let question = lower.split_whitespace().collect::<Vec<_>>().join(" "); // single spaces
    if VISUAL.is_match(&question) || ACTION.is_match(&question) || !FOLLOW_UPS.iter().any(|p| p.is_match(&question)) {
        return None; // unclear, visual or a request to act
    }
    let system = [ONLY_TALK, preferences].iter().filter(|part| !part.is_empty()).copied().collect::<Vec<_>>().join("\n"); // rules, then the person's preferences
    let mut messages = vec![json!({ "role": "system", "content": system })]; // the rules first
    messages.extend_from_slice(history); // then what was said
    messages.push(json!({ "role": "user", "content": text })); // then the new words
    Some(messages)
}

// Cases ported from Opensky's test/conversation.test.js.
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_explicit_follow_ups_with_history() {
        let prior = [json!({ "role": "user", "content": "Compare a ferry and a train." }), json!({ "role": "assistant", "content": "The train is faster." })];
        for text in ["What did I just ask?", "Which one did you recommend?", "Do you remember what we discussed?", "Why did you misunderstand me?", "That's not what I meant.", "No, I meant the ferry. Why is it slower?"] {
            assert!(conversation(text, &[], "").is_none(), "{text}");
            let messages = conversation(text, &prior, "").expect(text);
            assert_eq!(messages[1..3], prior);
            assert_eq!(messages[3], json!({ "role": "user", "content": text }));
        }
        for text in ["Which one?", "Where is the ferry?", "What did I say about this screen?", "No, I meant the second button.", "No, I meant the ferry. Click it.", "What did I ask? Open the calendar.", "Explain this diagram."] {
            assert!(conversation(text, &prior, "").is_none(), "{text}");
        }
    }
}
