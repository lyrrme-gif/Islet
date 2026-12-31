// engineapi.rs: TALKING TO THE AI PROVIDERS (task 103, step E2).
// Five providers, only TWO "languages" (dialects): OpenRouter, Groq, OpenAI and Gemini (through its OpenAI-compatible address) all speak the OpenAI "chat completions" format; Claude has its own "messages" format. So this file builds a request in the right dialect, sends it, and turns the answer back into ONE shape (Reply) that the rest of the engine uses.
// The key comes from enginekeys.rs (locked on disk) and is only put into the request header. It is never printed, never put into an error text and never sent to the page.
// This file knows nothing about the island or the page: it only turns messages into web calls. Streaming (step E3) is added below the non-streamed call.

// JSON values and the json! macro that builds them in a readable way.
use serde_json::{json, Value};
// A value made the first time it is needed (the web client).
use std::sync::OnceLock;
// Lengths of time (timeouts).
use std::time::Duration;

// How many tokens (word pieces) Claude may answer with at most. Claude's format REQUIRES this number; the OpenAI-style providers need none.
const CLAUDE_MAX_TOKENS: u32 = 2048;

// One tool call the model asked for: an id (so the answer can be matched to it), the tool's name and its arguments as JSON.
#[derive(Clone, Debug, PartialEq)]
pub struct ToolCall {
    // Gemini's signature for this call (see keep_signature).
    pub extra: Value,
    // The id the provider gave this call (made up by us when a provider sends none).
    pub id: String,
    // The tool's name, for example "volume_set".
    pub name: String,
    // The arguments, for example {"percent": 40}.
    pub args: Value,
}

// One message of the conversation, in OUR shape (the dialect builders turn it into each provider's shape).
#[derive(Clone, Debug, PartialEq)]
pub enum Message {
    // The rules for the model ("you are the island's assistant ...").
    System(String),
    // What the user said.
    User(String),
    // What the model said before: some text, and maybe tool calls it made.
    Assistant { text: String, calls: Vec<ToolCall> },
    // The result of one tool call, sent back to the model.
    ToolResult { id: String, text: String },
}

// A tool the model may call: name, a plain description, and its parameters as a JSON schema (so the model fills them in correctly by itself).
#[derive(Clone, Debug)]
pub struct ToolSpec {
    // The tool's name.
    pub name: String,
    // What it does, in a sentence the model understands.
    pub description: String,
    // The parameters as a JSON schema object.
    pub params: Value,
}

// What the model answered: text, and the tool calls it wants (empty = it is just talking).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Reply {
    // The words of the answer.
    pub text: String,
    // The tools it wants to run.
    pub calls: Vec<ToolCall>,
}

// The two request / answer formats.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Dialect {
    // OpenAI chat completions (OpenRouter, Groq, OpenAI, Gemini).
    OpenAi,
    // Anthropic messages (Claude).
    Claude,
}

// One provider: its short name (the same as in enginekeys.rs and the settings), its dialect and the web address we post to.
#[derive(Clone, Copy, Debug)]
pub struct Provider {
    // The short name ("openai").
    pub id: &'static str,
    // Which format it speaks.
    pub dialect: Dialect,
    // The address of its chat endpoint.
    pub url: &'static str,
}

// The five providers.
const PROVIDERS: [Provider; 5] = [
    // OpenRouter: one key, many models from many makers.
    Provider { id: "openrouter", dialect: Dialect::OpenAi, url: "https://openrouter.ai/api/v1/chat/completions" },
    // Groq: very fast open models.
    Provider { id: "groq", dialect: Dialect::OpenAi, url: "https://api.groq.com/openai/v1/chat/completions" },
    // Gemini through Google's OpenAI-compatible address.
    Provider { id: "gemini", dialect: Dialect::OpenAi, url: "https://generativelanguage.googleapis.com/v1beta/openai/chat/completions" },
    // OpenAI itself.
    Provider { id: "openai", dialect: Dialect::OpenAi, url: "https://api.openai.com/v1/chat/completions" },
    // Claude, with its own format.
    Provider { id: "claude", dialect: Dialect::Claude, url: "https://api.anthropic.com/v1/messages" },
];

