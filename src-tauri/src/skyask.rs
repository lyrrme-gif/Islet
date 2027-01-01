// Ask the model for its next step, with pictures. Uses the keys saved in Settings > Engine.
// Only OpenAI-style providers for now (OpenRouter, Gemini, OpenAI, Groq); Claude has another format.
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

// Ask once. The next saved key is tried when one is out.
pub fn ask(provider_id: &str, model: &str, messages: &[Value], tool: &Value) -> Result<Value, String> {
    let p = provider(provider_id).ok_or("Unknown provider.")?;
    if !matches!(p.dialect, Dialect::OpenAi) {
        return Err("Screen tasks do not work with this provider yet.".to_string());
    }
    if model.trim().is_empty() {
        return Err("No model name. Set one in Settings > Engine.".to_string());
    }
    let request = body(model.trim(), messages, tool);
    let keys = crate::enginekeys::get_keys(p.id); // unlocked only here
    let response = try_keys(&keys, |key| post_json(&p, key, &request))?;
    message_in(&response.into_string().map_err(|e| e.to_string())?)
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

    #[test]
    fn reads_the_message() {
        assert_eq!(message_in(r#"{"choices":[{"message":{"content":"ok"}}]}"#).unwrap()["content"], "ok");
        assert!(message_in("{}").is_err());
        assert!(message_in("nope").is_err());
    }
}
