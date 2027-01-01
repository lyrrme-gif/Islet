// Reading a model's reply, streamed or in one piece, ported from app/chat-stream.js (MIT).
// Its own words can be private, so failures carry only our sentences. Nothing is acted on
// until the reply says it is finished. Not used by the engine yet.
// Left out: the web connection and its stop signal (the caller reads the bytes).

use regex::Regex; // text patterns
use serde_json::{json, Map, Value}; // replies are JSON
use std::sync::LazyLock; // build a pattern once

const MAX_BYTES: usize = 16 * 1024 * 1024; // long thinking adds up to megabytes
const MAX_EVENT: usize = 1024 * 1024; // one event never needs more

/// Why a reply could not be used.
#[derive(Debug, PartialEq)]
pub enum Trouble {
    Service(u16), // the service refused or failed, with this number
    Failed,       // the stream reported a failure
    Invalid,      // it made no sense
    TooLarge,     // too big to keep
    CutOff,       // it hit a limit in the middle
    WrongCall,    // a tool call that is not one complete object
    BadTool,      // a tool request we do not support
    Early,        // it ended before it was finished
}

impl Trouble {
    /// The sentence to show. `label` names the service.
    pub fn words(&self, label: &str) -> String {
        match self {
            Trouble::Service(401) => format!("Check your {label} API key."),
            Trouble::Service(402) => format!("{label} needs more credits."),
            Trouble::Service(429) => format!("{label} rate limit reached. Try again shortly."),
            // From 500 on the server failed, not the request.
            Trouble::Service(status) if *status < 500 => format!("{label} returned {status}. Check model availability."),
            Trouble::Service(status) => format!("{label} returned {status}."),
            Trouble::Failed => "The model stream failed.".into(),
            Trouble::Invalid | Trouble::CutOff => "The model sent an invalid response.".into(),
            Trouble::TooLarge => "The model response was too large.".into(),
            Trouble::WrongCall | Trouble::BadTool => "Unsupported tool request.".into(),
            Trouble::Early => "The model response ended early.".into(),
        }
    }

    /// What to tell the model so it can try again, if that makes sense.
    pub fn hint(&self) -> Option<&'static str> {
        match self {
            Trouble::CutOff => Some("Your reply was cut off before it was finished. Send a short, complete one."),
            Trouble::WrongCall => Some("Give each call an ID, the name desktop and one complete JSON object as its arguments."),
            _ => None,
        }
    }
}

static LIMIT_CODE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(?:rate_limit_exceeded|slow_down|insufficient_quota|credit_balance_exhausted|[a-z]+_(?:spend|usage)_limit_exceeded)$").expect("fixed pattern")
});

// Only the code says what went wrong after a request was accepted.
pub fn failure_status(error: &Value) -> Option<u16> {
    match &error["code"] {
        Value::Number(n) => n.as_u64().and_then(|n| u16::try_from(n).ok()),
        Value::String(code) if LIMIT_CODE.is_match(code) => Some(429),
        Value::String(code) if code == "server_error" => Some(500),
        Value::String(code) => code.trim().parse().ok(),
        _ => None,
    }
}

/// Limits, missing credit and server faults are reported as what they are.
pub fn check_failure(error: &Value) -> Result<(), Trouble> {
    match failure_status(error) {
        Some(status) if status == 402 || status == 429 || (500..600).contains(&status) => Err(Trouble::Service(status)),
        _ => Ok(()),
    }
}

// The reply ran out of room or time.
fn cut_off(reason: &Value) -> bool {
    matches!(reason.as_str(), Some("length" | "insufficient_system_resource"))
}

// It said all it wanted to. Google says "stop" after a streamed call too.
fn finished(reason: &Value, called: bool) -> bool {
    reason == "stop" || (called && reason == "tool_calls")
}

/// What a tool call asks for, or nothing if it is not a JSON object.
pub fn read_arguments(call: &Value) -> Option<Map<String, Value>> {
    serde_json::from_str(call["function"]["arguments"].as_str()?).ok()
}

/// Splits the byte stream into events. Pieces can break anywhere, even inside a letter.
#[derive(Default)]
pub struct Events {
    partial: Vec<u8>, // a line not yet ended
    data: String,     // the data lines of the current event
    size: usize,      // all bytes so far
    failed: bool,     // an "event: error" line came
    last_cr: bool,    // the last piece ended with a carriage return
    pub done: bool,   // nothing more will be read
}

