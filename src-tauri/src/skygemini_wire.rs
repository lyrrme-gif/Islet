// The messages of the two live voice connections, ported from app/gemini-wire.js (MIT).
// Google's key goes only to Google, the OpenRouter key only to OpenRouter.
// This only builds and reads messages; there is no web socket yet. Not used by the engine yet.

use crate::skyrealtime::instructions; // what every model is told
use regex::Regex; // text patterns
use serde_json::{json, Value}; // the messages are JSON
use std::sync::LazyLock; // build a pattern once

// The full instructions of a live session.
fn prompt(preferences: &str) -> String {
    format!("{}\nYou receive a live desktop view. Wait for a spoken or typed request. Never act on a screen change alone. Call desktop immediately without narration. Wait for its result and the new screen before the next batch. For a single action, call the tool once. Do not repeat a scroll, keypress, click or label while the interface is updating. After success reply with one short sentence. Islet shows your replies only as text. It has no voice and plays no sound, so say that if the user can't hear you.\nUser preferences: {preferences}", instructions())
}

/// What goes with the picture after a step.
pub const NEXT_STEP: &str = "The screen after that step. Don't repeat what the result says was sent. If nothing is left to do, answer in one short sentence. Otherwise do the next step.";
/// A spoken request whose answer Google lost.
pub const SPOKEN_AGAIN: &str = "Your answer to what I just said got lost, and nothing was done. This is the screen now. Do what I asked.";
// Told to Google first after a request was stopped, so it does not think it was done.
const CUT_OFF: &str = "Note from Islet: the user stopped your last request before it was finished. Its last step may not have run, so don't say that it's done. Do nothing about it now. If the user asks you to carry on, look at the screen and do what is missing then.";

/// Has the account run out? The service's words stay private; only this answer is kept.
pub fn used_up(reason: &str) -> bool {
    static SPENT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)\b(?:402|429)\b|quota|rate.?limit|exhausted|credits").expect("fixed pattern"));
    SPENT.is_match(reason)
}

/// What one message from the service means. Everything starts empty.
#[derive(Default, Debug)]
pub struct Event {
    pub setup: bool,             // send the settings now
    pub ready: bool,             // the session can be used
    pub resume: Value,           // how to carry on after a reconnect
    pub renew: bool,             // the service will close soon
    pub started: bool,           // the person started speaking
    pub spoken: bool,            // the person said something
    pub transcript: Option<String>, // what was heard
    pub interrupted: bool,       // the answer was broken off
    pub cancelled: Value,        // calls that are withdrawn
    pub delta: Option<String>,   // a piece of the spoken answer, as text
    pub visible: String,         // text meant to be shown
    pub calls: Value,            // tool calls
    pub done: bool,              // the answer is complete
    pub error: Option<bool>,     // a failure; true = the account has run out
    pub cost: Option<f64>,       // what the session cost, in dollars
}

// A failure event. Only "used up or not" survives.
fn failure(error: &Value) -> Event {
    let words: Vec<String> = ["code", "status", "type", "message"]
        .iter()
        .map(|k| error[*k].as_str().map_or_else(|| error[*k].to_string(), str::to_string)) // numbers too
        .collect();
    Event { error: Some(used_up(&words.join(" "))), ..Event::default() }
}

// ---- Google ----

/// The address for Google. The key's odd characters are written as %xx.
pub fn google_url(key: &str) -> String {
    let safe: String = key.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.!~*'()".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect();
    format!("wss://generativelanguage.googleapis.com/ws/google.ai.generativelanguage.v1beta.GenerativeService.BidiGenerateContent?key={safe}")
}

/// The first message: model, instructions and the desktop tool. `handle` resumes a session.
pub fn google_setup(model: &str, preferences: &str, tool: &Value, handle: Option<&str>) -> Value {
    json!({ "setup": {
        "model": format!("models/{model}"),
        "generationConfig": { "responseModalities": ["AUDIO"], "mediaResolution": "MEDIA_RESOLUTION_HIGH" }, // sharp enough for small buttons
        "systemInstruction": { "parts": [{ "text": prompt(preferences) }] },
        "inputAudioTranscription": {},
        "outputAudioTranscription": {},
        "realtimeInputConfig": { "automaticActivityDetection": { "silenceDurationMs": 260 } },
        "contextWindowCompression": { "slidingWindow": {} },
        "sessionResumption": handle.map_or(json!({}), |h| json!({ "handle": h })),
        "tools": [{ "functionDeclarations": [{ "name": tool["name"], "description": tool["description"], "parametersJsonSchema": tool["parameters"], "behavior": "NON_BLOCKING" }] }],
    } })
}

