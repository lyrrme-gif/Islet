// skygemini_turn.rs: one Gemini Live conversation without the socket: what to send, and what to do with
// each answer. Ported from ScreenStream and Gemini in app/gemini.js (MIT, see THIRD_PARTY.md).
// Left out: the web socket itself and its reconnects, sound, reading words off a picture for "point at",
// and comparing named controls for repeats. Not used by the engine yet.
#![allow(dead_code)] // used once the live connection exists

use crate::skycommands::{local, Step}; // commands understood on this PC
use crate::skygemini::{final_reply, SPACING_LIMIT}; // repairing split words
use crate::skygemini_wire::{google_image, google_results, google_turn, router_image, router_results, router_text, Event, NEXT_STEP, SPOKEN_AGAIN}; // the messages
use crate::skyplan::{model_steps, plan_again, validate, LONG_PAUSE, MAX_ROUNDS, ONE_AT_A_TIME}; // checking the model's steps
use serde_json::{json, Value}; // messages are JSON
use std::collections::HashSet; // call ids already seen

const FRAME_EVERY: u64 = 1000; // at most one picture a second (ms)
const ANSWER_WITHIN: u64 = 30_000; // a silent model is given up after this (ms)
const JPEG: &str = "data:image/jpeg;base64,"; // pictures must look like this

/// Everything the conversation needs from the app around it.
pub trait Host {
    fn send(&mut self, message: Value); // put a message on the socket
    fn frame(&mut self) -> Option<String>; // the screen now, as a JPEG data address
    fn version(&mut self) -> u64; // changes when another screen is shared
    fn now(&mut self) -> u64; // a clock, in ms
    fn wait(&mut self, ms: u64); // pause
    fn observe(&mut self, frame: &str) -> Option<String>; // read the controls; words for the model
    fn act(&mut self, steps: &Value) -> Result<String, String>; // carry steps out, through the safety check
    fn unsent(&mut self) -> bool; // did the last call end before anything was sent?
    fn status(&mut self, text: &str); // show progress
    fn done(&mut self, reply: &str); // the request is over
    fn missed(&mut self, nothing_asked: bool); // no answer came
    fn cancel(&mut self); // stop what is running
    fn cost(&mut self, dollars: f64); // money spent
}

/// Sends pictures of the screen: only changed ones, and not too often.
#[derive(Default)]
pub struct ScreenStream {
    last_sent: Option<u64>,      // when a picture last went out
    pub previous: Option<String>, // that picture
    version: u64,                // which screen it showed
    pub continuous: bool,        // keep sending while the person talks
    next: u64,                   // when to look again
}

impl ScreenStream {
    /// One look. "inline": hand the picture back to go inside a message, instead of sending it by itself.
    pub fn update(&mut self, inline: bool, direct: bool, host: &mut impl Host) -> Result<Option<String>, String> {
        let result = self.capture(inline, direct, host); // the look itself
        self.next = host.now() + FRAME_EVERY; // and the next one later
        result
    }

    // Takes the picture and decides whether to send it.
    fn capture(&mut self, inline: bool, direct: bool, host: &mut impl Host) -> Result<Option<String>, String> {
        let mut frame = host.frame(); // the screen now
        if inline { // it goes inside a message
            let picture = frame.filter(|f| f.starts_with(JPEG)).ok_or("Missing Gemini Live screen frame.")?; // must exist
            let data = picture[JPEG.len()..].to_string(); // only the base64 part
            (self.previous, self.version) = (Some(picture), host.version()); // remember it
            return Ok(Some(data));
        }
        if self.unchanged(&frame, host) { // nothing new
            return Ok(None);
        }
        let early = self.last_sent.map_or(0, |at| (at + FRAME_EVERY).saturating_sub(host.now())); // too soon by this much
        if early > 0 {
            host.wait(early); // hold back
            frame = host.frame(); // and take a newer one
            if self.unchanged(&frame, host) {
                return Ok(None);
            }
        }
        let Some(picture) = frame else { return Ok(None) }; // no picture
        let data = picture.strip_prefix(JPEG).ok_or("Gemini Live needs a JPEG screen frame.")?; // only JPEG
        host.send(if direct { google_image(data) } else { router_image(data) }); // out it goes
        (self.last_sent, self.previous, self.version) = (Some(host.now()), Some(picture), host.version()); // remember
        Ok(None)
    }

    // No picture, or the same one of the same screen.
    fn unchanged(&self, frame: &Option<String>, host: &mut impl Host) -> bool {
        frame.is_none() || (self.previous == *frame && self.version == host.version())
    }

