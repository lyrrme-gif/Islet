// enginestream.rs: READING AN ANSWER THAT ARRIVES IN PIECES (task 103, step E3).
// With "stream": true a provider does not wait until the whole answer is ready: it sends small lines as the words are made ("server-sent events"). Each useful line starts with "data:" and holds a bit of JSON. We read them one by one, hand every new piece of text to the island at once, and in the end give back the same Reply as the non-streamed call.
// Two formats again: OpenAI-style (OpenRouter, Groq, OpenAI, Gemini) and Claude. StreamParser is PURE (it only turns lines into pieces), so it is tested here with canned streams and no network.

// JSON values.
use serde_json::Value;
// Reading a web answer line by line, and the cancel flag shared with other threads.
use std::io::{BufRead, BufReader};
use std::sync::atomic::{AtomicBool, Ordering};
// The shared types and helpers of the non-streamed call.
use crate::engineapi::{build_request, parse_args, post_json, provider, Dialect, Message, Reply, ToolCall, ToolSpec};

// A tool call that is still being received: its arguments arrive as pieces of TEXT and are only valid JSON at the very end.
#[derive(Default, Clone, Debug)]
struct PartialCall {
    // The call's id ("" until the provider sends it).
    id: String,
    // The tool's name.
    name: String,
    // The arguments received so far, as text.
    args: String,
    extra: Value, // Gemini's signature
}

// Turns the lines of one streamed answer into text pieces and, at the end, a Reply.
pub struct StreamParser {
    // Which format the lines are in.
    dialect: Dialect,
    // All the text so far.
    text: String,
    // The tool calls so far.
    calls: Vec<PartialCall>,
    // The locked thoughts that came with them.
    thought: Value,
    // Claude numbers its blocks; this remembers which call belongs to which block number: (block number, position in "calls").
    blocks: Vec<(u64, usize)>,
    // True once the provider said "that was all".
    done: bool,
    // An error the provider sent inside the stream.
    error: Option<String>,
}

impl StreamParser {
    // A fresh parser for one answer.
    pub fn new(dialect: Dialect) -> Self {
        // Everything empty.
        StreamParser { dialect, text: String::new(), calls: Vec::new(), thought: Value::Null, blocks: Vec::new(), done: false, error: None }
    }

    // Feed ONE line. Returns the new piece of text when the line carried some (so the caller can show it at once).
    pub fn feed_line(&mut self, line: &str) -> Option<String> {
        // Remove the line end characters and spaces around.
        let line = line.trim();
        // Empty lines separate events; "event:" lines only name the event (the JSON has its own type); lines starting with ":" are comments (OpenRouter sends "processing" ones).
        if line.is_empty() || line.starts_with("event:") || line.starts_with(':') {
            return None;
        }
        // A "data:" line: take what follows. A bare JSON line (some providers send errors that way) is read the same way.
        let payload = match line.strip_prefix("data:") {
            Some(rest) => rest.trim(),
            None if line.starts_with('{') => line,
            None => return None,
        };
        // OpenAI-style ends with this word.
        if payload == "[DONE]" {
            self.done = true;
            return None;
        }
        // The JSON of this event (a broken line is skipped, the next one may be fine).
        let value: Value = serde_json::from_str(payload).ok()?;
        // An error inside the stream (a null "error" field is no error): remember it. (Claude marks it with type "error"; OpenAI-style has a top-level "error".)
        if let Some(error) = value.get("error").filter(|e| !e.is_null()) {
            let message = error.get("message").and_then(Value::as_str).or_else(|| error.as_str()).unwrap_or("The provider sent an error.");
            self.error = Some(message.to_string());
            return None;
        }
        // The rest depends on the format.
        match self.dialect {
            Dialect::OpenAi => self.feed_openai(&value),
            Dialect::Claude => self.feed_claude(&value),
        }
    }