impl Events {
    // One whole line.
    fn line(&mut self, out: &mut Vec<Result<Value, Trouble>>) {
        let bytes = std::mem::take(&mut self.partial);
        let Ok(line) = String::from_utf8(bytes) else {
            self.done = true;
            out.push(Err(Trouble::Invalid));
            return;
        };
        let lower = line.to_ascii_lowercase();
        if line == "data" || line.starts_with("data:") {
            let rest = line.get(5..).unwrap_or("");
            self.data.push('\n');
            self.data.push_str(rest.strip_prefix(' ').unwrap_or(rest));
        } else if lower.strip_prefix("event:").is_some_and(|name| name.trim() == "error") {
            self.failed = true;
        } else if line.is_empty() && self.failed {
            let mut event = self.parsed().unwrap_or_else(|| json!({}));
            if !event.is_object() {
                event = json!({});
            }
            event["type"] = json!("error");
            out.push(Ok(event));
            self.done = true;
        } else if line.is_empty() && !self.data.is_empty() {
            if self.data.trim() == "[DONE]" {
                self.done = true;
                return;
            }
            match self.parsed() {
                Some(event) => out.push(Ok(event)),
                None => {
                    self.done = true;
                    out.push(Err(Trouble::Invalid)); // the parser's message could hold private text
                }
            }
            self.data.clear();
        }
    }

    fn parsed(&self) -> Option<Value> {
        serde_json::from_str(&self.data).ok()
    }

    /// The next piece from the connection.
    pub fn push(&mut self, chunk: &[u8]) -> Vec<Result<Value, Trouble>> {
        let mut out = Vec::new();
        if self.done {
            return out;
        }
        self.size += chunk.len();
        if self.size > MAX_BYTES {
            self.done = true;
            out.push(Err(Trouble::TooLarge));
            return out;
        }
        for &byte in chunk {
            let skip = self.last_cr && byte == b'\n'; // the second half of a line end
            self.last_cr = byte == b'\r';
            if skip {
                continue;
            }
            if byte == b'\r' || byte == b'\n' {
                self.line(&mut out);
                if self.done {
                    return out;
                }
            } else {
                self.partial.push(byte);
            }
        }
        if self.partial.len() + self.data.len() > MAX_EVENT {
            self.done = true;
            out.push(Err(Trouble::TooLarge));
        }
        out
    }

    /// The connection ended (or dropped).
    pub fn end(&mut self) -> Vec<Result<Value, Trouble>> {
        let failed = self.failed && !self.done;
        self.done = true;
        if failed { vec![Ok(json!({ "type": "error" }))] } else { Vec::new() }
    }
}

// Add one piece of a tool call. Each piece names the call it belongs to.
fn append_tool(calls: &mut Vec<Value>, part: &Value) -> Result<(), Trouble> {
    let id = &part["id"];
    // Google leaves the number out. Another ID then starts the next call.
    let next = calls.last().map_or(true, |open| {
        let open = open["id"].as_str().unwrap_or("");
        let new = id.as_str().unwrap_or("");
        !open.is_empty() && !new.is_empty() && open != new
    });
    let index = match &part["index"] {
        Value::Null => Some(calls.len() - usize::from(!next)),
        other => other.as_u64().map(|n| n as usize),
    };
    let function_type = part["type"].is_null() || part["type"] == "function";
    let Some(index) = index.filter(|i| part.is_object() && *i <= calls.len() && function_type) else { return Err(Trouble::BadTool) };
    if index == calls.len() {
        calls.push(json!({ "id": "", "type": "function", "function": { "name": "", "arguments": "" } }));
    }
    let call = &mut calls[index];
    if !id.is_null() {
        // Some providers send the ID once and leave it blank later.
        let Some(new) = id.as_str() else { return Err(Trouble::BadTool) };
        let old = call["id"].as_str().unwrap_or("");
        if !old.is_empty() && !new.is_empty() && old != new {
            return Err(Trouble::BadTool);
        }
        if !new.is_empty() {
            call["id"] = json!(new);
        }
    }
    let function = &part["function"];
    if !function.is_null() && !function.is_object() {
        return Err(Trouble::Invalid);
    }
    for key in ["name", "arguments"] {
        if function[key].is_null() {
            continue;
        }
        let Some(more) = function[key].as_str() else { return Err(Trouble::Invalid) };
        let whole = format!("{}{more}", call["function"][key].as_str().unwrap_or(""));
        call["function"][key] = json!(whole);
    }
    // Some providers want their signature back in the next turn.
    if !part["extra_content"].is_null() {
        call["extra_content"] = part["extra_content"].clone();
    }
    Ok(())
}

// Is this value filled in the way JavaScript counts it (not empty, not false)?
fn filled(value: &Value) -> bool {
    !(value.is_null() || value == false || value == "" || value == 0)
}