// Find a provider by its short name (None = we do not know it).
pub fn provider(id: &str) -> Option<Provider> {
    // The first one whose name matches.
    PROVIDERS.iter().copied().find(|p| p.id == id)
}

// ---------------------------------------------------------------------------------------------
// Building the request (our messages -> the provider's JSON)
// ---------------------------------------------------------------------------------------------

// Build the JSON body of a request for any provider. "stream" asks the provider to send the answer in pieces (step E3).
pub fn build_request(p: &Provider, model: &str, messages: &[Message], tools: &[ToolSpec], stream: bool) -> Value {
    // Each dialect has its own builder.
    match p.dialect {
        Dialect::OpenAi => build_openai(model, messages, tools, stream),
        Dialect::Claude => build_claude(model, messages, tools, stream),
    }
}

// Remember what Gemini wants back: "extra_content" (asked directly) or the locked "reasoning_details" (through OpenRouter).
pub fn keep_signature(extra: &mut Value, call: &Value, message: &Value) {
    if !call["extra_content"].is_null() {
        extra["extra_content"] = call["extra_content"].clone();
    }
    let locked: Vec<Value> = message["reasoning_details"].as_array().into_iter().flatten().filter(|d| d["type"] == "reasoning.encrypted").cloned().collect();
    if !locked.is_empty() {
        extra["reasoning_details"] = Value::Array(locked);
    }
}

// Put the signatures back on an answer with calls. Only for Gemini: other providers refuse fields they do not know.
fn give_signature(answer: &mut Value, calls: &[ToolCall], direct: bool) {
    let mut details: Vec<Value> = Vec::new();
    for (i, call) in calls.iter().enumerate() {
        if !call.extra["extra_content"].is_null() {
            answer["tool_calls"][i]["extra_content"] = call.extra["extra_content"].clone();
        }
        details.extend(call.extra["reasoning_details"].as_array().into_iter().flatten().cloned());
    }
    // Gemini asked directly cannot read OpenRouter's "reasoning_details": it needs "extra_content" on the first call.
    if !details.is_empty() && !direct {
        answer["reasoning_details"] = Value::Array(details);
    } else if answer["tool_calls"][0]["extra_content"].is_null() {
        // A call made by another model has none: Google's documented stand-in.
        answer["tool_calls"][0]["extra_content"] = json!({ "google": { "thought_signature": "skip_thought_signature_validator" } });
    }
}

// The OpenAI-style body: a list of {role, content} messages, plus "tools" when there are any.
fn build_openai(model: &str, messages: &[Message], tools: &[ToolSpec], stream: bool) -> Value {
    // Turn every message of ours into the JSON the provider expects.
    let list: Vec<Value> = messages
        .iter()
        .map(|m| match m {
            // The rules.
            Message::System(text) => json!({ "role": "system", "content": text }),
            // The user's words.
            Message::User(text) => json!({ "role": "user", "content": text }),
            // The model's earlier answer, with its tool calls (the arguments travel as TEXT in this dialect).
            Message::Assistant { text, calls } => {
                // Plain answer: no tool calls.
                if calls.is_empty() {
                    json!({ "role": "assistant", "content": text })
                } else {
                    // Each call as {id, type, function: {name, arguments}}.
                    let made: Vec<Value> = calls
                        .iter()
                        .map(|c| json!({ "id": c.id, "type": "function", "function": { "name": c.name, "arguments": c.args.to_string() } }))
                        .collect();
                    // The answer with its calls.
                    let mut answer = json!({ "role": "assistant", "content": text, "tool_calls": made });
                    if model.contains("gemini") {
                        give_signature(&mut answer, calls, !model.contains('/')); // OpenRouter names are "maker/model"
                    }
                    answer
                }
            }
            // A tool's result goes back as its own "tool" message, tied to the call by its id.
            Message::ToolResult { id, text } => json!({ "role": "tool", "tool_call_id": id, "content": text }),
        })
        .collect();
    // The body with the two things every request needs.
    // "max_tokens" caps the answer (a voice assistant needs one short sentence). Without it OpenRouter reserves credit for the model's biggest possible answer and says 402.
    let mut body = json!({ "model": model, "messages": list, "max_tokens": 1024 });
    // Ask for a piece-by-piece answer when wanted.
    if stream {
        body["stream"] = json!(true);
    }
    // Tell the model which tools exist (only when there are some).
    if !tools.is_empty() {
        // Each tool as {type: function, function: {name, description, parameters}}.
        let made: Vec<Value> = tools
            .iter()
            .map(|t| json!({ "type": "function", "function": { "name": t.name, "description": t.description, "parameters": t.params } }))
            .collect();
        body["tools"] = Value::Array(made);
    }
    // Done.
    body
}

