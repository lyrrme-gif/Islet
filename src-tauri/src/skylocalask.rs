// The loop for a model on this PC: ask() and look() of Opensky's app/local-vision.js (MIT, see THIRD_PARTY.md).
// Speech, workflows and numbered choices are left to the caller. It sends nothing itself.
#![allow(dead_code)] // not used by the engine yet

use crate::skyagent::{Acted, Shot}; // a picture, and what happened to steps
use crate::skylocalvision::{closer, kind, marker, reply_format, sort_messages, strict, stuck, ANSWER_RULES, TASK_RULES}; // the pure parts
use crate::skyplan::{repeats, uses_reference, LONG_PAUSE, MAX_ROUNDS}; // plan limits
use crate::skyview::{around, Next, Refusal, Region, View}; // full screen or close-up
use serde_json::{json, Value}; // messages are JSON

const ZOOM_INSTRUCTIONS: &str = " If a small target is unclear, inspect it first. Use zoom alone in steps, for example [{\"action\":\"zoom\",\"x\":400,\"y\":300,\"w\":200,\"h\":150,\"effect\":\"none\"}]. Give the top left and size as whole numbers on the 0-1000 full screen. Keep w and h between 10 and 500 and the rectangle inside the screen. This only reads the screen. At most three close-ups per request."; // from Opensky's zoom.js
const UNSURE: &str = "Opensky did the first part, but can't tell if it's finished. Check the screen, then ask for the next step.";

// Everything that touches the outside world.
pub trait Local {
    fn stopped(&self) -> bool; // did the person say stop?
    fn look(&mut self, part: Option<Region>) -> Result<Shot, String>; // a picture
    fn complete(&mut self, messages: &[Value], point: bool, schema: Option<Value>) -> Result<String, String>; // None = plain words
    fn act(&mut self, steps: &Value) -> Result<Acted, String>; // checked and sent elsewhere
}

// Which server answers.
pub struct Setup<'a> {
    pub studio: bool,           // OpenAI-style messages (Studio and Opensky's own server)
    pub here: bool,             // Opensky's own small model
    pub references: bool,       // controls can be chosen by name
    pub zoom: bool,             // close-ups allowed
    pub system: &'a str,        // the shared instructions
    pub preferences: &'a str,   // the person's own wishes
}

// One user message with a picture, in the shape this server reads.
fn pictured(studio: bool, image: &str, words: &str) -> Value {
    if studio {
        json!({"role": "user", "content": [{"type": "image_url", "image_url": {"url": image}}, {"type": "text", "text": words}]})
    } else {
        json!({"role": "user", "content": words, "images": [image.split_once(',').map_or("", |(_, data)| data)]}) // Ollama wants the data alone
    }
}

// Keep the last four questions and answers.
fn remember(history: &mut Vec<Value>, said: &str, answer: String) -> String {
    history.push(json!({"role": "user", "content": said}));
    history.push(json!({"role": "assistant", "content": answer}));
    history.drain(..history.len().saturating_sub(8));
    if answer.is_empty() { "Done".to_string() } else { answer }
}

// A question about the screen. Nothing it says can become a click.
fn look(local: &mut impl Local, setup: &Setup, said: &str, history: &mut Vec<Value>) -> Result<String, String> {
    let shot = local.look(None)?;
    let mut messages = vec![json!({"role": "system", "content": format!("{ANSWER_RULES} Preferences: {}", setup.preferences)})];
    messages.extend(history.iter().cloned());
    messages.push(pictured(true, &shot.image, said));
    let answer = local.complete(&messages, false, None)?.trim().to_string();
    if answer.is_empty() {
        return Err("Missing local model response.".into());
    }
    Ok(remember(history, said, answer))
}