    // One OpenAI-style event: {"choices":[{"delta":{"content":"...","tool_calls":[...]},"finish_reason":...}]}.
    fn feed_openai(&mut self, value: &Value) -> Option<String> {
        // The first choice's delta (the new part).
        let delta = value.pointer("/choices/0/delta")?;
        // Tool call pieces, when there are any.
        if let Some(list) = delta["tool_calls"].as_array() {
            for (position, item) in list.iter().enumerate() {
                // Which call this piece belongs to: its "index" when it has one.
                let id = item["id"].as_str().unwrap_or("");
                let slot = match item["index"].as_u64() {
                    Some(index) => index as usize,
                    // No index (some providers): the same id = the same call, a new id = a new call, no id = the latest call.
                    None => {
                        if !id.is_empty() {
                            self.calls.iter().position(|c| c.id == id).unwrap_or(self.calls.len())
                        } else if self.calls.is_empty() {
                            position
                        } else {
                            self.calls.len() - 1
                        }
                    }
                };
                // Make room for it.
                while self.calls.len() <= slot {
                    self.calls.push(PartialCall::default());
                }
                // Fill in what this piece carries.
                let call = &mut self.calls[slot];
                if !id.is_empty() {
                    call.id = id.to_string();
                }
                crate::engineapi::keep_signature(&mut call.extra, item, &Value::Null);
                if let Some(name) = item["function"]["name"].as_str().filter(|n| !n.is_empty()) {
                    call.name = name.to_string();
                }
                if let Some(args) = item["function"]["arguments"].as_str() {
                    call.args.push_str(args);
                }
            }
        }
        // OpenRouter sends Gemini's signature beside the calls: keep it with the first one.
        if delta["reasoning_details"].is_array() {
            let mut found = serde_json::json!({}); // the locked pieces in this part only
            crate::engineapi::keep_signature(&mut found, &Value::Null, delta);
            if let Some(more) = found["reasoning_details"].as_array() {
                let mut all = self.thought["reasoning_details"].as_array().cloned().unwrap_or_default(); // the pieces so far
                all.extend(more.iter().cloned()); // add, never replace: a later piece must not erase an earlier one
                self.thought = serde_json::json!({ "reasoning_details": all });
            }
        }
        // The new words, when there are some.
        let piece = delta["content"].as_str().filter(|s| !s.is_empty())?;
        // Keep them and hand them out.
        self.text.push_str(piece);
        Some(piece.to_string())
    }

    // One Claude event; the "type" field says what it is.
    fn feed_claude(&mut self, value: &Value) -> Option<String> {
        match value["type"].as_str()? {
            // A new block starts: remember tool_use blocks as new calls.
            "content_block_start" => {
                // Is it a tool call?
                if value["content_block"]["type"].as_str() == Some("tool_use") {
                    // Which block number it has.
                    let block = value["index"].as_u64().unwrap_or(0);
                    // Make the call and link the block number to it.
                    self.calls.push(PartialCall {
                        id: value["content_block"]["id"].as_str().unwrap_or("").to_string(),
                        name: value["content_block"]["name"].as_str().unwrap_or("").to_string(),
                        args: String::new(),
                        extra: Value::Null,
                    });
                    self.blocks.push((block, self.calls.len() - 1));
                }
                None
            }
            // A piece of a block: words, or a piece of a call's arguments.
            "content_block_delta" => {
                let delta = &value["delta"];
                match delta["type"].as_str() {
                    // New words.
                    Some("text_delta") => {
                        let piece = delta["text"].as_str().filter(|s| !s.is_empty())?;
                        self.text.push_str(piece);
                        Some(piece.to_string())
                    }
                    // A piece of the arguments: add it to the call this block belongs to.
                    Some("input_json_delta") => {
                        let block = value["index"].as_u64().unwrap_or(0);
                        if let Some((_, slot)) = self.blocks.iter().find(|(b, _)| *b == block) {
                            self.calls[*slot].args.push_str(delta["partial_json"].as_str().unwrap_or(""));
                        }
                        None
                    }
                    // Other delta kinds (thinking ...) are ignored.
                    _ => None,
                }
            }
            // The end of the answer.
            "message_stop" => {
                self.done = true;
                None
            }
            // An error event: Claude puts the message in "error".
            "error" => {
                self.error = Some(value["error"]["message"].as_str().unwrap_or("Claude sent an error.").to_string());
                None
            }
            // message_start, message_delta, content_block_stop, ping ...: nothing for us.
            _ => None,
        }
    }

    // The stream is over: give back the whole answer (or the error the provider sent).
    pub fn finish(self) -> Result<Reply, String> {
        // An error inside the stream wins.
        if let Some(error) = self.error {
            return Err(error);
        }
        // Nothing at all and no "done": the connection broke before anything came.
        if !self.done && self.text.is_empty() && self.calls.is_empty() {
            return Err("The connection ended before any answer came.".to_string());
        }
        // Turn the finished calls into real ones (arguments become JSON; nameless calls are dropped; missing ids are made up).
        let calls: Vec<ToolCall> = self
            .calls
            .into_iter()
            .enumerate()
            .filter(|(_, c)| !c.name.is_empty())
            .map(|(i, mut c)| {
                if i == 0 && !self.thought.is_null() {
                    c.extra["reasoning_details"] = self.thought["reasoning_details"].clone();
                }
                ToolCall { id: if c.id.is_empty() { format!("call_{i}") } else { c.id }, name: c.name, args: parse_args(&Value::String(c.args)), extra: c.extra }
            })
            .collect();
        // Done.
        Ok(Reply { text: self.text, calls })
    }
}