/// A piece of the microphone's sound (base64).
pub fn google_audio(data: &str) -> Value {
    json!({ "realtimeInput": { "audio": { "mimeType": "audio/pcm;rate=16000", "data": data } } })
}

/// A picture of the screen while watching (base64 JPEG).
pub fn google_image(data: &str) -> Value {
    json!({ "realtimeInput": { "video": { "mimeType": "image/jpeg", "data": data } } })
}

/// Words and the exact screen together, as one turn in order.
pub fn google_turn(text: &str, picture: &str) -> Value {
    json!({ "clientContent": { "turns": [{ "role": "user", "parts": [{ "inlineData": { "mimeType": "image/jpeg", "data": picture } }, { "text": text }] }], "turnComplete": true } })
}

/// Tell Google about a stopped request without asking for an answer.
pub fn google_cut_off() -> Value {
    json!({ "clientContent": { "turns": [{ "role": "user", "parts": [{ "text": CUT_OFF }] }], "turnComplete": false } })
}

/// Tool results wait silently; the full picture follows as its own turn.
pub fn google_results(mut calls: Vec<Value>, picture: &str, finished: bool) -> Vec<Value> {
    for call in &mut calls {
        call["scheduling"] = json!("SILENT"); // no answer to the result alone
    }
    let mut out = vec![json!({ "toolResponse": { "functionResponses": calls } })];
    if !finished {
        out.push(google_turn(NEXT_STEP, picture)); // now ask for the next step
    }
    out
}

/// Read one message from Google.
pub fn google_read(e: &Value) -> Event {
    if !e["error"].is_null() {
        return failure(&e["error"]);
    }
    let content = &e["serverContent"];
    let voice = e["voiceActivity"]["type"].as_str();
    let heard = content["inputTranscription"]["text"].as_str();
    let visible = content["modelTurn"]["parts"].as_array().map_or_else(String::new, |parts| {
        parts.iter().filter(|p| p["thought"].is_null() || p["thought"] == false).filter_map(|p| p["text"].as_str()).collect() // never the thinking
    });
    Event {
        ready: !e["setupComplete"].is_null(),
        resume: e["sessionResumptionUpdate"].clone(),
        renew: !e["goAway"].is_null(),
        started: voice == Some("ACTIVITY_START"),
        spoken: voice == Some("ACTIVITY_END") || heard.is_some_and(|t| !t.trim().is_empty()),
        transcript: heard.map(str::to_string),
        interrupted: content["interrupted"] == true,
        cancelled: e["toolCallCancellation"]["ids"].clone(),
        delta: content["outputTranscription"]["text"].as_str().map(str::to_string),
        visible,
        calls: e["toolCall"]["functionCalls"].clone(),
        done: content["turnComplete"] == true && content["interactionStatus"] != "IN_PROGRESS",
        ..Event::default()
    }
}

// ---- OpenRouter ----

/// The address for OpenRouter. The key goes in a header, not here.
pub fn router_url(model: &str) -> String {
    format!("wss://openrouter.ai/api/alpha/realtime?model={}", model.replace('/', "%2F").replace(':', "%3A"))
}

/// The session settings for OpenRouter.
pub fn router_setup(preferences: &str, tool: &Value) -> Value {
    json!({ "type": "session.update", "session": {
        "type": "realtime",
        "output_modalities": ["audio"],
        "instructions": prompt(preferences),
        "tools": [tool],
        "audio": { "input": { "format": { "type": "audio/pcm", "rate": 24000 }, "turn_detection": { "type": "server_vad", "silence_duration_ms": 260 } } },
    } })
}

// Wrap something as a new item of the conversation.
fn item(value: Value) -> Value {
    json!({ "type": "conversation.item.create", "item": value })
}

// A message from the person with one part.
fn message(part: Value) -> Value {
    item(json!({ "type": "message", "role": "user", "content": [part] }))
}

