// The rules of the screen loop: look, ask the model, act, look again.
// Ported from Opensky's app/chat-completions.js (MIT). This part sends and clicks nothing.
#![allow(dead_code)] // the engine does not use it yet

use crate::skyplan; // plan checks already ported
use serde_json::{json, Value}; // the messages to and from the model
use std::collections::HashSet; // call IDs already seen

const MOST_REPEATS: usize = 5; // the same steps may run this often (skipping songs)
const MOST_IN_A_ROW: usize = 12; // more when nothing else happens between (a calendar year)

// Said when the model keeps doing the same thing.
pub const UNSURE: &str = "Islet did the first part, but can't tell if it's finished. Check the screen, then ask for the next step.";
// Kept in the history for a request that never got its answer.
pub const INTERRUPTED: &str = "The user interrupted this before it was finished. Some of it may be done. Continue it only if the next request is about it.";

// The action name of a step.
fn action(step: &Value) -> &str {
    step["action"].as_str().unwrap_or("") // missing counts as nothing
}

// Typing then Tab, Down or Right: filling one cell after another.
fn moves_on(steps: &[Value]) -> bool {
    steps.len() == 2 // exactly two steps
        && action(&steps[0]) == "type" // first the text
        && action(&steps[1]) == "press" // then a key
        && matches!(steps[1]["text"].as_str(), Some("tab" | "down" | "right")) // that moves on
}

// Steps worth remembering: clicks and typing change things, scrolling does not.
pub fn leaves_traces(steps: &[Value]) -> bool {
    steps.iter().any(|step| action(step).contains("click") || action(step) == "type") // any one is enough
}

// Has the model done this too often? `past` holds the steps that left traces.
pub fn stuck(past: &[Vec<Value>], steps: &[Value]) -> bool {
    let same = |before: &Vec<Value>| skyplan::repeats(before, steps); // same actions, nearly same places
    let known = past.iter().filter(|before| same(before)).count(); // how often so far
    let one_click = steps.len() == 1 && action(&steps[0]) == "click"; // a lone click
    let in_a_row = (moves_on(steps) || one_click) && past[past.len() - known..].iter().all(same); // nothing in between
    known >= if in_a_row { MOST_IN_A_ROW } else { MOST_REPEATS } // over the limit
}

// The arguments of one call, only when they are a JSON object.
pub fn arguments(call: &Value) -> Option<Value> {
    let text = call["function"]["arguments"].as_str()?; // the model sends text
    serde_json::from_str::<Value>(text).ok().filter(Value::is_object) // anything else is refused
}

// Why a reply cannot be used.
#[derive(Debug, PartialEq)]
pub enum BadCalls {
    Wrong,     // the model may be asked once more
    Duplicate, // an ID came back: could run twice, so the request ends
}

// The calls in a reply. Nothing has run yet.
pub fn calls_in(message: &Value, seen: &mut HashSet<String>) -> Result<Vec<Value>, BadCalls> {
    let calls = message["tool_calls"].as_array().cloned().unwrap_or_default(); // none is fine
    let ok = |call: &Value| {
        call["id"].as_str().is_some_and(|id| !id.is_empty()) // has an ID
            && call["function"]["name"].as_str() == Some("desktop") // and is our one tool
    };
    if !calls.iter().all(ok) {
        return Err(BadCalls::Wrong); // checked before any ID is remembered
    }
    for call in &calls {
        let id = call["id"].as_str().unwrap_or_default().to_string(); // checked above
        if !seen.insert(id) {
            return Err(BadCalls::Duplicate); // seen before
        }
    }
    if calls.first().is_some_and(|call| arguments(call).is_none()) {
        return Err(BadCalls::Wrong); // the first call is the one that runs
    }
    Ok(calls)
}

// The answers that close the calls: the first ran, the others were not sent.
pub fn results(calls: &[Value], result: &str) -> Vec<Value> {
    calls
        .iter()
        .enumerate()
        .map(|(i, call)| {
            let said = match (i, result) {
                (0, "") => "Executed", // ran and had nothing to say
                (0, text) => text,     // what happened
                _ => skyplan::ONE_AT_A_TIME, // one call at a time
            };
            json!({ "role": "tool", "tool_call_id": call["id"], "content": said })
        })
        .collect()
}

// Keep a finished request, at most four of them (eight messages).
pub fn remember(history: &mut Vec<Value>, request: &str, answer: &str) {
    let asked = if request.is_empty() { "Previous spoken request" } else { request }; // sound has no text
    history.push(json!({ "role": "user", "content": asked }));
    history.push(json!({ "role": "assistant", "content": answer }));
    let extra = history.len().saturating_sub(8); // drop the oldest
    history.drain(..extra);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn click() -> Vec<Value> {
        vec![json!({ "action": "click", "x": 500, "y": 500, "effect": "none" })]
    }

    fn call(id: &str, args: &str) -> Value {
        json!({ "id": id, "function": { "name": "desktop", "arguments": args } })
    }

    #[test]
    fn stops_after_too_many_repeats() {
        let past = vec![click(); 11];
        assert!(!stuck(&past, &click())); // eleven lone clicks in a row are still fine
        assert!(stuck(&vec![click(); 12], &click())); // twelve are not
        let mut broken = vec![click(); 5];
        broken.push(vec![json!({ "action": "type", "text": "a" })]); // something else in between
        assert!(stuck(&broken, &click())); // then five is the limit
    }

    #[test]
    fn scrolling_leaves_no_trace() {
        assert!(leaves_traces(&click()));
        assert!(!leaves_traces(&[json!({ "action": "scroll" })]));
    }

    #[test]
    fn checks_the_calls() {
        let mut seen = HashSet::new();
        let reply = json!({ "tool_calls": [call("a", "{}"), call("b", "{}")] });
        let calls = calls_in(&reply, &mut seen).unwrap();
        let answers = results(&calls, "");
        assert_eq!(answers[0]["content"], "Executed");
        assert_eq!(answers[1]["content"], skyplan::ONE_AT_A_TIME);
        assert_eq!(calls_in(&reply, &mut seen), Err(BadCalls::Duplicate));
        let text = json!({ "tool_calls": [call("c", "not json")] });
        assert_eq!(calls_in(&text, &mut seen), Err(BadCalls::Wrong));
        assert_eq!(calls_in(&json!({ "content": "hi" }), &mut seen), Ok(vec![]));
    }

    #[test]
    fn history_stays_short() {
        let mut history = Vec::new();
        for i in 0..6 {
            remember(&mut history, &i.to_string(), "ok");
        }
        assert_eq!(history.len(), 8);
        assert_eq!(history[0]["content"], "2");
    }
}
