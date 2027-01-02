// The loop: look at the screen, ask the model, act, look again.
// Ported from ask() in Opensky's app/chat-completions.js (MIT). Spoken audio is left out.
#![allow(dead_code)] // the engine does not use it yet

use crate::skychat::{desktop_as_text, AS_TEXT_HINT}; // steps written as text
use crate::skyconversation::conversation; // talk-only follow-ups
use crate::skyloop::{self, BadCalls, INTERRUPTED, UNSURE}; // the loop's rules
use crate::skyplan::{LONG_PAUSE, MAX_ROUNDS, MAX_STEPS}; // plan limits
use crate::skyview::{Next, Refusal, Region, View}; // full screen or close-up
use serde_json::{json, Value}; // messages are JSON
use std::collections::HashSet; // call IDs already seen

// One picture for the model.
pub struct Shot {
    pub image: String,              // as a data: address
    pub part: Option<Region>,       // set when it is a close-up
    pub pixels: Option<(f64, f64)>, // screen size behind it
    pub hint: String,               // list of controls (full screen only)
    pub outdated: bool,             // a close-up was wanted but the screen changed
}

// What happened to the steps.
pub struct Acted {
    pub said: String, // told to the model
    pub unsent: bool, // nothing was sent, so they may come again
}

// Everything that touches the outside world.
pub trait Hands {
    fn stopped(&self) -> bool; // did the person say stop?
    fn look(&mut self, part: Option<Region>) -> Result<Shot, String>;
    fn ask(&mut self, messages: &[Value]) -> Result<Value, String>; // the model's message
    fn act(&mut self, steps: &Value) -> Result<Acted, String>; // checked and sent elsewhere
    // A reply from the conversation only. The real one should offer the model no tool.
    fn talk(&mut self, messages: &[Value]) -> Result<Value, String> { self.ask(messages) }
}

// How a request ended.
#[derive(Debug, PartialEq)]
pub enum Outcome {
    Answer(String), // the model's words
    Unsure,         // it kept repeating itself
    Stopped,        // the person stopped it
}