// Run one request. "target" is set when the person only asked to point at something.
pub fn ask(local: &mut impl Local, setup: &Setup, said: &str, target: Option<&str>, history: &mut Vec<Value>) -> Result<String, String> {
    // The small model first settles "words or action?" without a picture.
    if setup.here && target.is_none() {
        let reply = local.complete(sort_messages(said).as_array().map_or(&[][..], Vec::as_slice), false, Some(crate::skylocalvision::sorting()))?;
        if kind(&reply).as_deref() == Some("answer") {
            return look(local, setup, said, history);
        }
    }
    let mut messages = Vec::new();
    if target.is_none() {
        let zoom = if setup.zoom { ZOOM_INSTRUCTIONS } else { "" };
        let format = if setup.here {
            TASK_RULES.to_string()
        } else {
            let shape = if setup.studio { format!("Follow this schema: {}", reply_format(setup.references, zoom)) } else { String::new() };
            format!(" Reply with JSON only, {{\"answer\":\"short final answer\",\"steps\":[]}} or {{\"answer\":\"\",\"steps\":[{{\"action\":\"scroll\",\"dy\":600,\"effect\":\"none\"}}]}}. {shape}")
        };
        messages.push(json!({"role": "system", "content": format!("{}{format}{zoom} Preferences: {}", setup.system, setup.preferences)}));
        messages.extend(history.iter().cloned());
    }
    let mut view = View::default();
    let mut part: Option<Region> = None; // close-up wanted next
    let mut aim: Option<(Value, String)> = None; // first click getting a closer look, and its question
    let (mut aimed, mut rejected, mut ran, mut unsent) = (false, false, false, false);
    let mut retry: Option<String> = None;
    let mut past: Vec<Vec<Value>> = Vec::new();
    let mut round = 0;
    while round < MAX_ROUNDS {
        if local.stopped() {
            return Ok(String::new());
        }
        let shot = local.look(part.take())?;
        let mode = view.shown(shot.part, shot.pixels, shot.outdated);
        let again = aim.take();
        if again.is_none() {
            round += 1; // a closer look is still the same step
        }
        let first = again.as_ref().filter(|_| view.region.is_some()).map(|(step, _)| step.clone());
        let prompt = match target {
            Some(target) => format!("Point to the center of the {target} in this screenshot. Return only one [x,y] pair, normalized from 0 to 1000 with origin at the top left. No explanation or markdown."),
            None => retry.take().or_else(|| again.map(|(_, prompt)| prompt)).unwrap_or_else(|| match (mode.is_empty(), round) {
                (false, _) => mode,
                (true, 1) => said.to_string(),
                _ => "Here is the updated screen. Continue only if needed.".to_string(),
            }),
        };
        let words = if shot.hint.is_empty() { prompt.clone() } else { format!("{}\n{prompt}", shot.hint) };
        messages.push(pictured(setup.studio, &shot.image, &words));
        let schema = if setup.here { strict(setup.references, setup.zoom) } else { reply_format(setup.references, "") };
        let content = local.complete(&messages, target.is_some(), Some(schema))?;
        if local.stopped() {
            return Ok(String::new());
        }
        if let Some(target) = target {
            let (x, y) = marker(&content).ok_or("I couldn't locate that control.")?;
            local.act(&json!([{"action": "label", "text": target, "x": x, "y": y}]))?; // only draws
            return Ok(format!("Marked: {target}"));
        }
        let mut reply: Value = serde_json::from_str(&content).map_err(|_| "The local model didn't return valid JSON. Try a shorter request or a different model.")?;
        // Opensky's own server sends one or the other, never both.
        if setup.here && reply.is_object() {
            reply.as_object_mut().into_iter().for_each(|map| {
                map.entry("answer").or_insert(json!(""));
                map.entry("steps").or_insert(json!([]));
            });
        }
        let (Some(answer), Some(steps)) = (reply["answer"].as_str(), reply["steps"].as_array()) else {
            return Err("Invalid model response.".into());
        };
        if steps.is_empty() && first.is_none() {
            if !ran && answer.trim().is_empty() {
                if !past.is_empty() || unsent {
                    return Ok("Paused. Ask to continue.".into());
                }
                return Err("Missing local model response.".into());
            }
            return Ok(remember(history, said, answer.to_string()));
        }
        ran = false; // an earlier step cannot stand in for a rejected one
        if let Some(last) = messages.last_mut() {
            *last = json!({"role": "user", "content": prompt}); // drop the old picture
        }
        messages.push(json!({"role": "assistant", "content": content}));
        let resolved = view.resolve(Value::Array(steps.clone()));
        let checked = if let Some(first) = first {
            // Only the place may change; without one, the first click counts.
            let found = match resolved {
                Ok(Next::Steps(found)) => found.as_array().filter(|l| l.len() == 1).map(|l| l[0].clone()),
                _ => None,
            };
            json!([closer(&first, found.as_ref())])
        } else {
            match resolved {
                Ok(Next::Zoom(wanted)) => {
                    rejected = false;
                    part = Some(wanted);
                    continue;
                }
                Ok(Next::Steps(checked)) => checked,
                Err(Refusal::Position) => return Err("Invalid position".into()),
                Err(refusal) => {
                    let (Refusal::Plan(error) | Refusal::Closeup(error)) = &refusal else { unreachable!() };
                    if rejected && view.leave(&refusal) {
                        rejected = false;
                        continue;
                    }
                    // Nothing ran yet, so say why and let it correct the steps, but not twice in a row.
                    let closeup = matches!(refusal, Refusal::Closeup(_));
                    if rejected || (!closeup && (view.region.is_some() || steps.iter().any(uses_reference))) {
                        return Err(error.message.clone());
                    }
                    rejected = true;
                    let hint = error.hint.as_deref().filter(|_| closeup && view.region.is_none()).map_or(String::new(), |h| format!("{h} "));
                    retry = Some(format!("Opensky rejected those steps before running them: {}. {hint}Nothing changed on screen. Reply again for the same request and follow the schema exactly.", error.message));
                    continue;
                }
            }
        };
        rejected = false;
        let list = checked.as_array().cloned().unwrap_or_default();
        // The first click gets a closer look before it is sent.
        let click = list.len() == 1 && list[0]["action"].as_str().is_some_and(|a| a.ends_with("click"));
        if !aimed && click && view.region.is_none() {
            if let (Some((w, h)), Some(x), Some(y)) = (shot.pixels, list[0]["x"].as_f64(), list[0]["y"].as_f64()) {
                if let Some(close) = view.aim(around(w, h, x, y)) {
                    aimed = true;
                    part = Some(close);
                    aim = Some((list[0].clone(), prompt));
                    messages.truncate(messages.len() - 2);
                    continue;
                }
            }
        }
        if setup.here && stuck(&past, &list, repeats) {
            return Ok(remember(history, said, UNSURE.to_string()));
        }
        let done: Acted = local.act(&checked)?;
        unsent = done.unsent;
        ran = !unsent;
        if ran {
            past.push(list);
        }
        if !done.said.is_empty() {
            messages.push(json!({"role": "user", "content": done.said}));
        }
    }
    Err(LONG_PAUSE.into())
}