// Put the waiting tool results into ONE user message (Claude wants all results of one round together, in one message).
fn flush_results(list: &mut Vec<Value>, results: &mut Vec<Value>) {
    // Nothing waiting: nothing to do.
    if results.is_empty() {
        return;
    }
    // Move the waiting results into a single user message.
    list.push(json!({ "role": "user", "content": std::mem::take(results) }));
}

// The Claude body: the rules go in a top-level "system" text, assistant messages are lists of blocks, tool results are blocks inside a user message.
fn build_claude(model: &str, messages: &[Message], tools: &[ToolSpec], stream: bool) -> Value {
    // All the rules, joined later into one text.
    let mut system: Vec<String> = Vec::new();
    // The finished messages.
    let mut list: Vec<Value> = Vec::new();
    // Tool results waiting to be put together into one message.
    let mut results: Vec<Value> = Vec::new();
    // Go through our messages in order.
    for m in messages {
        // Anything that is not a tool result ends the group of waiting results.
        if !matches!(m, Message::ToolResult { .. }) {
            flush_results(&mut list, &mut results);
        }
        // Turn this message into Claude's shape.
        match m {
            // The rules are collected (Claude has no "system" message inside the list).
            Message::System(text) => system.push(text.clone()),
            // The user's words.
            Message::User(text) => list.push(json!({ "role": "user", "content": text })),
            // The model's earlier answer: a text block (when there is text) and one tool_use block per call.
            Message::Assistant { text, calls } => {
                // The blocks of this message.
                let mut blocks: Vec<Value> = Vec::new();
                // Claude refuses empty text blocks, so only add it when there is some.
                if !text.is_empty() {
                    blocks.push(json!({ "type": "text", "text": text }));
                }
                // One block per tool call (the arguments stay JSON here).
                for c in calls {
                    blocks.push(json!({ "type": "tool_use", "id": c.id, "name": c.name, "input": c.args }));
                }
                // A message with no blocks at all would be refused: leave it out.
                if !blocks.is_empty() {
                    list.push(json!({ "role": "assistant", "content": blocks }));
                }
            }
            // A tool's result waits until the whole group is here.
            Message::ToolResult { id, text } => results.push(json!({ "type": "tool_result", "tool_use_id": id, "content": text })),
        }
    }
    // The last group of results.
    flush_results(&mut list, &mut results);
    // The body with what every request needs (Claude insists on max_tokens).
    let mut body = json!({ "model": model, "max_tokens": CLAUDE_MAX_TOKENS, "messages": list });
    // The rules, when there are any.
    if !system.is_empty() {
        body["system"] = json!(system.join("\n\n"));
    }
    // Ask for a piece-by-piece answer when wanted.
    if stream {
        body["stream"] = json!(true);
    }
    // The tools, in Claude's shape ("input_schema" instead of "parameters").
    if !tools.is_empty() {
        let made: Vec<Value> = tools.iter().map(|t| json!({ "name": t.name, "description": t.description, "input_schema": t.params })).collect();
        body["tools"] = Value::Array(made);
    }
    // Done.
    body
}