/// A piece of the microphone's sound (base64).
pub fn router_audio(data: &str) -> Value {
    json!({ "type": "input_audio_buffer.append", "audio": data })
}

/// A picture of the screen (base64 JPEG).
pub fn router_image(data: &str) -> Value {
    message(json!({ "type": "input_image", "image_url": format!("data:image/jpeg;base64,{data}") }))
}

/// Typed words, then "answer now".
pub fn router_text(text: &str) -> Vec<Value> {
    vec![message(json!({ "type": "input_text", "text": text })), json!({ "type": "response.create" })]
}

/// Tool results, then "answer now" unless the work is over.
pub fn router_results(calls: &[Value], finished: bool) -> Vec<Value> {
    let mut out: Vec<Value> = calls.iter().map(|c| item(json!({ "type": "function_call_output", "call_id": c["id"], "output": c["response"]["output"] }))).collect();
    if !finished {
        out.push(json!({ "type": "response.create" }));
    }
    out
}

/// Read one message from OpenRouter.
pub fn router_read(e: &Value) -> Event {
    let mut out = Event::default();
    let text = |key: &str| e[key].as_str().map(str::to_string); // a text field, if there
    match e["type"].as_str().unwrap_or("") {
        "session.created" => out.setup = true,
        "session.updated" => out.ready = true,
        "input_audio_buffer.speech_started" => out.started = true,
        "input_audio_buffer.speech_stopped" => out.spoken = true,
        "conversation.item.input_audio_transcription.completed" => {
            out.transcript = text("transcript");
            out.spoken = out.transcript.as_deref().is_some_and(|t| !t.trim().is_empty());
        }
        "response.output_audio_transcript.delta" | "response.output_text.delta" => out.delta = text("delta"),
        "response.done" => {
            let response = &e["response"];
            match response["status"].as_str() {
                Some("cancelled") => out.interrupted = true,
                Some("completed") => {
                    let calls: Vec<Value> = response["output"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .filter(|i| i["type"] == "function_call")
                        .map(|c| {
                            // A half-written call gets no arguments.
                            let args = c["arguments"].as_str().filter(|_| c["status"] == "completed").and_then(|a| serde_json::from_str(a).ok()).unwrap_or(Value::Null);
                            json!({ "id": c["call_id"], "name": c["name"], "args": args })
                        })
                        .collect();
                    if calls.is_empty() {
                        out.done = true;
                    } else {
                        out.calls = json!(calls);
                    }
                }
                _ => return failure(&response["status_details"]["error"]),
            }
        }
        "error" => return failure(&e["error"]),
        "openrouter.session.cost" => out.cost = e["cost_dollars"].as_f64(),
        _ => {}
    }
    out
}

#[cfg(test)] // only built for tests
mod tests {
    use super::*; // the code above

    #[test]
    fn google_messages() {
        assert!(google_url("a b&").ends_with("key=a%20b%26"));
        let out = google_results(vec![json!({ "id": "1" })], "pic", false);
        assert_eq!(out.len(), 2);
        assert_eq!(out[0]["toolResponse"]["functionResponses"][0]["scheduling"], "SILENT");
        let read = google_read(&json!({ "serverContent": { "turnComplete": true, "modelTurn": { "parts": [{ "text": "no", "thought": true }, { "text": "yes" }] } } }));
        assert!(read.done);
        assert_eq!(read.visible, "yes");
        assert_eq!(google_read(&json!({ "error": { "code": 429 } })).error, Some(true));
    }

    #[test]
    fn router_messages() {
        let done = json!({ "type": "response.done", "response": { "status": "completed", "output": [{ "type": "function_call", "call_id": "c", "name": "desktop", "status": "completed", "arguments": "{\"a\":1}" }] } });
        assert_eq!(router_read(&done).calls[0]["args"]["a"], 1);
        assert!(router_read(&json!({ "type": "response.done", "response": { "status": "completed", "output": [] } })).done);
        assert_eq!(router_read(&json!({ "type": "error", "error": { "message": "bad" } })).error, Some(false));
        assert_eq!(router_results(&[], true).len(), 0);
        assert_eq!(router_url("openai/gpt:x"), "wss://openrouter.ai/api/alpha/realtime?model=openai%2Fgpt%3Ax");
    }
}