// Run one request. `history` holds earlier requests and answers.
pub fn run(hands: &mut impl Hands, system: &str, request: &str, preferences: &str, history: &mut Vec<Value>) -> Result<Outcome, String> {
    // A follow-up about what was just said needs no look at the screen.
    let cut_off = history.last().is_some_and(|m| m["content"] == INTERRUPTED); // the last request was broken off
    if let Some(messages) = conversation(request, history, preferences).filter(|_| !cut_off) {
        let message = hands.talk(&messages)?;
        if hands.stopped() { return Ok(Outcome::Stopped) }
        let answer = message["content"].as_str().unwrap_or("").trim();
        if message["tool_calls"].as_array().is_some_and(|c| !c.is_empty()) || answer.is_empty() {
            return Err("The model's reply could not be used.".to_string()); // no tools in plain talk
        }
        skyloop::remember(history, request, answer);
        return Ok(Outcome::Answer(answer.to_string()));
    }
    let mut messages = vec![json!({ "role": "system", "content": system })];
    messages.extend(history.iter().cloned());
    let mut view = View::default();
    let mut seen = HashSet::new();
    let mut past: Vec<Vec<Value>> = Vec::new(); // steps that changed something
    let mut part: Option<Region> = None; // close-up wanted next
    let mut correction = None; // the round that retries an unusable reply
    let mut acted = false;

    for round in 0..MAX_ROUNDS {
        if hands.stopped() {
            skyloop::remember(history, request, INTERRUPTED);
            return Ok(Outcome::Stopped);
        }
        let retry = correction == Some(round); // a retry keeps the same picture
        if !retry {
            let shot = hands.look(part)?;
            let words = view.shown(shot.part, shot.pixels, shot.outdated);
            let first = match (round, words.is_empty()) {
                (0, _) => request.to_string(),
                (_, true) => "Updated screen after your actions.".to_string(),
                (_, false) => words,
            };
            let mut content = vec![json!({ "type": "text", "text": first })];
            if shot.part.is_none() && !shot.hint.is_empty() {
                content.push(json!({ "type": "text", "text": shot.hint }));
            }
            content.push(json!({ "type": "image_url", "image_url": { "url": shot.image } }));
            messages.push(json!({ "role": "user", "content": content }));
        }
        let message = hands.ask(&messages)?;
        if hands.stopped() {
            continue; // the top of the loop ends it
        }

        // Read the reply. An Err here is (may retry, why, refusal for close-ups).
        let mut calls = Vec::new();
        let reply: Result<Option<Next>, (String, Option<Refusal>)> = match skyloop::calls_in(&message, &mut seen) {
            Err(BadCalls::Duplicate) => return Err("Duplicate tool request.".to_string()),
            Err(BadCalls::Wrong) => Err((" Unsupported tool request. Give each call an ID, the name desktop and one complete JSON object as its arguments.".to_string(), None)),
            Ok(found) if found.is_empty() => {
                let answer = message["content"].as_str().unwrap_or("").trim();
                if !answer.is_empty() {
                    skyloop::remember(history, request, answer);
                    let mut answer = answer.to_string();
                    if desktop_as_text(&answer) {
                        answer = format!("{answer}\n\n{AS_TEXT_HINT}"); // the steps did not run: say why
                    }
                    return Ok(Outcome::Answer(answer));
                }
                if acted && retry {
                    skyloop::remember(history, request, UNSURE);
                    return Ok(Outcome::Unsure);
                }
                Err((" No answer from this model. If the request is finished, say what you did or answer the question. If it isn't, call desktop.".to_string(), None))
            }
            Ok(found) => {
                calls = found;
                let steps = skyloop::arguments(&calls[0]).map_or(Value::Null, |a| a["steps"].clone());
                match view.resolve(steps) {
                    Ok(next) => Ok(Some(next)),
                    Err(Refusal::Position) => return Err("Invalid position".to_string()),
                    Err(refusal) => {
                        let (Refusal::Plan(error) | Refusal::Closeup(error)) = &refusal else { unreachable!() };
                        if !error.retry {
                            return Err(error.message.clone()); // never try a refused action again
                        }
                        let message = error.message.trim_end_matches('.');
                        let why = error.hint.as_ref().map_or(String::new(), |hint| format!(" {message}. {hint}"));
                        Err((why, Some(refusal)))
                    }
                }
            }
        };
        let next = match reply {
            Ok(next) => next,
            Err((why, _)) if !retry => {
                correction = Some(round + 1);
                let size = if part.is_some() { "one step".to_string() } else { format!("1 to {MAX_STEPS} steps") };
                let text = format!("Nothing ran in your last call.{why} Do not repeat earlier actions. Send a steps array with {size} in the next desktop call, or answer in text if no action is needed.");
                if let Some(content) = messages.last_mut().and_then(|m| m["content"].as_array_mut()) {
                    content.push(json!({ "type": "text", "text": text }));
                }
                continue;
            }
            // Twice in a row: only a close-up mistake may go on, without close-ups.
            Err((_, Some(refusal))) if !calls.is_empty() && view.leave(&refusal) => None,
            Err((why, _)) => return Err(format!("The model's reply could not be used.{why}")),
        };

        let (steps, result) = match next {
            Some(Next::Zoom(wanted)) => {
                part = Some(wanted);
                (None, "Read only. No input sent.".to_string())
            }
            Some(Next::Steps(steps)) => {
                part = None;
                (Some(steps), String::new())
            }
            None => {
                part = None;
                (None, "Nothing ran.".to_string())
            }
        };
        let list = steps.as_ref().and_then(Value::as_array).cloned().unwrap_or_default();
        if skyloop::stuck(&past, &list) && !list.is_empty() {
            skyloop::remember(history, request, UNSURE);
            return Ok(Outcome::Unsure);
        }
        let result = match &steps {
            Some(steps) => {
                let done = hands.act(steps)?;
                if !done.unsent {
                    acted = true;
                    if skyloop::leaves_traces(&list) {
                        past.push(list);
                    }
                }
                done.said
            }
            None => result,
        };
        // Old pictures are dropped: keep only the words that came first.
        if let Some(content) = messages.last_mut().and_then(|m| m["content"].as_array_mut()) {
            content.truncate(1);
        }
        messages.push(message);
        messages.extend(skyloop::results(&calls, &result));
    }
    Err(LONG_PAUSE.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    // Stand-in: replies are read from a list, nothing real happens.
    struct Fake {
        replies: Vec<Value>,
        acts: usize,
        looks: usize,
    }

    impl Hands for Fake {
        fn stopped(&self) -> bool {
            false
        }
        fn look(&mut self, part: Option<Region>) -> Result<Shot, String> {
            self.looks += 1;
            Ok(Shot { image: "data:,".into(), part, pixels: None, hint: String::new(), outdated: false })
        }
        fn ask(&mut self, _: &[Value]) -> Result<Value, String> {
            Ok(if self.replies.len() > 1 { self.replies.remove(0) } else { self.replies[0].clone() })
        }
        fn act(&mut self, _: &Value) -> Result<Acted, String> {
            self.acts += 1;
            Ok(Acted { said: String::new(), unsent: false })
        }
    }

    fn click(id: &str) -> Value {
        let args = r#"{"steps":[{"action":"click","x":500,"y":500,"effect":"none"}]}"#;
        json!({ "role": "assistant", "tool_calls": [{ "id": id, "function": { "name": "desktop", "arguments": args } }] })
    }

    fn start(replies: Vec<Value>) -> (Result<Outcome, String>, Fake) {
        let mut fake = Fake { replies, acts: 0, looks: 0 };
        let outcome = run(&mut fake, "rules", "open it", "", &mut Vec::new());
        (outcome, fake)
    }

    #[test]
    fn a_follow_up_needs_no_picture() {
        let mut fake = Fake { replies: vec![json!({ "content": "You asked to open it." })], acts: 0, looks: 0 };
        let mut history = vec![json!({ "role": "user", "content": "open it" }), json!({ "role": "assistant", "content": "Done" })];
        let outcome = run(&mut fake, "rules", "What did I just ask?", "", &mut history);
        assert_eq!(outcome, Ok(Outcome::Answer("You asked to open it.".into())));
        assert_eq!(fake.looks, 0);
    }

    #[test]
    fn acts_then_answers() {
        let (outcome, fake) = start(vec![click("1"), json!({ "content": "Done" })]);
        assert_eq!(outcome, Ok(Outcome::Answer("Done".into())));
        assert_eq!((fake.acts, fake.looks), (1, 2));
    }

    #[test]
    fn one_retry_for_an_empty_reply() {
        let (outcome, fake) = start(vec![json!({ "content": "" })]);
        assert!(outcome.is_err());
        assert_eq!((fake.acts, fake.looks), (0, 1)); // the retry uses the same picture
    }

    #[test]
    fn repeating_stops() {
        let replies = (0..20).map(|i| click(&i.to_string())).collect();
        let (outcome, fake) = start(replies);
        assert_eq!(outcome, Ok(Outcome::Unsure));
        assert_eq!(fake.acts, 12);
    }
}