// A role, if given, must be the assistant's.
fn wrong_role(role: &Value) -> bool {
    !role.is_null() && role != "assistant"
}

/// The message in a reply that came in one piece, if the model finished it.
pub fn whole_message(result: &Value) -> Result<Option<Value>, Trouble> {
    if result.is_null() {
        return Ok(None);
    }
    let error = if result["error"].is_null() { &result["choices"][0]["error"] } else { &result["error"] };
    check_failure(error)?;
    if !result.is_object() || !result["error"].is_null() || result["type"] == "error" {
        return Err(Trouble::Invalid);
    }
    let Some(choices) = result.get("choices") else { return Ok(None) };
    let Some(choices) = choices.as_array().filter(|c| c.len() <= 1) else { return Err(Trouble::Invalid) };
    let Some(choice) = choices.first() else { return Ok(None) };
    if !choice.is_object() {
        return Err(Trouble::Invalid);
    }
    let message = &choice["message"];
    if !message.is_null() && !message.is_object() {
        return Err(Trouble::Invalid);
    }
    let called = message["tool_calls"].as_array().is_some_and(|c| !c.is_empty());
    let reason = choice.get("finish_reason"); // some gateways leave it out
    let cut = reason.is_some_and(cut_off);
    let bad_index = choice.get("index").is_some_and(|i| *i != json!(0));
    if !choice["error"].is_null() || bad_index || reason.is_some_and(|r| !finished(r, called) && !cut) {
        return Err(Trouble::Invalid);
    }
    if message.is_null() && !cut {
        return Ok(None);
    }
    let calls = &message["tool_calls"];
    if !message["error"].is_null() || filled(&message["refusal"]) || wrong_role(&message["role"]) || !message["function_call"].is_null() || (!calls.is_null() && !calls.is_array()) {
        return Err(Trouble::Invalid);
    }
    if cut {
        return Err(Trouble::CutOff);
    }
    Ok(Some(message.clone()))
}

/// Builds a streamed reply, one event at a time.
pub struct Reply {
    message: Map<String, Value>, // what is said so far
    calls: Vec<Value>,           // the tool calls so far
    generation: Option<Value>,   // the reply's number: it must not change
}

impl Default for Reply {
    fn default() -> Self {
        let mut message = Map::new();
        message.insert("role".into(), json!("assistant"));
        message.insert("content".into(), Value::Null);
        Reply { message, calls: Vec::new(), generation: None }
    }
}

impl Reply {
    /// Gives the finished message once the reply says so. `on_text` gets the words so far.
    pub fn add(&mut self, chunk: &Value, mut on_text: impl FnMut(&str)) -> Result<Option<Value>, Trouble> {
        if !chunk["error"].is_null() || chunk["type"] == "error" {
            check_failure(if chunk["error"].is_null() { chunk } else { &chunk["error"] })?;
            return Err(Trouble::Failed);
        }
        let Some(choices) = chunk["choices"].as_array() else { return Err(Trouble::Invalid) };
        if choices.is_empty() {
            return Ok(None); // only usage numbers
        }
        if !chunk["id"].is_null() {
            let first = self.generation.get_or_insert_with(|| chunk["id"].clone());
            if !chunk["id"].is_string() || *first != chunk["id"] {
                return Err(Trouble::Invalid);
            }
        }
        let choice = &choices[0];
        if choices.len() != 1 || !choice.is_object() || choice.get("index").is_some_and(|i| *i != json!(0)) {
            return Err(Trouble::Invalid);
        }
        // Some gateways put the error on the choice.
        if !choice["error"].is_null() {
            check_failure(&choice["error"])?;
            return Err(Trouble::Invalid);
        }
        let delta = &choice["delta"];
        if (!delta.is_null() && !delta.is_object()) || !choice["message"].is_null() || !delta["error"].is_null() || !delta["function_call"].is_null() || filled(&delta["refusal"]) || wrong_role(&delta["role"]) {
            return Err(Trouble::Invalid);
        }
        for key in ["content", "reasoning", "reasoning_content"] {
            if delta[key].is_null() {
                continue;
            }
            let Some(more) = delta[key].as_str() else { return Err(Trouble::Invalid) };
            let whole = format!("{}{more}", self.message.get(key).and_then(Value::as_str).unwrap_or(""));
            self.message.insert(key.into(), json!(whole));
        }
        if !delta["reasoning_details"].is_null() {
            let Some(details) = delta["reasoning_details"].as_array() else { return Err(Trouble::Invalid) };
            let kept = self.message.entry("reasoning_details").or_insert_with(|| json!([]));
            if let Some(kept) = kept.as_array_mut() {
                kept.extend(details.iter().cloned());
            }
        }
        if !delta["tool_calls"].is_null() {
            let Some(parts) = delta["tool_calls"].as_array() else { return Err(Trouble::BadTool) };
            for part in parts {
                append_tool(&mut self.calls, part)?;
            }
        }
        if filled(&delta["content"]) {
            on_text(self.message["content"].as_str().unwrap_or(""));
        }
        // Only an explicit, matching end makes the reply count.
        let reason = &choice["finish_reason"];
        if reason.is_null() {
            return Ok(None);
        }
        if cut_off(reason) {
            return Err(Trouble::CutOff);
        }
        let done = finished(reason, !self.calls.is_empty());
        if !self.calls.is_empty() {
            if !done {
                return Err(Trouble::BadTool);
            }
            let broken = self.calls.iter().any(|c| {
                c["id"].as_str().map_or(true, |s| s.trim().is_empty()) || c["function"]["name"].as_str().map_or(true, |s| s.trim().is_empty()) || read_arguments(c).is_none()
            });
            if broken {
                return Err(Trouble::WrongCall);
            }
            self.message.insert("tool_calls".into(), Value::Array(std::mem::take(&mut self.calls)));
        } else if !done {
            return Err(Trouble::Invalid);
        }
        Ok(Some(Value::Object(std::mem::take(&mut self.message))))
    }
}