// An answer that ends with nothing at all is asked for once more (nothing was shown or run yet).
pub fn stream_complete(provider_id: &str, model: &str, messages: &[Message], tools: &[ToolSpec], cancel: &AtomicBool, on_text: &mut dyn FnMut(&str)) -> Result<Reply, String> {
    match stream_once(provider_id, model, messages, tools, cancel, on_text) {
        Err(why) if why.starts_with("The connection ended before") && !cancel.load(Ordering::Relaxed) => stream_once(provider_id, model, messages, tools, cancel, on_text),
        other => other,
    }
}

// Ask a provider and read the answer AS IT ARRIVES. "on_text" is called with every new piece of text; "cancel" is checked after every line (set it from another thread to stop: what came so far is returned).
fn stream_once(provider_id: &str, model: &str, messages: &[Message], tools: &[ToolSpec], cancel: &AtomicBool, on_text: &mut dyn FnMut(&str)) -> Result<Reply, String> {
    // The provider.
    let p = provider(provider_id).ok_or_else(|| "Unknown provider.".to_string())?;
    // The model name must not be empty.
    let model = model.trim();
    if model.is_empty() {
        return Err("No model name. Set one in Settings > Engine.".to_string());
    }
    // The saved keys (locked on disk, unlocked only here).
    let keys = crate::enginekeys::get_keys(p.id);
    if keys.is_empty() {
        return Err(format!("No key for {}. Add it in Settings > Engine.", p.id));
    }
    // Build the request with "stream": true and send it.
    let body = build_request(&p, model, messages, tools, true);
    let response = crate::engineapi::try_keys(&keys, |key| post_json(&p, key, &body))?;
    // Read the answer line by line.
    let reader = BufReader::new(response.into_reader());
    // The parser that collects it.
    let mut parser = StreamParser::new(p.dialect);
    // One line at a time.
    for line in reader.lines() {
        // The user pressed stop: leave with what we have.
        if cancel.load(Ordering::Relaxed) {
            break;
        }
        // A broken connection in the middle ends the stream; what came so far is still used.
        let Ok(line) = line else { break };
        // Hand every new piece of text on at once.
        if let Some(piece) = parser.feed_line(&line) {
            on_text(&piece);
        }
    }
    // The whole answer.
    parser.finish()
}

#[cfg(test)]
mod tests {
    // Use everything above, and the json! macro.
    use serde_json::json;
    use super::*;

    // Feed several lines and collect the text pieces that came out.
    fn run(dialect: Dialect, lines: &[&str]) -> (Vec<String>, Result<Reply, String>) {
        let mut parser = StreamParser::new(dialect);
        let mut pieces = Vec::new();
        for line in lines {
            if let Some(piece) = parser.feed_line(line) {
                pieces.push(piece);
            }
        }
        (pieces, parser.finish())
    }

    // An OpenAI-style stream: words arrive in pieces, comment and empty lines are ignored, [DONE] ends it.
    // Live check with the saved key (costs a few tokens): a tool call, then its result goes back.
    // cargo test signature_live -- --ignored --nocapture
    #[test]
    #[ignore]
    fn signature_live() {
        let tools = [crate::engineapi::ToolSpec { name: "calculate".into(), description: "Work out a sum.".into(), params: json!({"type":"object","properties":{"sum":{"type":"string"}},"required":["sum"]}) }];
        let mut talk = vec![Message::User("Call the calculate tool twice in one answer: 7*8 and 9*6.".into())];
        let go = AtomicBool::new(false);
        let first = stream_complete("openrouter", "google/gemini-3.8-flash", &talk, &tools, &go, &mut |_| {}).unwrap();
        for c in &first.calls { println!("call {} extra {}", c.name, c.extra.to_string().chars().take(300).collect::<String>()); }
        talk.push(Message::Assistant { text: first.text.clone(), calls: first.calls.clone() });
        for c in &first.calls { talk.push(Message::ToolResult { id: c.id.clone(), text: "56".into() }); }
        let second = stream_complete("openrouter", "google/gemini-3.8-flash", &talk, &tools, &go, &mut |_| {});
        println!("second: {:?}", second.map(|r| r.text));
    }
    #[test]
    fn openai_text_stream() {
        let (pieces, reply) = run(
            Dialect::OpenAi,
            &[
                ": OPENROUTER PROCESSING",
                "",
                "data: {\"choices\":[{\"delta\":{\"role\":\"assistant\",\"content\":\"Hel\"}}]}",
                "data: {\"choices\":[{\"delta\":{\"content\":\"lo\"}}]}",
                "data: {\"choices\":[{\"delta\":{},\"finish_reason\":\"stop\"}]}",
                "data: [DONE]",
            ],
        );
        assert_eq!(pieces, vec!["Hel", "lo"]);
        assert_eq!(reply.unwrap().text, "Hello");
    }

