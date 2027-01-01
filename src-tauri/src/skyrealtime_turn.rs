// The rounds of one OpenAI live conversation, ported from app/realtime.js (MIT).
// The web socket is not here: messages go out through Host and events come in as JSON.
// Not used by the engine yet.
#![allow(dead_code)] // nothing calls it yet

use crate::skygemini_turn::Host; // the screen, the safety check and the socket's sending side
use crate::skyplan::{model_steps, plan_again, LONG_PAUSE, MAX_ROUNDS, ONE_AT_A_TIME}; // checking the model's steps
use crate::skyrealtime::request_failure; // words for a failed request
use serde_json::{json, Value}; // messages are JSON
use std::collections::HashSet; // call ids already seen

const PREVIEW_EVERY: u64 = 350; // while the person talks, look again this often
const PREVIEW_FRESH: u64 = 500; // a picture this young can still be used

#[derive(Default)] // everything starts empty
pub struct Rounds {
    pending: bool,                  // an answer is awaited
    turn: u64,                      // which request this is, so old answers are ignored
    id: Option<String>,             // the answer's id
    reply: String,                  // its words so far
    rounds: usize,                  // tool rounds used by this request
    seen: HashSet<String>,          // call ids already handled
    corrected: bool,                // the model was just asked to plan again
    partly: bool,                   // something was left unsent
    speaking: bool,                 // the person is talking
    preview: Option<(String, u64)>, // newest picture while talking, and when it was taken
    uploaded: bool,                 // one picture was already sent for this speech
    looked: u64,                    // when the screen was last looked at
}

// A message that adds the person's side of the talk.
fn user(content: Value) -> Value {
    json!({ "type": "conversation.item.create", "item": { "type": "message", "role": "user", "content": content } })
}

impl Rounds {
    /// Drop the request in progress.
    pub fn interrupt(&mut self, host: &mut impl Host) {
        if self.pending { host.send(json!({ "type": "response.cancel" })) } // tell the model to stop
        self.pending = false; // nothing awaited
        self.speaking = false; // any preview ends
        self.preview = None; // its picture is old
        self.turn += 1; // later answers of the old request no longer match
        host.cancel(); // stop what is being carried out
    }

    // A new request starts with fresh counters.
    fn fresh(&mut self) {
        self.rounds = 0; // no rounds used
        self.seen.clear(); // no calls seen
        self.corrected = false; // not corrected yet
        self.partly = false; // nothing left over
    }

    /// A typed request.
    pub fn ask(&mut self, text: &str, host: &mut impl Host) -> Result<(), String> {
        self.interrupt(host); // a new request replaces the old one
        self.fresh(); // fresh counters
        self.respond(Some(text), host) // send it with the screen
    }

    // Send the screen (and any words) and ask for an answer.
    fn respond(&mut self, text: Option<&str>, host: &mut impl Host) -> Result<(), String> {
        host.status("Looking\u{2026}"); // show progress
        let frame = host.frame().ok_or("No picture of the screen.")?; // the screen now
        let mut content = vec![json!({ "type": "input_image", "image_url": frame })]; // the picture first
        if let Some(hint) = host.observe(&frame) { content.push(json!({ "type": "input_text", "text": hint })) } // the controls
        if let Some(text) = text { content.push(json!({ "type": "input_text", "text": text })) } // the request
        host.send(user(Value::Array(content))); // hand it over
        self.request(host); // ask for the answer
        Ok(())
    }

    // Ask the model to answer.
    fn request(&mut self, host: &mut impl Host) {
        self.id = None; // not known yet
        self.reply.clear(); // no words yet
        self.pending = true; // awaiting
        host.send(json!({ "type": "response.create", "response": { "metadata": { "turn": self.turn.to_string() } } }));
        host.status("Thinking\u{2026}"); // show progress
    }

    /// Call often: keeps a recent picture ready while the person talks.
    pub fn tick(&mut self, host: &mut impl Host) {
        if !self.speaking || host.now() < self.looked + PREVIEW_EVERY { return } // not talking, or too soon
        self.looked = host.now(); // looked now
        let Some(frame) = host.frame() else { return }; // no picture this time
        if !self.uploaded {
            host.send(user(json!([{ "type": "input_image", "image_url": frame }]))); // the first one goes at once
            self.uploaded = true; // once per speech
            self.preview = Some((String::new(), self.looked)); // empty text: this picture is already there
        } else {
            self.preview = Some((frame, self.looked)); // kept for the end of the speech
        }
    }