// Tests, run with: cargo test skylocalask. The model is a stand-in.
#[cfg(test)]
mod tests {
    use super::*; // the code above

    // Replies are read from a list; steps are counted, never sent.
    struct Fake {
        replies: Vec<&'static str>,
        acts: usize,
    }

    impl Local for Fake {
        fn stopped(&self) -> bool {
            false
        }
        fn look(&mut self, part: Option<Region>) -> Result<Shot, String> {
            Ok(Shot { image: "data:image/png;base64,AA".into(), part, pixels: Some((1920.0, 1080.0)), hint: String::new(), outdated: false })
        }
        fn complete(&mut self, _: &[Value], _: bool, _: Option<Value>) -> Result<String, String> {
            Ok(self.replies.remove(0).to_string())
        }
        fn act(&mut self, _: &Value) -> Result<Acted, String> {
            self.acts += 1;
            Ok(Acted { said: String::new(), unsent: false })
        }
    }

    // The settings of Opensky's own model.
    fn setup() -> Setup<'static> {
        Setup { studio: true, here: true, references: false, zoom: false, system: "", preferences: "" }
    }

    #[test]
    fn a_question_gets_words_and_no_input() {
        let mut fake = Fake { replies: vec![r#"{"kind":"answer"}"#, "It is a clock."], acts: 0 };
        let mut history = Vec::new();
        assert_eq!(ask(&mut fake, &setup(), "what is this", None, &mut history), Ok("It is a clock.".into()));
        assert_eq!((fake.acts, history.len()), (0, 2));
    }

    #[test]
    fn the_same_step_again_is_not_sent() {
        let scroll = r#"{"steps":[{"action":"type","text":"a","effect":"none"}]}"#;
        let mut fake = Fake { replies: vec![r#"{"kind":"do"}"#, scroll, scroll], acts: 0 };
        assert_eq!(ask(&mut fake, &setup(), "type a", None, &mut Vec::new()), Ok(UNSURE.into()));
        assert_eq!(fake.acts, 1);
    }
}