    /// Call now and then while the person talks.
    pub fn tick(&mut self, direct: bool, host: &mut impl Host) -> Result<(), String> {
        if self.continuous && host.now() >= self.next { // time for another look
            self.update(false, direct, host)?;
        }
        Ok(())
    }
}

// One request, from the words to the final answer.
#[derive(Default)]
struct Turn {
    rounds: usize,                // tool calls so far
    again: u32,                   // times the question was repeated
    reply: String,                // the spoken answer as text
    written: String,              // the text meant to be shown
    overflow: bool,               // that text grew too long to use
    splits: HashSet<usize>,       // where pieces of the answer were joined
    heard: String,                // what the person said
    asked: Option<String>,        // the words to repeat if the answer is lost
    builtin: Option<Step>,        // a command understood on this PC
    pointing: bool,               // "point at ...": only a marker may be drawn
    tool_turn: bool,              // Google ends the tool call with one more "done"
    handed: bool,                 // results were just sent
    answered: bool,               // something came back
    previous: Option<Value>,      // the last steps, to spot a repeat
    skipped: bool,                // a repeat was skipped once
    corrected: bool,              // the model was asked to fix its plan
    partly: bool,                 // part of a call was not sent
    request_version: Option<u64>, // the screen a spoken request was made on
    deadline: u64,                // give up at this time
}

/// The conversation.
#[derive(Default)]
pub struct Live {
    pub direct: bool,             // true: Google itself; false: OpenRouter
    pub language: String,         // for understanding commands
    pub screen: ScreenStream,     // the pictures
    pub handle: Option<String>,   // to carry on after a reconnect
    pub renew: bool,              // reconnect when idle
    pub streaming: bool,          // sound is going out
    pub cut: bool,                // a request was broken off
    speaking: bool,               // the model's voice is playing
    turn: Option<Turn>,           // the request being answered
    seen: HashSet<String>,        // calls already handled
}

impl Live {
    // Starts a new request; an older one is dropped.
    fn begin(&mut self, host: &mut impl Host) {
        self.turn = Some(Turn { deadline: host.now() + ANSWER_WITHIN, ..Turn::default() });
        host.status("Thinking\u{2026}");
    }

    // Notes what the words ask for, before the model answers.
    fn expect(&mut self, raw: &str) {
        let language = self.language.clone(); // for the command reader
        let Some(turn) = self.turn.as_mut().filter(|t| t.rounds == 0) else { return }; // only before any call
        let text = raw.trim().trim_end_matches(['.', '!', '?']).trim(); // without end marks
        let step = local(text, &language); // known command?
        let space = text.eq_ignore_ascii_case("press space"); // allowed by name
        turn.builtin = step.filter(|s| space || matches!(s, Step::Scroll(..)) || matches!(s, Step::Press(keys) if keys == "primary+t"));
        let lower = text.to_ascii_lowercase(); // compare in small letters
        turn.pointing = ["point at ", "point to ", "highlight "].iter().any(|start| lower.strip_prefix(start).is_some_and(|rest| !rest.is_empty() && rest.len() <= 124));
    }

    // A fresh look: the picture (Google takes it inside the message) and the controls' words.
    fn look(&mut self, host: &mut impl Host) -> Result<(String, Option<String>), String> {
        let data = self.screen.update(self.direct, self.direct, host)?.unwrap_or_default();
        let hint = self.screen.previous.clone().and_then(|frame| host.observe(&frame));
        Ok((data, hint))
    }

    // Sends words, with the picture where the service wants them together.
    fn say(&self, text: &str, picture: &str, host: &mut impl Host) {
        if self.direct {
            host.send(google_turn(text, picture)); // one message
        } else {
            router_text(text).into_iter().for_each(|message| host.send(message)); // a few
        }
    }

    /// A typed request.
    pub fn ask(&mut self, text: &str, host: &mut impl Host) -> Result<(), String> {
        self.begin(host);
        let (data, hint) = self.look(host)?;
        if !self.screen.previous.as_deref().is_some_and(|f| f.starts_with(JPEG)) {
            return Err("Gemini Live needs a JPEG screen frame.".into());
        }
        self.expect(text);
        if let Some(turn) = self.turn.as_mut() {
            turn.asked = Some(text.to_string());
        }
        let words = hint.map_or_else(|| text.to_string(), |hint| format!("{hint}\n{text}"));
        self.say(&words, &data, host);
        Ok(())
    }

