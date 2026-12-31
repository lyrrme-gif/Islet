// The remaining small parts of app/chat-completions.js (MIT): the request, the correction,
// the failure sentences and a hint for models that write steps as text. The loop itself is in
// skyagent.rs and skyloop.rs. Not used by the engine yet.

use crate::skycerts::untrusted; // was it the certificate?
use crate::skyplan::{validate, MAX_STEPS}; // checks a plan
use serde_json::{json, Value}; // messages are JSON

/// Did the model write the steps as text? Only to add a hint. It is never carried out.
pub fn desktop_as_text(content: &str) -> bool {
    let text = content.trim();
    if !text.starts_with('{') && !text.starts_with("<tool_call>") {
        return false;
    }
    let mut body = text.strip_prefix("<tool_call>").unwrap_or(text).to_string();
    // Some gateways leave a closing tag and one extra brace after the JSON.
    if let Some(head) = body.strip_suffix("</tool_call>").map(str::trim_end) {
        let head = head.strip_suffix("}}").or_else(|| head.strip_suffix('}'));
        if let Some(head) = head {
            body = format!("{head}}}");
        }
    }
    let Ok(Value::Object(mut plan)) = serde_json::from_str::<Value>(&body) else { return false };
    plan.len() == 1 && plan.get_mut("steps").is_some_and(|steps| validate(steps).is_ok())
}

/// The sentence shown when a model's answer is only steps written as text.
pub const AS_TEXT_HINT: &str = "These steps came back as text and didn't run. Choose a model that supports native tool calls.";

/// What went wrong while sending. `error` is the technical text; it is only read, never shown,
/// because it can quote the key.
pub fn request_failure(error: &str, provider: &str) -> String {
    let lower = error.to_lowercase();
    let has = |words: &[&str]| words.iter().any(|w| lower.contains(w));
    let text = if untrusted(error) {
        "Could not verify the {provider} server certificate. Check your device clock or contact your network administrator."
    } else if has(&["dns", "failed to lookup", "no such host"]) {
        "Could not resolve {provider}. Check your network and DNS."
    } else if has(&["refused"]) {
        "The {provider} connection was refused. Check your network or proxy settings."
    } else if has(&["unreachable", "connect timed out", "connection timed out"]) {
        "Could not reach {provider}. Check your network or proxy settings."
    } else if has(&["timed out"]) {
        "{provider} timed out. Try again."
    } else if has(&["unexpected eof", "ended early"]) {
        "The response from {provider} ended early. Check your connection."
    } else {
        "{provider} request failed. Check your network and API key."
    };
    text.replace("{provider}", provider)
}

/// The request body. `tool` has name, description and parameters. `options` are a service's extras.
pub fn payload(model: &str, messages: &[Value], dialogue: bool, tool: &Value, stream: bool, options: &Value) -> Value {
    let mut body = json!({ "model": model, "messages": messages });
    if stream {
        body["stream"] = json!(true);
    }
    if !dialogue {
        body["tools"] = json!([{ "type": "function", "function": { "name": tool["name"], "description": tool["description"], "parameters": tool["parameters"] } }]);
    }
    if let Some(extra) = options.as_object() {
        for (key, value) in extra {
            body[key.as_str()] = value.clone();
        }
    }
    body
}

/// What the model is told after a reply that could not be used. Nothing ran.
pub fn correction(message: &str, hint: Option<&str>, one_step: bool) -> String {
    let size = if one_step { "one step".to_string() } else { format!("1 to {MAX_STEPS} steps") };
    let reason = hint.map_or(String::new(), |hint| format!(" {}. {hint}", message.strip_suffix('.').unwrap_or(message)));
    format!("Nothing ran in your last call.{reason} Do not repeat earlier actions. Send a steps array with {size} in the next desktop call, or answer in text if no action is needed.")
}

#[cfg(test)]
mod tests {
    use super::*; // the code above

    #[test]
    fn notices_steps_written_as_text() {
        let plan = r#"{"steps":[{"action":"type","text":"hi"}]}"#;
        assert!(desktop_as_text(plan));
        assert!(desktop_as_text(&format!("<tool_call>{plan}}}\n</tool_call>")));
        assert!(!desktop_as_text("I typed hi"));
        assert!(!desktop_as_text(r#"{"steps":[],"more":1}"#));
    }

    #[test]
    fn never_shows_the_technical_text() {
        let shown = request_failure("Bad header: Bearer secret", "X");
        assert_eq!(shown, "X request failed. Check your network and API key.");
        assert!(request_failure("invalid peer certificate: Expired", "X").contains("certificate"));
        assert!(request_failure("dns error", "X").starts_with("Could not resolve X"));
    }

    #[test]
    fn builds_the_request() {
        let body = payload("m", &[], false, &json!({ "name": "desktop" }), true, &json!({ "reasoning_effort": "low" }));
        assert_eq!(body["tools"][0]["function"]["name"], "desktop");
        assert_eq!((body["stream"].as_bool(), body["reasoning_effort"].as_str()), (Some(true), Some("low")));
        assert!(correction("Bad.", Some("Fix it."), true).contains("Bad. Fix it. Do not repeat"));
    }
}