// ---------------------------------------------------------------------------------------------
// Reading the answer (the provider's JSON -> our Reply)
// ---------------------------------------------------------------------------------------------

// The error message inside an answer, if there is one (both dialects put it in "error": {"message": ...}; a few put plain text there).
fn error_message(body: &Value) -> Option<String> {
    // Is there an "error" at all?
    let error = body.get("error")?;
    // Its "message" when it has one, else the error itself when that is plain text.
    error.get("message").and_then(Value::as_str).or_else(|| error.as_str()).map(str::to_string)
}

// Turn the "arguments" of a tool call into JSON. OpenAI-style sends them as TEXT, Claude as JSON; broken or empty text becomes an empty object.
pub fn parse_args(raw: &Value) -> Value {
    // Already JSON (an object): keep it.
    if raw.is_object() {
        return raw.clone();
    }
    // Text: try to read it as JSON.
    match raw.as_str() {
        // Empty text means "no arguments".
        Some(text) if text.trim().is_empty() => json!({}),
        // Real text: parse it, or fall back to an empty object.
        Some(text) => serde_json::from_str(text).unwrap_or_else(|_| json!({})),
        // Anything else: no arguments.
        None => json!({}),
    }
}

// Read a NON-streamed answer of a provider.
pub fn parse_reply(p: &Provider, body: &Value) -> Result<Reply, String> {
    // An error answer: hand its message on.
    if let Some(message) = error_message(body) {
        return Err(message);
    }
    // Each dialect keeps the text and the calls in a different place.
    match p.dialect {
        Dialect::OpenAi => {
            // The first choice's message.
            let message = body.pointer("/choices/0/message").ok_or_else(|| "The answer had no message.".to_string())?;
            // The words (may be null when the model only calls tools).
            let text = message["content"].as_str().unwrap_or("").to_string();
            // The tool calls, when there are any.
            let mut calls = Vec::new();
            if let Some(list) = message["tool_calls"].as_array() {
                for (i, c) in list.iter().enumerate() {
                    // The id (some providers send none: make one up from the position).
                    let id = c["id"].as_str().filter(|s| !s.is_empty()).map(str::to_string).unwrap_or_else(|| format!("call_{i}"));
                    // The name and the arguments.
                    let name = c["function"]["name"].as_str().unwrap_or("").to_string();
                    let args = parse_args(&c["function"]["arguments"]);
                    // Keep it (a call without a name is useless).
                    if !name.is_empty() {
                        // Gemini's hidden signature must go back with the call, or the next request is refused.
                        let mut extra = json!({});
                        keep_signature(&mut extra, c, message);
                        calls.push(ToolCall { id, name, args, extra });
                    }
                }
            }
            // Done.
            Ok(Reply { text, calls })
        }
        Dialect::Claude => {
            // The answer is a list of blocks.
            let blocks = body["content"].as_array().ok_or_else(|| "The answer had no content.".to_string())?;
            // Collect the text and the tool calls.
            let mut text = String::new();
            let mut calls = Vec::new();
            for (i, b) in blocks.iter().enumerate() {
                match b["type"].as_str() {
                    // A piece of text.
                    Some("text") => text.push_str(b["text"].as_str().unwrap_or("")),
                    // A tool call.
                    Some("tool_use") => {
                        let id = b["id"].as_str().filter(|s| !s.is_empty()).map(str::to_string).unwrap_or_else(|| format!("call_{i}"));
                        let name = b["name"].as_str().unwrap_or("").to_string();
                        if !name.is_empty() {
                            calls.push(ToolCall { id, name, args: parse_args(&b["input"]), extra: Value::Null });
                        }
                    }
                    // Other block kinds (thinking ...) are ignored.
                    _ => {}
                }
            }
            // Done.
            Ok(Reply { text, calls })
        }
    }
}

// ---------------------------------------------------------------------------------------------
// The web call
// ---------------------------------------------------------------------------------------------