    // The answer got lost: ask once more with a new picture.
    fn again(&mut self, host: &mut impl Host) -> Result<(), String> {
        let (data, hint) = self.look(host)?;
        let now = host.now();
        let Some(turn) = self.turn.as_mut() else { return Ok(()) };
        turn.again += 1;
        turn.deadline = now + ANSWER_WITHIN;
        turn.request_version = None;
        let asked = turn.asked.clone().unwrap_or_default();
        let heard = if turn.heard.is_empty() { asked.clone() } else { turn.heard.clone() };
        self.expect(&heard);
        self.say(&hint.map_or_else(|| asked.clone(), |hint| format!("{hint}\n{asked}")), &data, host);
        Ok(())
    }

    // The person spoke over the answer.
    fn barge(&mut self, host: &mut impl Host) {
        if self.turn.take().is_some() {
            self.cut = true;
            host.cancel();
            host.done("Listening\u{2026}");
        }
    }

    /// Call now and then: a model that stays silent is given up.
    pub fn tick(&mut self, host: &mut impl Host) -> Result<(), String> {
        let now = host.now();
        if self.turn.as_ref().is_some_and(|t| now >= t.deadline) {
            return Err("Gemini Live timed out. Start again to retry.".into());
        }
        self.screen.tick(self.direct, host)
    }

    /// One event from the socket. An error ends the conversation.
    pub fn receive(&mut self, event: Event, host: &mut impl Host) -> Result<(), String> {
        if !event.resume.is_null() { // how to carry on later
            self.handle = event.resume["newHandle"].as_str().filter(|_| event.resume["resumable"] == true).map(String::from);
        }
        if event.renew { // the service will close soon
            self.renew = true;
            return Ok(());
        }
        if let Some(cost) = event.cost {
            host.cost(cost);
        }
        if event.started {
            self.speaking = true;
        }
        if event.interrupted && !event.started {
            if let Some(turn) = self.turn.as_mut().filter(|t| t.handed) { // our results broke it off, not the person
                turn.reply.clear();
                turn.written.clear();
                turn.splits.clear();
                turn.overflow = false;
                if event.done {
                    (turn.tool_turn, turn.handed, turn.answered) = (false, false, false);
                }
                return Ok(());
            }
        }
        // Withdrawn calls count as an interruption only while one is still open, which here is never.
        if event.started || event.interrupted {
            self.barge(host);
            return Ok(());
        }
        if event.spoken && self.streaming { // a spoken request begins
            self.speaking = false;
            if self.turn.is_none() {
                self.begin(host);
                let version = host.version();
                if let Some(turn) = self.turn.as_mut() {
                    turn.request_version = Some(version);
                }
            }
        }
        let (direct, streaming, now) = (self.direct, self.streaming, host.now());
        let Some(turn) = self.turn.as_mut() else { return Ok(()) };
        if let Some(words) = event.transcript.as_deref().filter(|_| streaming) {
            if direct {
                turn.heard.push_str(words); // Google sends pieces
            } else {
                turn.heard = words.to_string(); // OpenRouter sends the whole
            }
            let heard = turn.heard.clone();
            self.expect(&heard);
        }
        let Some(turn) = self.turn.as_mut() else { return Ok(()) };
        let calls = event.calls.as_array().filter(|c| !c.is_empty());
        if event.delta.is_some() || !event.visible.is_empty() || calls.is_some() {
            turn.answered = true;
        }
        if !event.visible.is_empty() && !turn.overflow {
            turn.written.push_str(&event.visible);
            turn.overflow = turn.written.len() > SPACING_LIMIT;
        }
        if let Some(piece) = event.delta.as_deref() {
            let length = turn.reply.chars().count();
            if direct && length > 0 && length < SPACING_LIMIT {
                turn.splits.insert(length);
            }
            turn.reply.push_str(piece);
            turn.deadline = now + ANSWER_WITHIN;
            host.status(&turn.reply);
        }
        if let Some(calls) = calls {
            return self.execute(calls, host);
        }
        if event.done {
            return self.finish(host);
        }
        Ok(())
    }

    // The model says it is done.
    fn finish(&mut self, host: &mut impl Host) -> Result<(), String> {
        let Some(turn) = self.turn.as_mut() else { return Ok(()) };
        if turn.tool_turn { // only the end of the tool call
            (turn.tool_turn, turn.handed, turn.answered) = (false, false, false);
            return Ok(());
        }
        let lost = self.direct && !turn.answered;
        if !turn.heard.trim().is_empty() {
            turn.asked.get_or_insert_with(|| SPOKEN_AGAIN.to_string());
        }
        if lost && turn.asked.is_some() && turn.again < 2 {
            return self.again(host);
        }
        let Some(turn) = self.turn.take() else { return Ok(()) };
        if !lost {
            self.cut = false;
        }
        let written = Some(turn.written.as_str()).filter(|w| !turn.overflow && !w.is_empty());
        let reply = final_reply(&turn.reply, written, &turn.splits).trim().to_string();
        let unfinished = turn.corrected || turn.partly;
        if !lost && (!reply.is_empty() || !unfinished) {
            host.done(if reply.is_empty() { "Done" } else { &reply });
        } else if turn.rounds > 0 {
            host.done("Paused. Ask to continue.");
        } else {
            host.missed(turn.asked.is_none());
        }
        Ok(())
    }