    /// One event from the socket.
    pub fn receive(&mut self, event: &Value, host: &mut impl Host) -> Result<(), String> {
        match event["type"].as_str().unwrap_or("") {
            "error" => {
                let error = &event["error"]; // what went wrong
                let code = error["code"].as_str().unwrap_or(""); // its code
                if code == "response_cancel_not_active" { return Ok(()) } // cancelled too late: harmless
                return Err(request_failure(code, error["type"].as_str().unwrap_or(""), code.parse().ok()).to_string());
            }
            "input_audio_buffer.speech_started" => {
                self.interrupt(host); // talking replaces the old request
                host.status("Listening\u{2026}"); // show it
                self.speaking = true; // previews start
                self.uploaded = false; // nothing sent yet
                self.looked = 0; // look right away
                self.tick(host); // first picture
            }
            "input_audio_buffer.committed" => {
                if !self.speaking { return Ok(()) } // speech that was dropped
                self.speaking = false; // the talking is over
                self.fresh(); // fresh counters
                match self.preview.take() {
                    Some((frame, at)) if host.now() < at + PREVIEW_FRESH => {
                        if !frame.is_empty() {
                            host.send(user(json!([{ "type": "input_image", "image_url": frame }]))); // the newer picture
                            if let Some(hint) = host.observe(&frame) { host.send(user(json!([{ "type": "input_text", "text": hint }]))) }
                        }
                        self.request(host); // answer at once
                    }
                    _ => return self.respond(None, host), // picture too old: take another
                }
            }
            "response.created" => {
                if event["response"]["metadata"]["turn"] == json!(self.turn.to_string()) {
                    self.id = event["response"]["id"].as_str().map(String::from); // remember which answer is ours
                }
            }
            "response.output_text.delta" => {
                if self.pending && self.id.as_deref() == event["response_id"].as_str() {
                    self.reply.push_str(event["delta"].as_str().unwrap_or("")); // more words
                    host.status(&self.reply); // show them
                }
            }
            "response.done" => return self.finish(&event["response"], host), // the whole answer is here
            _ => {} // other events do not matter
        }
        Ok(())
    }