/// Why a request was refused, for a decision. Never show these words.
#[derive(Debug, Default)]
pub struct Refusal {
    pub reason: String, // the service's sentence
    pub limited: bool,  // a limit of the account
    pub param: Value,   // which setting it did not like
    pub kind: Value,    // its type
    pub code: Value,    // its code
}

/// Only a small error is read. A broken or big one still counts as a refusal.
pub fn refusal(body: &[u8]) -> Refusal {
    let Ok(result) = serde_json::from_slice::<Value>(body.get(..body.len().min(4096)).unwrap_or(body)) else { return Refusal::default() };
    if body.len() > 4096 {
        return Refusal::default();
    }
    // Google can put the error in a list.
    let error = if result.is_array() { &result[0]["error"] } else { &result["error"] };
    Refusal {
        reason: error["message"].as_str().unwrap_or("").to_string(),
        limited: filled(&error["metadata"]["limit_source"]),
        param: error["param"].clone(),
        kind: error["type"].clone(),
        code: error["code"].clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*; // the code above

    #[test]
    fn splits_anywhere() {
        let text = "data: {\"a\":\"é\"}\r\n\r\ndata: [DONE]\n\n".as_bytes();
        let mut events = Events::default();
        let got: Vec<_> = text.chunks(1).flat_map(|c| events.push(c)).collect();
        assert_eq!(got, vec![Ok(json!({ "a": "é" }))]);
        assert!(events.done);
        let mut events = Events::default();
        assert_eq!(events.push(b"event: error\n\n"), vec![Ok(json!({ "type": "error" }))]);
        assert_eq!(Events::default().push(b"data: {bad\n\n"), vec![Err(Trouble::Invalid)]);
    }

    #[test]
    fn builds_a_call_and_waits_for_the_end() {
        let mut reply = Reply::default();
        let first = json!({ "id": "g", "choices": [{ "delta": { "tool_calls": [{ "id": "c", "function": { "name": "desktop", "arguments": "{\"x\"" } }] } }] });
        assert_eq!(reply.add(&first, |_| {}), Ok(None));
        let second = json!({ "id": "g", "choices": [{ "delta": { "tool_calls": [{ "function": { "arguments": ":1}" } }] }, "finish_reason": "stop" }] });
        let done = reply.add(&second, |_| {}).unwrap().unwrap();
        assert_eq!(done["tool_calls"][0]["function"]["arguments"], "{\"x\":1}");
    }

    #[test]
    fn never_acts_on_half_a_reply() {
        let half = json!({ "choices": [{ "delta": { "tool_calls": [{ "id": "c", "function": { "name": "desktop", "arguments": "{" } }] }, "finish_reason": "tool_calls" }] });
        assert_eq!(Reply::default().add(&half, |_| {}), Err(Trouble::WrongCall));
        let cut = json!({ "choices": [{ "message": { "content": "a" }, "finish_reason": "length" }] });
        assert_eq!(whole_message(&cut), Err(Trouble::CutOff));
        let busy = json!({ "error": { "code": "insufficient_quota" } });
        assert_eq!(whole_message(&busy), Err(Trouble::Service(429)));
        assert_eq!(Trouble::Service(429).words("X"), "X rate limit reached. Try again shortly.");
        assert_eq!(refusal(br#"[{"error":{"message":"m","param":"stream"}}]"#).param, "stream");
    }
}