    // Sends the results back, with the next picture unless this was the end.
    fn answer(&self, results: Vec<Value>, picture: &str, finished: bool, host: &mut impl Host) {
        let messages = if self.direct { google_results(results, picture, finished) } else { router_results(&results, finished) };
        messages.into_iter().for_each(|message| host.send(message));
    }

    // The model asked for steps.
    fn execute(&mut self, calls: &[Value], host: &mut impl Host) -> Result<(), String> {
        if calls.iter().all(|c| c["id"].as_str().is_some_and(|id| self.seen.contains(id))) {
            return Ok(()); // sent twice
        }
        let direct = self.direct;
        let Some(turn) = self.turn.as_mut() else { return Ok(()) };
        let single = turn.builtin.is_some() || turn.pointing; // exactly one known thing may happen
        if turn.rounds + calls.len() > MAX_ROUNDS {
            return Err(LONG_PAUSE.into());
        }
        let mut ids = HashSet::new();
        let mut wrong = None; // the first plan that needs fixing
        let mut batches = Vec::new();
        for call in calls {
            let id = call["id"].as_str().filter(|id| !id.is_empty()).filter(|id| !self.seen.contains(*id));
            let Some(id) = id.filter(|_| call["name"] == "desktop") else { return Err("Invalid Gemini Live tool call.".into()) };
            if !ids.insert(id.to_string()) {
                return Err("Invalid Gemini Live tool call.".into());
            }
            let mut steps = call["args"]["steps"].clone();
            match model_steps(&mut steps, !single) {
                Ok(()) => batches.push(steps),
                Err(error) if !single && !turn.corrected && error.retry => {
                    wrong.get_or_insert(error);
                    batches.push(json!([]));
                }
                Err(error) => return Err(error.message),
            }
        }
        if self.screen.previous.is_none() {
            return Err("Waiting for a screen image. Retry your request.".into());
        }
        if turn.request_version.is_some_and(|v| v != host.version()) {
            return Err("Paused \u{2014} The target changed. Ask again.".into());
        }
        if single { // the model may not do more than was said
            let first = batches[0][0].clone();
            let action = first["action"].as_str().unwrap_or("");
            let only = match &turn.builtin {
                Some(step) => {
                    let (wanted, mut exact) = match step {
                        Step::Scroll(dy) => ("scroll", json!({"action": "scroll", "dy": dy})),
                        Step::Press(keys) => ("press", json!({"action": "press", "text": keys})),
                        _ => return Err("Action did not match the spoken command.".into()),
                    };
                    if action != wanted {
                        return Err("Action did not match the spoken command.".into());
                    }
                    if first["effect"] != "none" {
                        exact["effect"] = first["effect"].clone();
                    }
                    let mut list = json!([exact]);
                    validate(&mut list).map_err(|e| e.message)?;
                    list
                }
                None if matches!(action, "label" | "box") => json!([first]),
                None => return Err("A pointing request can only draw a marker.".into()),
            };
            batches[0] = only;
        }
        let comparison = batches[0].clone(); // what would run first
        let waits_only = batches[0].as_array().is_none_or(|l| l.iter().all(|s| s["action"] == "wait"));
        let repeat = wrong.is_none() && !waits_only && turn.previous.as_ref() == Some(&comparison);
        if repeat && turn.skipped {
            self.turn = None;
            host.done("Paused a repeated action. Ask to continue.");
            return Ok(());
        }
        turn.corrected = wrong.is_some();
        if wrong.is_none() {
            (turn.previous, turn.skipped) = (Some(comparison), repeat);
        }
        turn.tool_turn = direct;
        turn.rounds += calls.len();
        self.seen.extend(ids);
        let mut results = Vec::new();
        for (i, steps) in batches.iter().enumerate() {
            let later = !repeat && !single && i > 0; // one call at a time
            let output = if let Some(error) = &wrong {
                plan_again(error)
            } else if later {
                ONE_AT_A_TIME.to_string()
            } else if repeat || i > 0 {
                let partly = self.turn.as_ref().is_some_and(|t| t.partly);
                if partly { "The first part of this already ran, so nothing was sent now. Send only the rest." } else { "This action already ran. The duplicate was skipped. Stop and wait for a new request." }.to_string()
            } else {
                let done = host.act(steps)?; // carry them out
                if host.unsent() {
                    if single {
                        return Err("Paused \u{2014} The target changed. Ask again.".into());
                    }
                    if let Some(turn) = self.turn.as_mut() {
                        turn.previous = None; // the same call may come again
                    }
                }
                done
            };
            let output = if output.is_empty() { "Executed".to_string() } else { output };
            results.push(json!({"id": calls[i]["id"], "name": "desktop", "response": {"output": output}}));
        }
        if wrong.is_none() && !repeat {
            if let Some(turn) = self.turn.as_mut() {
                turn.partly = results.iter().any(|r| r["response"]["output"].as_str().is_some_and(|o| o.to_ascii_lowercase().contains("not sent")));
            }
        }
        if single { // nothing more to do
            let pointing = self.turn.take().is_some_and(|t| t.pointing);
            self.answer(results, "", true, host);
            self.cut = false;
            host.done(if pointing { "Marked" } else { "Done" });
            return Ok(());
        }
        let (data, hint) = self.look(host)?;
        if let (Some(hint), Some(last)) = (hint, results.last_mut()) {
            let words = format!("{}\n{hint}", last["response"]["output"].as_str().unwrap_or(""));
            last["response"]["output"] = json!(words);
        }
        let now = host.now();
        if let Some(turn) = self.turn.as_mut() {
            turn.deadline = now + ANSWER_WITHIN;
            (turn.answered, turn.again) = (false, 0);
            turn.asked = Some(NEXT_STEP.to_string());
            turn.handed = turn.tool_turn;
        }
        self.answer(results, &data, false, host);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*; // the code above
    use crate::skygemini_wire::google_read; // real event reading

    // A pretend app around the conversation.
    #[derive(Default)]
    struct Pretend {
        sent: Vec<Value>,   // messages that went out
        ran: usize,         // calls carried out
        ended: Vec<String>, // final words
        time: u64,          // the clock
        picture: String,    // what the screen shows
    }

    impl Host for Pretend {
        fn send(&mut self, message: Value) { self.sent.push(message) }
        fn frame(&mut self) -> Option<String> { Some(format!("{JPEG}{}", self.picture)) }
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

    // A tool call with this id.
    fn call(id: &str) -> Event {
        google_read(&json!({"toolCall": {"functionCalls": [{"id": id, "name": "desktop", "args": {"steps": [{"action": "press", "text": "enter", "effect": "none"}]}}]}}))
    }

    #[test]
    fn pictures_go_out_once_and_not_too_often() {
        let mut host = Pretend { picture: "a".into(), ..Default::default() };
        let mut screen = ScreenStream::default();
        screen.update(false, true, &mut host).unwrap(); // first
        screen.update(false, true, &mut host).unwrap(); // same picture
        assert_eq!((host.sent.len(), host.time), (1, 0));
        host.picture = "b".into(); // it changed
        screen.update(false, true, &mut host).unwrap();
        assert_eq!((host.sent.len(), host.time), (2, FRAME_EVERY)); // held back a second
    }

    #[test]
    fn runs_a_call_once_and_skips_a_repeat() {
        let mut host = Pretend { picture: "a".into(), ..Default::default() };
        let mut live = Live { direct: true, ..Default::default() };
        live.ask("send it", &mut host).unwrap();
        live.receive(call("1"), &mut host).unwrap();
        live.receive(call("1"), &mut host).unwrap(); // the same id again
        assert_eq!(host.ran, 1);
        live.receive(call("2"), &mut host).unwrap(); // the same steps again
        assert_eq!(host.ran, 1);
        live.receive(call("3"), &mut host).unwrap(); // and again
        assert_eq!(host.ended, ["Paused a repeated action. Ask to continue."]);
    }

    #[test]
    fn answers_and_gives_up_on_silence() {
        let mut host = Pretend { picture: "a".into(), ..Default::default() };
        let mut live = Live { direct: true, ..Default::default() };
        live.ask("hi", &mut host).unwrap();
        host.time = ANSWER_WITHIN;
        assert!(live.tick(&mut host).is_err()); // silent too long
        live.receive(Event { delta: Some("Hello".into()), ..google_read(&json!({})) }, &mut host).unwrap();
        live.receive(Event { done: true, ..google_read(&json!({})) }, &mut host).unwrap();
        assert_eq!(host.ended, ["Hello"]);
    }
}