// The one web client for all provider calls (made the first time it is needed). Waits at most 10 s to connect and 60 s for the next piece of an answer; no limit on the whole answer, so a long streamed answer is not cut off.
pub(crate) fn agent() -> &'static ureq::Agent {
    // The shared client.
    static AGENT: OnceLock<ureq::Agent> = OnceLock::new();
    // Make it once.
    AGENT.get_or_init(|| {
        ureq::AgentBuilder::new()
            .timeout_connect(Duration::from_secs(10))
            .timeout_read(Duration::from_secs(60))
            .timeout_write(Duration::from_secs(20))
            .user_agent("Islet")
            .build()
    })
}

// A short, safe text for an error answer: the provider's own message when there is one, else the first 200 characters. It never contains the key (we never put the key in anything we print).
pub(crate) fn short_error(text: &str) -> String {
    // Try the JSON way first.
    if let Ok(value) = serde_json::from_str::<Value>(text) {
        if let Some(message) = error_message(&value) {
            return message;
        }
    }
    // Else the first part of the raw text.
    text.chars().take(200).collect()
}

// Send one request to a provider and give back the web answer (or a short error text).
pub fn post_json(p: &Provider, key: &str, body: &Value) -> Result<ureq::Response, String> {
    // Start the request with the address and the content type.
    let mut request = agent().post(p.url).set("Content-Type", "application/json");
    // The key goes into the header its dialect wants.
    request = match p.dialect {
        // OpenAI-style: "Authorization: Bearer <key>". OpenRouter also likes to know the app's name.
        Dialect::OpenAi => {
            let with_key = request.set("Authorization", &format!("Bearer {key}"));
            if p.id == "openrouter" { with_key.set("X-Title", "Islet") } else { with_key }
        }
        // Claude: its own key header and the format version.
        Dialect::Claude => request.set("x-api-key", key).set("anthropic-version", "2023-06-01"),
    };
    // Send the body as text (ureq's json feature is not switched on in this project).
    match request.send_string(&body.to_string()) {
        // Worked.
        Ok(response) => Ok(response),
        // The provider answered with an error code: read its message.
        Err(ureq::Error::Status(code, response)) => {
            let text = response.into_string().unwrap_or_default();
            Err(format!("{} said HTTP {}: {}", p.id, code, short_error(&text)))
        }
        // No answer at all (no internet, timeout).
        Err(ureq::Error::Transport(t)) => Err(format!("Could not reach {}: {}", p.id, t)),
    }
}

// Try the saved keys of a provider one after the other. The next one is tried only when the problem is the key's own: out of tokens or credit, or refused.
pub fn try_keys<T>(keys: &[String], mut send: impl FnMut(&str) -> Result<T, String>) -> Result<T, String> {
    let mut last = "No key saved.".to_string();
    for key in keys {
        match send(key) {
            Ok(done) => return Ok(done),
            Err(message) => {
                // Another key cannot help (no internet, wrong model name ...): stop here.
                if !["HTTP 429", "HTTP 402", "HTTP 401", "HTTP 403"].iter().any(|sign| message.contains(sign)) {
                    return Err(message);
                }
                last = message;
            }
        }
    }
    Err(last)
}

// Ask a provider once and wait for the WHOLE answer (not streamed). Used by the Test button; the streamed version (step E3) is used for real chats.
pub fn complete(provider_id: &str, model: &str, messages: &[Message], tools: &[ToolSpec]) -> Result<Reply, String> {
    // The provider.
    let p = provider(provider_id).ok_or_else(|| "Unknown provider.".to_string())?;
    // The model name must not be empty.
    let model = model.trim();
    if model.is_empty() {
        return Err("No model name. Set one in Settings > Engine.".to_string());
    }
    // The key (locked on disk, unlocked only here).
    let key = crate::enginekeys::get_key(p.id).ok_or_else(|| format!("No key for {}. Add it in Settings > Engine.", p.id))?;
    // Build, send, read.
    let body = build_request(&p, model, messages, tools, false);
    let response = post_json(&p, &key, &body)?;
    let text = response.into_string().map_err(|e| e.to_string())?;
    let value: Value = serde_json::from_str(&text).map_err(|_| "The answer was not JSON.".to_string())?;
    // Turn it into our Reply.
    parse_reply(&p, &value)
}

