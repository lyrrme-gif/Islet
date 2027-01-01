// One request through Codex (Opensky's `Subscription.ask` and `receive` in app/codex.js).
// NOT run against a real Codex. The screen and the actions are given by the caller.

use crate::skycodex_server::Server; // the running Codex
use serde_json::{json, Value}; // the messages
use std::time::Duration; // how long to wait

// What one desktop call gave: words for the model and the new picture.
pub struct Done {
    pub words: String, // what happened
    pub image: String, // the screen now, as a data URL
}

// The words and picture sent back. An unchanged screen is not sent twice.
pub fn content(done: &Done, last: &str) -> Value {
    if done.image == last {
        let words = format!("{}\nFresh screenshot is unchanged. Refer to the last image in this turn.", done.words);
        return json!([{"type": "inputText", "text": words}]);
    }
    json!([{"type": "inputText", "text": done.words}, {"type": "inputImage", "imageUrl": done.image}])
}

// The first message of a turn: the screen, then what the person asked.
pub fn input(image: &str, asked: &str) -> Value {
    json!([{"type": "image", "url": image}, {"type": "text", "text": asked, "text_elements": []}])
}

// Runs the request on an open thread and gives back the final answer.
// `act` runs the steps of one call. Its error ends the request: nothing is repeated.
// `stopped` is asked between messages, so Stop works.
pub fn run(
    server: &mut Server,
    thread: &str,
    image: &str,
    asked: &str,
    most_rounds: usize,
    mut act: impl FnMut(&Value) -> Result<Done, (String, bool)>,
    stopped: impl Fn() -> bool,
) -> Result<String, String> {
    let started = server.request("turn/start", json!({
        "threadId": thread, "input": input(image, asked), "effort": "low",
        "serviceTierForTurn": "default", // not the speed from the person's own settings
    }))?;
    let turn = started["turn"]["id"].clone();
    let (mut reply, mut rounds, mut last) = (String::new(), 0, image.to_string());
    let mut seen: Vec<Value> = Vec::new(); // calls already answered
    let mut replanned = false; // one correction until a plan runs again
    loop {
        if stopped() {
            let _ = server.request("turn/interrupt", json!({"threadId": thread, "turnId": turn}));
            return Err("Cancelled".to_string());
        }
        let message = server.next_event(Duration::from_secs(120))?;
        let (id, method, p) = (&message["id"], message["method"].as_str().unwrap_or(""), &message["params"]);
        let ours = p["threadId"] == thread && (p["turnId"] == turn || p["turn"]["id"] == turn);
        if !ours {
            if !id.is_null() {
                server.send(&json!({"id": id, "result": {"success": false, "contentItems": []}}))?; // an old call
            }
            continue;
        }
        match method {
            "item/tool/call" => {
                if id.is_null() || seen.contains(id) {
                    return Err("Duplicate tool request.".to_string());
                }
                seen.push(id.clone());
                rounds += 1;
                if p["tool"] != "desktop" || rounds > most_rounds {
                    return Err("Paused. Ask to continue.".to_string());
                }
                let done = match act(&p["arguments"]["steps"]) {
                    Ok(done) => done,
                    Err((fix, true)) if !replanned => {
                        replanned = true;
                        reply.clear();
                        let words = format!("Nothing ran in this call. Do not repeat earlier actions. {fix}");
                        server.send(&json!({"id": id, "result": {"success": false, "contentItems": [{"type": "inputText", "text": words}]}}))?;
                        continue;
                    }
                    Err((words, _)) => return Err(words),
                };
                replanned = false; // this plan ran
                server.send(&json!({"id": id, "result": {"success": true, "contentItems": content(&done, &last)}}))?;
                last = done.image;
            }
            "error" if p["willRetry"] == true => reply.clear(), // Codex sends the whole answer again
            "item/agentMessage/delta" => reply.push_str(p["delta"].as_str().unwrap_or("")),
            "item/completed" if p["item"]["type"] == "agentMessage" => {
                if let Some(text) = p["item"]["text"].as_str() {
                    reply = text.to_string();
                }
            }
            "turn/completed" => {
                if p["turn"]["status"] != "completed" {
                    return Err(match crate::skycodex::failure(&p["turn"]["error"], "ChatGPT request interrupted.") {
                        crate::skycodex::Failure::SignIn => "Sign in with ChatGPT in Settings.".to_string(),
                        crate::skycodex::Failure::Service(status) => format!("ChatGPT returned {status}."),
                        crate::skycodex::Failure::Message(words) => words,
                    });
                }
                return Ok(if reply.is_empty() { "Done".to_string() } else { reply });
            }
            _ => {} // nothing to do
        }
    }
}

#[cfg(test)] // only built for tests
mod tests {
    use super::*; // the functions above

    // The same picture is not sent twice.
    #[test]
    fn skips_an_unchanged_picture() {
        let done = Done { words: "Executed".to_string(), image: "a".to_string() };
        assert_eq!(content(&done, "a").as_array().map(Vec::len), Some(1));
        assert_eq!(content(&done, "b").as_array().map(Vec::len), Some(2));
    }
}