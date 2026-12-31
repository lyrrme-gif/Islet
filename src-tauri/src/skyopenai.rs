// OpenAI's current models only call tools through the "Responses" way of talking. This translates
// our messages to it and reads the reply, ported from app/openai.js (MIT).
// Not used by the engine yet. Left out: the web call itself and the Google class (they need
// vercel.js, chat-stream.js and trouble.js).

use serde_json::{json, Map, Value}; // messages are JSON

/// Our messages as the service wants them. The system message goes separately.
pub fn input(messages: &[Value]) -> Vec<Value> {
    let mut out = Vec::new(); // the translated list
    for message in messages {
        let role = message["role"].as_str().unwrap_or("");
        let content = &message["content"];
        if role == "system" {
            continue;
        }
        if role == "tool" {
            out.push(json!({ "type": "function_call_output", "call_id": message["tool_call_id"], "output": content }));
        } else if let Some(items) = message["output"].as_array() {
            out.extend(items.iter().cloned()); // replay every item, hidden reasoning too, in order
        } else if role == "assistant" {
            out.push(json!({ "role": role, "content": content }));
        } else {
            let content = match content.as_array() {
                None => content.clone(), // plain text
                Some(parts) => parts
                    .iter()
                    .map(|part| {
                        if part["type"] == "image_url" {
                            json!({ "type": "input_image", "image_url": part["image_url"]["url"] })
                        } else {
                            json!({ "type": "input_text", "text": part["text"] })
                        }
                    })
                    .collect(),
            };
            out.push(json!({ "role": role, "content": content }));
        }
    }
    out
}

/// The request. `tool` has name, description and parameters. `whole` asks for one piece.
pub fn payload(model: &str, messages: &[Value], dialogue: bool, tool: &Value, whole: bool) -> Value {
    let mut body = Map::new();
    body.insert("model".into(), json!(model));
    body.insert("stream".into(), json!(!whole));
    body.insert("store".into(), json!(false)); // ask OpenAI not to keep screenshots and replies
    body.insert("reasoning".into(), json!({ "effort": "low" }));
    body.insert("parallel_tool_calls".into(), json!(false)); // one step at a time
    if let Some(system) = messages.iter().find(|m| m["role"] == "system") {
        body.insert("instructions".into(), system["content"].clone());
    }
    body.insert("input".into(), Value::Array(input(messages)));
    if !dialogue {
        // only talking needs no tool
        let tool = json!({ "type": "function", "name": tool["name"], "description": tool["description"], "parameters": tool["parameters"], "strict": false });
        body.insert("tools".into(), json!([tool]));
    }
    Value::Object(body)
}

/// Some models stream only for verified accounts and say so: ask again in one piece.
pub fn needs_whole(status: u16, refused_param: &str, already_whole: bool) -> bool {
    status == 400 && !already_whole && refused_param == "stream"
}

/// Why no reply could be used.
#[derive(Debug, PartialEq)]
pub enum Failure {
    CutOff,        // the reply hit the length limit
    Service(Value), // the service said it failed (its error, never shown to people as it is)
    Invalid,       // ended early or made no sense: never act on part of a reply
}

