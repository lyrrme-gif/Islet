// Ask the model for its next step, with pictures. Uses the keys saved in Settings > Engine.
// OpenRouter, Gemini, OpenAI and Groq share one format; Claude has another, translated below.
#![allow(dead_code)] // the engine does not use it yet

use crate::engineapi::{post_json, provider, try_keys, Dialect}; // the providers and their keys
use serde_json::{json, Value}; // the messages are already in the right shape

// The request body: the loop's messages as they are, plus the one screen tool.
pub fn body(model: &str, messages: &[Value], tool: &Value) -> Value {
    if tool.is_null() {
        return json!({ "model": model, "messages": messages, "max_tokens": 2000 }); // plain talk: no tool offered
    }
    let mut function = tool.clone(); // name, description, parameters
    if let Some(map) = function.as_object_mut() {
        map.remove("type"); // this format puts "type" outside
    }
    // Without "max_tokens" OpenRouter reserves credit for the model's biggest answer and says 402.
    json!({ "model": model, "messages": messages, "max_tokens": 2000, "tools": [{ "type": "function", "function": function }] })
}

// The model's message out of the answer.
pub fn message_in(answer: &str) -> Result<Value, String> {
    let value: Value = serde_json::from_str(answer).map_err(|_| "The answer was not JSON.".to_string())?;
    let message = &value["choices"][0]["message"]; // the first choice
    if message.is_object() {
        Ok(message.clone())
    } else {
        Err("The model gave no answer.".to_string())
    }
}

// Claude speaks another format, so the loop's messages are translated on the way out.
pub fn claude_body(model: &str, messages: &[Value], tool: &Value) -> Value {
    let mut system = String::new(); // Claude wants the rules outside the list
    let mut list: Vec<Value> = Vec::new(); // the talk, in Claude's shape
    for message in messages {
        let role = message["role"].as_str().unwrap_or("assistant"); // the model's own replies carry it too
        if role == "system" {
            system.push_str(message["content"].as_str().unwrap_or(""));
            continue;
        }
        let mut blocks = Vec::new(); // the pieces of this message
        if role == "tool" {
            // A tool's answer is a block in the person's turn.
            blocks.push(json!({ "type": "tool_result", "tool_use_id": message["tool_call_id"], "content": message["content"] }));
        } else if let Some(text) = message["content"].as_str() {
            if !text.is_empty() {
                blocks.push(json!({ "type": "text", "text": text })); // plain words
            }
        } else {
            for part in message["content"].as_array().into_iter().flatten() {
                // A picture comes as "data:image/png;base64,....": Claude wants the two halves apart.
                let address = part["image_url"]["url"].as_str().and_then(|url| url.strip_prefix("data:"));
                match address.and_then(|rest| rest.split_once(";base64,")) {
                    Some((kind, data)) => blocks.push(json!({ "type": "image", "source": { "type": "base64", "media_type": kind, "data": data } })),
                    None => blocks.push(part.clone()), // a text part has the same shape
                }
            }
        }
        // The model's earlier steps.
        for call in message["tool_calls"].as_array().into_iter().flatten() {
            let input = crate::engineapi::parse_args(&call["function"]["arguments"]); // text to object
            blocks.push(json!({ "type": "tool_use", "id": call["id"], "name": call["function"]["name"], "input": input }));
        }
        if blocks.is_empty() {
            continue; // Claude refuses an empty message
        }
        let role = if role == "assistant" { "assistant" } else { "user" };
        // Two turns of the same side become one, so results stay right before the next picture.
        match list.last_mut() {
            Some(last) if last["role"] == role => {
                if let Some(old) = last["content"].as_array_mut() {
                    old.extend(blocks);
                }
            }
            _ => list.push(json!({ "role": role, "content": blocks })),
        }
    }
    let mut body = json!({ "model": model, "max_tokens": 2000, "system": system, "messages": list });
    if !tool.is_null() {
        body["tools"] = json!([{ "name": tool["name"], "description": tool["description"], "input_schema": tool["parameters"] }]);
    }
    body
}