// The Test button of Settings > Engine: asks the chosen provider and model for one tiny answer. Returns that answer, or the error text. Runs on a helper thread so the island never waits.
#[tauri::command]
pub async fn engine_test(provider: String, model: String) -> Result<String, String> {
    // Run the blocking web call on a thread meant for waiting.
    tauri::async_runtime::spawn_blocking(move || -> Result<String, String> {
        // A tiny conversation.
        let messages = vec![Message::System("You are a connection test. Answer with one short word.".to_string()), Message::User("Say: ready".to_string())];
        // Ask.
        let reply = complete(&provider, &model, &messages, &[])?;
        // The answer, cut to a short line for the settings window.
        let line: String = reply.text.trim().chars().take(80).collect();
        // An empty answer still means the connection works.
        Ok(if line.is_empty() { "Works (the model answered with nothing)".to_string() } else { line })
    })
    .await
    .map_err(|e| e.to_string())?
}

// ---------------------------------------------------------------------------------------------
// The list of models a key can use (Settings > Engine, like Lyra's list_models)
// ---------------------------------------------------------------------------------------------

// The address of the "models" list of a provider (same server as the chat address).
fn models_url(p: &Provider) -> String {
    // OpenAI-style providers: ".../chat/completions" becomes ".../models". Claude: ".../messages" becomes ".../models".
    p.url.replace("/chat/completions", "/models").replace("/messages", "/models")
}

// Pick the model names out of a provider's list answer. Gemini writes "models/gemini-x": the "models/" part is cut off. Sorted, no doubles.
fn parse_models(body: &Value) -> Vec<String> {
    // The list sits in "data" (OpenAI-style, Claude) or "models" (Google's own style).
    let items = body.get("data").or_else(|| body.get("models")).and_then(|v| v.as_array()).cloned().unwrap_or_default();
    // Take the id (or the name) of every entry.
    let mut names: Vec<String> = items
        .iter()
        .filter_map(|m| m.get("id").or_else(|| m.get("name")).and_then(|v| v.as_str()))
        .map(|s| s.trim_start_matches("models/").to_string())
        .collect();
    // Sorted and without doubles.
    names.sort();
    names.dedup();
    names
}

// The models the stored key can use, for the suggestion list of the model boxes. Runs on a helper thread so the island never waits.
#[tauri::command]
pub async fn engine_models(provider: String) -> Result<Vec<String>, String> {
    tauri::async_runtime::spawn_blocking(move || -> Result<Vec<String>, String> {
        // The provider and its key.
        let p = self::provider(&provider).ok_or_else(|| "Unknown provider.".to_string())?;
        let key = crate::enginekeys::get_key(p.id).ok_or_else(|| format!("No key for {}.", p.id))?;
        // A plain GET with the key in the header its dialect wants.
        let mut request = agent().get(&models_url(&p));
        request = match p.dialect {
            Dialect::OpenAi => request.set("Authorization", &format!("Bearer {key}")),
            Dialect::Claude => request.set("x-api-key", &key).set("anthropic-version", "2023-06-01"),
        };
        // Send and read the answer.
        match request.call() {
            Ok(response) => {
                let text = response.into_string().map_err(|e| e.to_string())?;
                let value: Value = serde_json::from_str(&text).map_err(|_| "The answer was not JSON.".to_string())?;
                Ok(parse_models(&value))
            }
            Err(ureq::Error::Status(code, response)) => Err(format!("{} said HTTP {}: {}", p.id, code, short_error(&response.into_string().unwrap_or_default()))),
            Err(ureq::Error::Transport(t)) => Err(format!("Could not reach {}: {}", p.id, t)),
        }
    })
    .await
    .map_err(|e| e.to_string())?
}
#[cfg(test)]
mod tests {
    // Use everything above.
    use super::*;