/// Reads the events of a reply. `on_text` gets the words so far. A reply sent in one piece
/// is one event: {"type": "response.<status>", "response": <it>}.
pub fn read(events: impl IntoIterator<Item = Value>, mut on_text: impl FnMut(&str)) -> Result<Value, Failure> {
    let mut text = String::new(); // the words so far
    for event in events {
        let kind = event["type"].as_str().unwrap_or("");
        if kind == "response.output_text.delta" {
            let Some(delta) = event["delta"].as_str() else { break };
            text.push_str(delta);
            on_text(&text);
        }
        if kind == "response.incomplete" && event["response"]["incomplete_details"]["reason"] == "max_output_tokens" {
            return Err(Failure::CutOff);
        }
        if ["response.failed", "response.incomplete", "error"].contains(&kind) {
            let error = [&event["response"]["error"], &event["error"]].into_iter().find(|e| !e.is_null()).unwrap_or(&event);
            return Err(Failure::Service(error.clone()));
        }
        if kind != "response.completed" {
            continue;
        }
        let response = &event["response"];
        let Some(output) = response["output"].as_array().filter(|_| response["status"] == "completed") else { break };
        let calls: Vec<&Value> = output.iter().filter(|item| item["type"] == "function_call").collect();
        if calls.iter().any(|c| c["status"].as_str().is_some_and(|s| !s.is_empty() && s != "completed")) {
            break; // a half-made tool call
        }
        let parts: Vec<&Value> = output
            .iter()
            .filter(|item| item["type"] == "message")
            .filter_map(|item| item["content"].as_array())
            .flatten()
            .collect();
        let said: String = parts.iter().filter(|p| p["type"] == "output_text").filter_map(|p| p["text"].as_str()).collect();
        let refusal = parts.iter().find(|p| p["type"] == "refusal").and_then(|p| p["refusal"].as_str()).filter(|r| !r.is_empty());
        let content = if said.is_empty() { refusal.map_or(Value::Null, |r| json!(r)) } else { json!(said) };
        let mut reply = json!({ "role": "assistant", "content": content, "output": output });
        if !calls.is_empty() {
            reply["tool_calls"] = calls
                .iter()
                .map(|c| json!({ "id": c["call_id"], "type": "function", "function": { "name": c["name"], "arguments": c["arguments"] } }))
                .collect();
        }
        return Ok(reply);
    }
    Err(Failure::Invalid)
}

#[cfg(test)]
mod tests {
    use super::*; // the code above

    #[test]
    fn translates_messages() {
        let messages = [
            json!({ "role": "system", "content": "be short" }),
            json!({ "role": "user", "content": [{ "type": "text", "text": "hi" }, { "type": "image_url", "image_url": { "url": "data:x" } }] }),
            json!({ "role": "assistant", "output": [{ "type": "reasoning" }] }),
            json!({ "role": "tool", "tool_call_id": "c1", "content": "done" }),
        ];
        let body = payload("m", &messages, false, &json!({ "name": "desktop" }), false);
        assert_eq!(body["instructions"], "be short");
        assert_eq!(body["input"][0]["content"][1], json!({ "type": "input_image", "image_url": "data:x" }));
        assert_eq!(body["input"][1], json!({ "type": "reasoning" }));
        assert_eq!(body["input"][2]["call_id"], "c1");
        assert_eq!(body["tools"][0]["name"], "desktop");
        assert!(payload("m", &messages, true, &Value::Null, false).get("tools").is_none());
    }

    #[test]
    fn reads_a_reply_and_refuses_half_of_one() {
        let done = json!({ "type": "response.completed", "response": { "status": "completed", "output": [
            { "type": "message", "content": [{ "type": "output_text", "text": "ok" }] },
            { "type": "function_call", "call_id": "c", "name": "desktop", "arguments": "{}" }] } });
        let mut heard = String::new();
        let reply = read([json!({ "type": "response.output_text.delta", "delta": "ok" }), done], |t| heard = t.into()).unwrap();
        assert_eq!((heard.as_str(), reply["content"].as_str()), ("ok", Some("ok")));
        assert_eq!(reply["tool_calls"][0]["function"]["name"], "desktop");
        assert_eq!(read([json!({ "type": "response.output_text.delta", "delta": "o" })], |_| {}), Err(Failure::Invalid));
        let cut = json!({ "type": "response.incomplete", "response": { "incomplete_details": { "reason": "max_output_tokens" } } });
        assert_eq!(read([cut], |_| {}), Err(Failure::CutOff));
        assert!(needs_whole(400, "stream", false) && !needs_whole(400, "stream", true));
    }
}