// Claude's answer, put back into the shape the loop reads.
pub fn claude_message_in(answer: &str) -> Result<Value, String> {
    let value: Value = serde_json::from_str(answer).map_err(|_| "The answer was not JSON.".to_string())?;
    let blocks = value["content"].as_array().ok_or("The model gave no answer.")?;
    let text: String = blocks.iter().filter_map(|b| b["text"].as_str()).collect(); // all the words
    let calls: Vec<Value> = blocks
        .iter()
        .filter(|b| b["type"] == "tool_use")
        .map(|b| json!({ "id": b["id"], "type": "function", "function": { "name": b["name"], "arguments": b["input"].to_string() } }))
        .collect();
    let mut message = json!({ "role": "assistant", "content": text });
    if !calls.is_empty() {
        message["tool_calls"] = Value::Array(calls); // only when there are steps
    }
    Ok(message)
}

// Ask once. The next saved key is tried when one is out.
pub fn ask(provider_id: &str, model: &str, messages: &[Value], tool: &Value) -> Result<Value, String> {
    let p = provider(provider_id).ok_or("Unknown provider.")?;
    if model.trim().is_empty() {
        return Err("No model name. Set one in Settings > Engine.".to_string());
    }
    let claude = matches!(p.dialect, Dialect::Claude); // which format
    let request = if claude { claude_body(model.trim(), messages, tool) } else { body(model.trim(), messages, tool) };
    let keys = crate::enginekeys::get_keys(p.id); // unlocked only here
    let response = try_keys(&keys, |key| post_json(&p, key, &request))?;
    let answer = response.into_string().map_err(|e| e.to_string())?;
    if claude { claude_message_in(&answer) } else { message_in(&answer) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_tool_is_wrapped() {
        let sent = body("m", &[json!({ "role": "user", "content": "hi" })], &crate::skyplan::model_tool(false, ""));
        assert_eq!(sent["tools"][0]["type"], "function");
        assert_eq!(sent["tools"][0]["function"]["name"], "desktop");
        assert!(sent["tools"][0]["function"]["type"].is_null());
        assert_eq!(sent["messages"][0]["content"], "hi");
        assert_eq!(sent["max_tokens"], 2000); // never the model's biggest
    }

    #[test]
    fn plain_talk_offers_no_tool() {
        let sent = body("m", &[], &Value::Null); // nothing to offer
        assert!(sent.get("tools").is_none()); // so the model can only answer in words
    }

    // Rules go on top, pictures and steps change shape, and a result joins the next picture.
    #[test]
    fn claude_shape_both_ways() {
        let picture = json!({ "type": "image_url", "image_url": { "url": "data:image/png;base64,AAAA" } });
        let reply = claude_message_in(r#"{"content":[{"type":"tool_use","id":"t1","name":"desktop","input":{"steps":[]}}]}"#).unwrap();
        assert_eq!(reply["tool_calls"][0]["function"]["arguments"], "{\"steps\":[]}");
        let talk = [json!({ "role": "system", "content": "rules" }), json!({ "role": "user", "content": "open it" }), reply, json!({ "role": "tool", "tool_call_id": "t1", "content": "Executed" }), json!({ "role": "user", "content": [picture] })];
        let sent = claude_body("m", &talk, &crate::skyplan::model_tool(false, ""));
        assert_eq!(sent["system"], "rules");
        assert_eq!(sent["messages"].as_array().unwrap().len(), 3); // user, assistant, user
        assert_eq!(sent["messages"][1]["content"][0]["type"], "tool_use");
        assert_eq!(sent["messages"][2]["content"][0]["type"], "tool_result");
        assert_eq!(sent["messages"][2]["content"][1]["source"]["data"], "AAAA");
        assert_eq!(sent["tools"][0]["input_schema"]["type"], "object");
        assert!(claude_message_in("{}").is_err());
    }

    #[test]
    fn reads_the_message() {
        assert_eq!(message_in(r#"{"choices":[{"message":{"content":"ok"}}]}"#).unwrap()["content"], "ok");
        assert!(message_in("{}").is_err());
        assert!(message_in("nope").is_err());
    }
}