    // A key that is out of tokens hands over to the next one; other errors do not.
    #[test]
    fn gemini_gets_its_signature_back() {
        let mut extra = json!({});
        keep_signature(&mut extra, &json!({ "extra_content": { "google": { "thought_signature": "abc" } } }), &json!({}));
        let talk = [Message::Assistant { text: String::new(), calls: vec![ToolCall { id: "c".into(), name: "n".into(), args: json!({}), extra }] }];
        let call = |model: &str| build_openai(model, &talk, &[], false)["messages"][0]["tool_calls"][0].clone();
        assert_eq!(call("google/gemini-3")["extra_content"]["google"]["thought_signature"], "abc");
        assert!(call("llama")["extra_content"].is_null());
        // A signature kept through OpenRouter, sent to Gemini directly: the stand-in goes with it.
        let locked = json!({ "reasoning_details": [{ "type": "reasoning.encrypted", "data": "x" }] });
        let talk = [Message::Assistant { text: String::new(), calls: vec![ToolCall { id: "c".into(), name: "n".into(), args: json!({}), extra: locked }] }];
        let sent = build_openai("gemini-3", &talk, &[], false);
        assert_eq!(sent["messages"][0]["tool_calls"][0]["extra_content"]["google"]["thought_signature"], "skip_thought_signature_validator");
    }

    #[test]
    fn next_key_on_limit() {
        let keys = vec!["a".to_string(), "b".to_string()];
        let answer = try_keys(&keys, |key| if key == "a" { Err("x said HTTP 429: limit".to_string()) } else { Ok(key.to_string()) });
        assert_eq!(answer.unwrap(), "b");
        let mut tries = 0;
        assert!(try_keys::<()>(&keys, |_| { tries += 1; Err("x said HTTP 404: no model".to_string()) }).is_err());
        assert_eq!(tries, 1);
    }

    // A small conversation with a tool call and its result, used by several tests.
    fn chat() -> Vec<Message> {
        vec![
            Message::System("rules".to_string()),
            Message::User("set volume to 40".to_string()),
            Message::Assistant { text: String::new(), calls: vec![ToolCall { id: "c1".to_string(), name: "volume_set".to_string(), args: json!({ "percent": 40 }), extra: Value::Null }] },
            Message::ToolResult { id: "c1".to_string(), text: "ok".to_string() },
        ]
    }

    // One tool for the tests.
    fn tool() -> ToolSpec {
        ToolSpec { name: "volume_set".to_string(), description: "Set the volume".to_string(), params: json!({ "type": "object", "properties": { "percent": { "type": "number" } }, "required": ["percent"] }) }
    }

    // The provider names here match the ones the key store accepts, so a key can always be found.
    #[test]
    fn providers_match_key_store() {
        // Every provider of this file is known to the key store, and the other way round.
        let ours: Vec<&str> = PROVIDERS.iter().map(|p| p.id).collect();
        assert_eq!(ours, crate::enginekeys::PROVIDERS.iter().copied().filter(|p| *p != "tmdb").collect::<Vec<_>>()); // tmdb is a film database, not a model provider
    }

    // The OpenAI-style body has system / user / assistant (with tool_calls, arguments as text) / tool messages and the tool list.
    #[test]
    fn openai_request_shape() {
        let p = provider("openai").unwrap();
        let body = build_request(&p, "m", &chat(), &[tool()], true);
        assert_eq!(body["model"], "m");
        assert_eq!(body["stream"], true);
        assert_eq!(body["messages"][0]["role"], "system");
        assert_eq!(body["messages"][2]["tool_calls"][0]["function"]["arguments"], "{\"percent\":40}");
        assert_eq!(body["messages"][3]["role"], "tool");
        assert_eq!(body["messages"][3]["tool_call_id"], "c1");
        assert_eq!(body["tools"][0]["function"]["name"], "volume_set");
    }