    // OpenAI-style tool call: the arguments come in pieces and are joined; two calls with their own index stay apart.
    #[test]
    fn openai_tool_stream() {
        let (pieces, reply) = run(
            Dialect::OpenAi,
            &[
                "data: {\"choices\":[{\"delta\":{\"tool_calls\":[{\"index\":0,\"id\":\"c1\",\"function\":{\"name\":\"volume_set\",\"arguments\":\"{\\\"perc\"}}]}}]}",
                "data: {\"choices\":[{\"delta\":{\"tool_calls\":[{\"index\":0,\"function\":{\"arguments\":\"ent\\\": 40}\"}}]}}]}",
                "data: {\"choices\":[{\"delta\":{\"tool_calls\":[{\"index\":1,\"id\":\"c2\",\"function\":{\"name\":\"play\",\"arguments\":\"\"}}]}}]}",
                "data: [DONE]",
            ],
        );
        assert!(pieces.is_empty());
        let reply = reply.unwrap();
        assert_eq!(reply.calls.len(), 2);
        assert_eq!(reply.calls[0].name, "volume_set");
        assert_eq!(reply.calls[0].args["percent"], 40);
        assert_eq!(reply.calls[1].id, "c2");
        assert_eq!(reply.calls[1].args, json!({}));
    }

    // Gemini-style tool calls without an index: a new id = a new call.
    #[test]
    fn openai_calls_without_index() {
        let (_, reply) = run(
            Dialect::OpenAi,
            &[
                "data: {\"choices\":[{\"delta\":{\"tool_calls\":[{\"id\":\"a\",\"function\":{\"name\":\"one\",\"arguments\":\"{}\"}}]}}]}",
                "data: {\"choices\":[{\"delta\":{\"tool_calls\":[{\"id\":\"b\",\"function\":{\"name\":\"two\",\"arguments\":\"{}\"}}]}}]}",
                "data: [DONE]",
            ],
        );
        let names: Vec<String> = reply.unwrap().calls.into_iter().map(|c| c.name).collect();
        assert_eq!(names, vec!["one", "two"]);
    }

    // A Claude stream with words and one tool call whose arguments come in pieces.
    #[test]
    fn claude_stream() {
        let (pieces, reply) = run(
            Dialect::Claude,
            &[
                "event: message_start",
                "data: {\"type\":\"message_start\",\"message\":{}}",
                "data: {\"type\":\"content_block_start\",\"index\":0,\"content_block\":{\"type\":\"text\",\"text\":\"\"}}",
                "data: {\"type\":\"content_block_delta\",\"index\":0,\"delta\":{\"type\":\"text_delta\",\"text\":\"On \"}}",
                "data: {\"type\":\"content_block_delta\",\"index\":0,\"delta\":{\"type\":\"text_delta\",\"text\":\"it.\"}}",
                "data: {\"type\":\"content_block_stop\",\"index\":0}",
                "data: {\"type\":\"content_block_start\",\"index\":1,\"content_block\":{\"type\":\"tool_use\",\"id\":\"t1\",\"name\":\"volume_set\",\"input\":{}}}",
                "data: {\"type\":\"content_block_delta\",\"index\":1,\"delta\":{\"type\":\"input_json_delta\",\"partial_json\":\"{\\\"percent\"}}",
                "data: {\"type\":\"content_block_delta\",\"index\":1,\"delta\":{\"type\":\"input_json_delta\",\"partial_json\":\"\\\": 25}\"}}",
                "data: {\"type\":\"content_block_stop\",\"index\":1}",
                "data: {\"type\":\"message_stop\"}",
            ],
        );
        assert_eq!(pieces, vec!["On ", "it."]);
        let reply = reply.unwrap();
        assert_eq!(reply.text, "On it.");
        assert_eq!(reply.calls[0].id, "t1");
        assert_eq!(reply.calls[0].args["percent"], 25);
    }

    // Errors inside a stream (both formats) and an empty broken stream become errors; a cut-off stream that already has words keeps them.
    #[test]
    fn errors_and_cut_streams() {
        let (_, reply) = run(Dialect::OpenAi, &["data: {\"error\":{\"message\":\"rate limited\"}}"]);
        assert_eq!(reply.unwrap_err(), "rate limited");
        let (_, reply) = run(Dialect::Claude, &["data: {\"type\":\"error\",\"error\":{\"type\":\"overloaded_error\",\"message\":\"Overloaded\"}}"]);
        assert_eq!(reply.unwrap_err(), "Overloaded");
        let (_, reply) = run(Dialect::OpenAi, &[]);
        assert!(reply.is_err());
        let (_, reply) = run(Dialect::OpenAi, &["data: {\"choices\":[{\"delta\":{\"content\":\"Par\"}}]}"]);
        assert_eq!(reply.unwrap().text, "Par");
    }
}