    // The answer is complete: run its call, or show its words.
    fn finish(&mut self, response: &Value, host: &mut impl Host) -> Result<(), String> {
        let ours = response["metadata"]["turn"] == json!(self.turn.to_string()); // same request
        let other = self.id.is_some() && response["id"].as_str().is_some_and(|id| Some(id) != self.id.as_deref());
        if !ours || !self.pending || other { return Ok(()) } // an old answer
        self.pending = false; // it arrived
        if response["status"] != "completed" {
            let error = &response["status_details"]["error"]; // why not
            let code = error["code"].as_str().unwrap_or(""); // its code
            return Err(request_failure(code, error["type"].as_str().unwrap_or(""), code.parse().ok()).to_string());
        }
        let output = response["output"].as_array().ok_or("Invalid OpenAI Realtime response.")?; // its parts
        let calls: Vec<&Value> = output.iter().filter(|item| item["type"] == "function_call").collect(); // the tool calls
        if calls.is_empty() {
            let paused = (self.corrected || self.partly) && self.reply.trim().is_empty(); // unfinished and silent
            let words = if paused { "Paused. Ask to continue." } else if self.reply.is_empty() { "Done" } else { &self.reply };
            host.done(words); // the request is over
            return Ok(());
        }
        // Check every call before running any.
        let mut ids = HashSet::new(); // ids in this answer
        let mut batches = Vec::new(); // the checked steps
        let mut wrong = None; // a plan to send back
        for call in &calls {
            let id = call["call_id"].as_str().unwrap_or(""); // the call's id
            let status = call["status"].as_str().unwrap_or("completed"); // may be left out
            if call["name"] != "desktop" || id.is_empty() || !ids.insert(id) || status != "completed" {
                return Err("Invalid Realtime tool call.".into());
            }
            if self.seen.contains(id) { return Err("Duplicate or missing tool ID.".into()) } // never run twice
            let mut arguments: Value = serde_json::from_str(call["arguments"].as_str().unwrap_or("")).map_err(|_| "Invalid tool arguments from OpenAI.")?;
            let mut steps = arguments["steps"].take(); // the steps
            match model_steps(&mut steps, true) {
                Ok(()) => batches.push(steps), // good
                Err(error) if !self.corrected && error.retry => {
                    wrong.get_or_insert(error); // one chance to plan again
                    batches.push(Value::Null); // nothing to run
                }
                Err(error) => return Err(error.message.into()), // give up
            }
        }
        self.corrected = wrong.is_some(); // remember the correction
        self.partly = calls.len() > 1; // later calls are not sent
        self.rounds += 1; // one more round
        if self.rounds > MAX_ROUNDS { return Err(LONG_PAUSE.into()) } // the person decides
        let turn = self.turn; // to notice an interruption
        for (i, (call, steps)) in calls.iter().zip(batches).enumerate() {
            let id = call["call_id"].as_str().unwrap_or("").to_string(); // its id
            self.seen.insert(id.clone()); // handled
            let text = if let Some(error) = &wrong {
                plan_again(error) // ask for a better plan
            } else if i > 0 {
                ONE_AT_A_TIME.to_string() // one call at a time
            } else {
                let result = host.act(&steps)?; // carry it out
                if result.to_lowercase().contains("not sent") { self.partly = true } // stopped early
                if result.is_empty() { "Executed".into() } else { result }
            };
            if turn != self.turn { return Ok(()) } // interrupted meanwhile
            host.send(json!({ "type": "conversation.item.create", "item": { "type": "function_call_output", "call_id": id, "output": text } }));
        }
        self.respond(None, host) // look again and carry on
    }
}

#[cfg(test)]
mod tests {
    use super::*; // the code above

    #[derive(Default)] // starts empty
    struct Pretend { sent: Vec<Value>, ran: usize, ended: Vec<String>, time: u64 }

    impl Host for Pretend {
        fn send(&mut self, message: Value) { self.sent.push(message) }
        fn frame(&mut self) -> Option<String> { Some("picture".into()) }
        fn version(&mut self) -> u64 { 1 }
        fn now(&mut self) -> u64 { self.time }
        fn wait(&mut self, ms: u64) { self.time += ms }
        fn observe(&mut self, _: &str) -> Option<String> { None }
        fn act(&mut self, _: &Value) -> Result<String, String> { self.ran += 1; Ok(String::new()) }
        fn unsent(&mut self) -> bool { false }
        fn status(&mut self, _: &str) {}
        fn done(&mut self, reply: &str) { self.ended.push(reply.to_string()) }
        fn missed(&mut self, _: bool) {}
        fn cancel(&mut self) {}
        fn cost(&mut self, _: f64) {}
    }

    #[test]
    fn runs_a_call_then_finishes() {
        let (mut host, mut live) = (Pretend::default(), Rounds::default());
        live.ask("press enter", &mut host).unwrap();
        let arguments = r#"{"steps":[{"action":"press","text":"enter","effect":"none"}]}"#;
        let turn = live.turn.to_string();
        let call = json!({"type": "function_call", "name": "desktop", "call_id": "1", "arguments": arguments});
        let answer = |output: Value| json!({"type": "response.done", "response": {"status": "completed", "metadata": {"turn": turn}, "output": output}});
        live.receive(&answer(json!([call])), &mut host).unwrap();
        assert_eq!(host.ran, 1);
        live.receive(&answer(json!([])), &mut host).unwrap();
        assert_eq!(host.ended, ["Done"]);
    }

    #[test]
    fn speech_uses_the_fresh_picture() {
        let (mut host, mut live) = (Pretend::default(), Rounds::default());
        live.receive(&json!({"type": "input_audio_buffer.speech_started"}), &mut host).unwrap();
        live.receive(&json!({"type": "input_audio_buffer.committed"}), &mut host).unwrap();
        assert_eq!(host.sent.len(), 2); // one picture, one request for an answer
    }
}