    // The Claude body has the rules on top, tool_use blocks, ONE user message with the tool_result, and max_tokens.
    #[test]
    fn claude_request_shape() {
        let p = provider("claude").unwrap();
        let body = build_request(&p, "m", &chat(), &[tool()], false);
        assert_eq!(body["system"], "rules");
        assert_eq!(body["max_tokens"], CLAUDE_MAX_TOKENS);
        // system is not in the list: user, assistant, user(tool_result).
        assert_eq!(body["messages"].as_array().unwrap().len(), 3);
        assert_eq!(body["messages"][1]["content"][0]["type"], "tool_use");
        assert_eq!(body["messages"][1]["content"][0]["input"]["percent"], 40);
        assert_eq!(body["messages"][2]["content"][0]["type"], "tool_result");
        assert_eq!(body["tools"][0]["input_schema"]["type"], "object");
        // Not streaming: no "stream" key.
        assert!(body.get("stream").is_none());
    }

    // Two tool results in a row end up in the SAME Claude user message.
    #[test]
    fn claude_groups_results() {
        let p = provider("claude").unwrap();
        let messages = vec![Message::User("go".to_string()), Message::ToolResult { id: "a".to_string(), text: "1".to_string() }, Message::ToolResult { id: "b".to_string(), text: "2".to_string() }];
        let body = build_request(&p, "m", &messages, &[], false);
        assert_eq!(body["messages"].as_array().unwrap().len(), 2);
        assert_eq!(body["messages"][1]["content"].as_array().unwrap().len(), 2);
    }

    // An OpenAI-style answer with text and a tool call is read correctly; a missing call id gets a made-up one.
    #[test]
    fn parses_openai_reply() {
        let p = provider("groq").unwrap();
        let body = json!({ "choices": [{ "message": { "content": "Hi", "tool_calls": [{ "id": "", "type": "function", "function": { "name": "volume_set", "arguments": "{\"percent\": 40}" } }] } }] });
        let reply = parse_reply(&p, &body).unwrap();
        assert_eq!(reply.text, "Hi");
        assert_eq!(reply.calls[0].id, "call_0");
        assert_eq!(reply.calls[0].args["percent"], 40);
    }

    // A Claude answer with a text block and a tool_use block is read correctly.
    #[test]
    fn parses_claude_reply() {
        let p = provider("claude").unwrap();
        let body = json!({ "content": [{ "type": "text", "text": "Sure" }, { "type": "tool_use", "id": "t1", "name": "play", "input": {} }] });
        let reply = parse_reply(&p, &body).unwrap();
        assert_eq!(reply.text, "Sure");
        assert_eq!(reply.calls[0].name, "play");
    }

    // Error answers of both dialects give the provider's message; broken tool arguments become an empty object.
    #[test]
    fn errors_and_bad_args() {
        let p = provider("openai").unwrap();
        assert_eq!(parse_reply(&p, &json!({ "error": { "message": "bad key" } })).unwrap_err(), "bad key");
        let c = provider("claude").unwrap();
        assert_eq!(parse_reply(&c, &json!({ "type": "error", "error": { "message": "overloaded" } })).unwrap_err(), "overloaded");
        assert_eq!(parse_args(&json!("{not json")), json!({}));
        assert_eq!(parse_args(&json!("")), json!({}));
    }

    // The models address is the chat address with "/models" at the end.
    #[test]
    fn models_address() {
        assert_eq!(models_url(&provider("groq").unwrap()), "https://api.groq.com/openai/v1/models");
        assert_eq!(models_url(&provider("claude").unwrap()), "https://api.anthropic.com/v1/models");
    }

    // The names come out sorted, Gemini's "models/" prefix is cut off.
    #[test]
    fn model_names_are_read() {
        let body = json!({ "data": [{ "id": "models/gemini-b" }, { "id": "models/gemini-a" }] });
        assert_eq!(parse_models(&body), vec!["gemini-a".to_string(), "gemini-b".to_string()]);
    }
}
