// Proving that a key or a person's own server works before it replaces a working connection,
// ported from app/connections.js (MIT). The key checks cost nothing and carry no voice, screen
// or request. Not used by the engine yet.

use crate::skyai::service_name; // the name people know
use crate::skycerts::{builder, untrusted}; // secure connections
use crate::skygateway::{chat_completions_path, is_loopback, is_private_host, normalize_base_url}; // addresses
use crate::skystream::{failure_status, refusal, whole_message}; // reading replies
use crate::skytrouble::{google_location_error, openai_location_error}; // "not in your country"
use regex::Regex; // text patterns
use serde_json::{json, Value}; // requests are JSON
use std::io::Read; // reading an answer
use std::sync::LazyLock; // build a pattern once
use std::time::Duration; // waiting times

/// One web request. A `body` makes it a POST.
pub struct Request {
    pub url: String,
    pub headers: Vec<(String, String)>,
    pub body: Option<Value>,
    pub ms: u64, // how long the whole reply may take
}

/// What came back.
pub struct Response {
    pub status: u16,
    pub body: Vec<u8>,
}

/// Nothing usable came back.
pub struct NoAnswer {
    pub text: String,  // the system's words, never shown
    pub timeout: bool, // it took too long
}

/// The real sender. It never follows a redirect, so a key cannot travel elsewhere.
pub fn web(request: &Request) -> Result<Response, NoAnswer> {
    let agent = builder().redirects(0).timeout(Duration::from_millis(request.ms)).build();
    let mut call = agent.request(if request.body.is_some() { "POST" } else { "GET" }, &request.url);
    for (name, value) in &request.headers {
        call = call.set(name, value);
    }
    let sent = match &request.body {
        Some(body) => call.send_string(&body.to_string()),
        None => call.call(),
    };
    let response = match sent {
        Ok(response) | Err(ureq::Error::Status(_, response)) => response,
        Err(error) => {
            let text = error.to_string();
            let timeout = text.contains("timed out");
            return Err(NoAnswer { text, timeout });
        }
    };
    let status = response.status();
    if (300..400).contains(&status) {
        return Err(NoAnswer { text: "redirect".into(), timeout: false });
    }
    let mut body = Vec::new();
    // A model list can be long, but never endless.
    response.into_reader().take(16 * 1024 * 1024).read_to_end(&mut body).map_err(|e| NoAnswer { timeout: e.kind() == std::io::ErrorKind::TimedOut, text: e.to_string() })?;
    Ok(Response { status, body })
}

// Why something failed, before it is turned into words.
#[derive(Debug)]
enum Fail {
    Refused(String),      // a sentence for the person
    Busy(String),         // cannot test right now: says nothing about the model
    Unusable,             // an answer that makes no sense
    Status(u16),          // another error number
    Silent(String, bool), // no answer: the system's words, and was it a timeout?
}

const NOWHERE: &str = "No answer from this address.";
const LIMIT: &str = "{} accepted the key, but the account is out of credit or over its limit.";

// Put a name into a sentence.
fn fill(sentence: &str, name: &str) -> String {
    sentence.replace("{}", name)
}

// The certificate was refused: say that. Otherwise say the given sentence.
fn unanswered(text: &str, who: &str, sentence: String) -> String {
    if untrusted(text) {
        format!("Could not verify the {who} server certificate. Check your device clock or contact your network administrator.")
    } else {
        sentence
    }
}

// Odd characters written as %xx.
fn encode(text: &str) -> String {
    text.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.!~*'()".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}

/// Is this key accepted? The error is the sentence to show.
pub fn check_key(id: &str, model: &str, key: &str, send: impl Fn(&Request) -> Result<Response, NoAnswer>) -> Result<(), String> {
    let service = service_name(id);
    let model_part = encode(model);
    // Where to ask, and the header Google wants instead of the usual one.
    let (url, header, body) = match id {
        "openai" | "api" => (format!("https://api.openai.com/v1/models/{model_part}"), None, None),
        "gemini" | "google" => (format!("https://generativelanguage.googleapis.com/v1beta/models/{model_part}"), Some("x-goog-api-key"), None),
        "openrouter" | "routerlive" => ("https://openrouter.ai/api/v1/key".into(), None, None),
        "vercel" => ("https://ai-gateway.vercel.sh/v1/credits".into(), None, None),
        "deepseek" => ("https://api.deepseek.com/models".into(), None, None),
        // TrustedRouter lists its models to anyone, so only a real request can tell.
        _ => ("https://api.trustedrouter.com/v1/chat/completions".into(), None, Some(json!({ "model": model, "max_tokens": 1, "messages": [{ "role": "user", "content": "Hi" }] }))),
    };
    let mut headers = vec![header.map_or(("Authorization".to_string(), format!("Bearer {key}")), |h| (h.to_string(), key.to_string()))];
    if body.is_some() {
        headers.push(("Content-Type".into(), "application/json".into()));
    }
    let response = send(&Request { url, headers, body, ms: 10_000 })
        .map_err(|e| unanswered(&e.text, service, format!("Couldn't reach {service}. Check your internet connection, then try again.")))?;
    let status = response.status;
    // A Google 400 or an OpenAI 403 can also mean "not available where you are".
    let google = header.is_some() && status == 400;
    let openai = matches!(id, "openai" | "api");
    let why = if google || (openai && status == 403) { refusal(&response.body) } else { Default::default() };
    let code = why.code.as_str().unwrap_or("");
    let location = if google { google_location_error(&why.reason) } else { openai_location_error(code) };
    if let Some(sentence) = location {
        return Err(sentence.to_string());
    }
    let no_model = status == 404 || (openai && status == 403 && code == "model_not_found");
    let sentence = if status == 401 || (status == 403 && !no_model) || (header.is_some() && status == 400) {
        "{} didn't accept this key. Copy the whole key and try again."
    } else if no_model {
        "This key can't use that model. Choose another one."
    } else if status == 402 || status == 429 {
        LIMIT
    } else if status >= 500 {
        "{} isn't answering. Try again soon."
    } else if !(200..300).contains(&status) {
        "{} didn't accept the request. Check your access or try again."
    } else {
        return Ok(());
    };
    Err(fill(sentence, service))
}

/// Red on the left, blue on the right. Only a model that sees can say so.
pub const TEST_PICTURE: &str = "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAEAAAAAgCAIAAAAt/+nTAAAAO0lEQVR42u3PMQ0AAAgDMKRMCv5VIAUNHHxNaqA1yav0vCoBAQEBAQEBAQEBAQEBAQEBAQEBAQEBgasFzfqAiJsnL68AAAAASUVORK5CYII=";

// Does the name sound like a model that sees?
fn likely_sighted(id: &str) -> bool {
    static SEES: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)vl|vision|llava|gemma|pixtral|mini-?cpm|gpt-|claude|gemini|moondream|internvl|glm.*v|llama-?4|qwen3\.5|omni").expect("fixed pattern"));
    SEES.is_match(id)
}

// Models that are not for chatting.
fn unlikely(id: &str) -> bool {
    static OTHER: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)embed|whisper|tts|rerank|moderation|dall-e|speech|guard").expect("fixed pattern"));
    OTHER.is_match(id)
}

// A name we can work with.
fn model_id(id: &str) -> bool {
    (1..=256).contains(&id.chars().count()) && !id.chars().any(char::is_control)
}

// One request to a person's own server.
fn server_request(root: &str, path: &str, key: &str, send: &impl Fn(&Request) -> Result<Response, NoAnswer>, data: Option<Value>, ms: u64) -> Result<Value, Fail> {
    let mut headers = Vec::new();
    if !key.is_empty() {
        headers.push(("Authorization".to_string(), format!("Bearer {key}")));
    }
    let posting = data.is_some();
    if posting {
        headers.push(("Content-Type".to_string(), "application/json".to_string()));
    }
    let response = send(&Request { url: format!("{root}{path}"), headers, body: data, ms }).map_err(|e| Fail::Silent(e.text, e.timeout))?;
    let status = response.status;
    if status == 401 || status == 403 {
        return Err(Fail::Refused("This server needs a key, or didn't accept the one you entered.".into()));
    }
    // Not 500: some servers answer that when a model can't take pictures.
    let limit = status == 402 || status == 429;
    if posting && (limit || status == 408 || status > 501) {
        // Without a key there might be no account at all.
        return Err(busy(root, !key.is_empty() && limit));
    }
    if !(200..300).contains(&status) {
        return Err(Fail::Status(status));
    }
    serde_json::from_slice(&response.body).map_err(|_| Fail::Unusable)
}

// The host part of an address.
fn host_of(root: &str) -> String {
    url::Url::parse(root).ok().and_then(|u| u.host_str().map(str::to_string)).unwrap_or_default()
}

fn busy(root: &str, limited: bool) -> Fail {
    Fail::Busy(fill(if limited { LIMIT } else { "{} isn't answering. Try again soon." }, &host_of(root)))
}

// The same rules as for a real request: words, and no tool call.
fn answer(reply: &Value) -> Result<String, Fail> {
    let message = whole_message(reply).ok().flatten().ok_or(Fail::Unusable)?;
    let called = message["tool_calls"].as_array().is_some_and(|c| !c.is_empty());
    message["content"].as_str().filter(|t| !t.trim().is_empty() && !called).map(str::to_string).ok_or(Fail::Unusable)
}

// Show the test picture and see whether the model names both colours.
fn look(root: &str, model: &str, key: &str, send: &impl Fn(&Request) -> Result<Response, NoAnswer>) -> Result<bool, Fail> {
    static SEEN: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?is)red\b.*\bblue").expect("fixed pattern"));
    let ask = |limit: Option<u32>| -> Result<Value, Fail> {
        let mut data = json!({ "model": model, "messages": [{ "role": "user", "content": [
            { "type": "text", "text": "This picture has two colors side by side. Name the color on the left, then the color on the right. Answer with two words." },
            { "type": "image_url", "image_url": { "url": TEST_PICTURE } },
        ] }] });
        if let Some(most) = limit {
            data["max_tokens"] = json!(most);
        }
        let reply = server_request(root, chat_completions_path(root), key, send, Some(data), 60_000)?;
        // A gateway can report a limit inside an accepted reply.
        let error = if reply["error"].is_null() { &reply["choices"][0]["error"] } else { &reply["error"] };
        let status = failure_status(error);
        let limit = matches!(status, Some(402 | 429));
        if limit || status.is_some_and(|s| s > 501 && s < 600) {
            return Err(busy(root, !key.is_empty() && limit));
        }
        Ok(reply)
    };
    // Newer OpenAI and Azure models refuse this way of limiting a reply.
    let (mut limited, first) = (true, ask(Some(300)));
    let mut reply = match first {
        Err(Fail::Status(400)) => {
            limited = false;
            ask(None)?
        }
        other => other?,
    };
    // A model that thinks first may need more room.
    if limited && reply["choices"][0]["finish_reason"] == "length" {
        reply = ask(Some(4000))?;
    }
    Ok(SEEN.is_match(&answer(&reply)?))
}

/// Is the server on this computer or this network?
pub fn local_server(root: &str) -> bool {
    let host = host_of(root);
    is_loopback(&host) || is_private_host(&host)
}

/// One model of a server. `sees` None = not tested.
#[derive(Debug, PartialEq)]
pub struct Found {
    pub id: String,
    pub sees: Option<bool>,
    pub busy: bool,  // could not be tested right now
    pub named: bool, // the person typed it
}

/// What a server has.
#[derive(Debug)]
pub struct Server {
    pub root: String,
    pub open: bool,     // unencrypted and on another computer
    pub deferred: bool, // nothing tested: the person chooses first
    pub models: Vec<Found>,
}

fn found(id: &str, sees: Option<bool>) -> Found {
    Found { id: id.to_string(), sees, busy: false, named: false }
}

/// Find out what a server has and which models can see. `name` = a model the person typed.
pub fn inspect_server(address: &str, key: &str, name: &str, send: impl Fn(&Request) -> Result<Response, NoAnswer>) -> Result<Server, String> {
    let root = normalize_base_url(address).map_err(str::to_string)?;
    let host = host_of(&root);
    let open = root.starts_with("http:") && !is_loopback(&host);
    let server = |deferred, models| Server { root: root.clone(), open, deferred, models };
    if !name.is_empty() {
        let id = name.trim();
        if !model_id(id) {
            return Err("That model name can't be used.".into());
        }
        // Azure lists base models, not the names people gave their copies, so test the name itself.
        return match look(&root, id, key, &send) {
            Ok(passed) => Ok(server(false, vec![Found { named: true, ..found(id, passed.then_some(true)) }])),
            Err(Fail::Refused(words) | Fail::Busy(words)) => Err(words),
            Err(Fail::Unusable | Fail::Status(500)) => Err(format!("\"{id}\" didn't give a usable answer. Check the name, or try another model.")),
            Err(Fail::Status(_)) => Err(format!("The server didn't accept \"{id}\". Check the name.")),
            Err(Fail::Silent(text, _)) => Err(unanswered(&text, &host, NOWHERE.into())),
        };
    }
    let list_path = chat_completions_path(&root).replace("/chat/completions", "/models");
    let list = match server_request(&root, &list_path, key, &send, None, 8000) {
        Ok(list) => list,
        Err(Fail::Refused(words) | Fail::Busy(words)) => return Err(words),
        // A server can reject the list but still accept a named model.
        Err(Fail::Status(400 | 404 | 405 | 422 | 501)) => Value::Null,
        Err(Fail::Silent(text, _)) => return Err(unanswered(&text, &host, NOWHERE.into())),
        Err(_) => return Err(NOWHERE.into()),
    };
    let deferred = local_server(&root);
    let mut ids: Vec<String> = Vec::new();
    for id in list["data"].as_array().into_iter().flatten().filter_map(|m| m["id"].as_str()) {
        // Testing a name trims it, so never offer one that would change.
        if model_id(id) && (!deferred || id == id.trim()) && !unlikely(id) && !ids.iter().any(|i| i == id) {
            ids.push(id.to_string());
        }
    }
    if ids.is_empty() {
        return Err("This server didn't list any models. Load one, or type its name.".into());
    }
    ids.sort_by_key(|id| !likely_sighted(id));
    // Loading a model can take gigabytes, so on a local server the person picks first.
    if deferred {
        return Ok(server(true, ids.iter().take(200).map(|id| found(id, None)).collect()));
    }
    // A hosted list can have hundreds: test a few and leave the rest open.
    let tested = ids.len().min(4);
    let mut models = Vec::new();
    let mut refused = Vec::new();
    for id in &ids[..tested] {
        models.push(match look(&root, id, key, &send) {
            Ok(sees) => found(id, Some(sees)),
            Err(Fail::Busy(_) | Fail::Silent(_, true)) => Found { busy: true, ..found(id, None) },
            Err(Fail::Refused(words)) => {
                refused.push(words);
                found(id, Some(false))
            }
            Err(_) => found(id, Some(false)),
        });
    }
    // One model can need another plan. If all of them refuse, it is the key.
    if refused.len() == tested {
        return Err(refused.remove(0));
    }
    models.extend(ids.iter().take(200).skip(tested).map(|id| found(id, None)));
    let score = |m: &Found| match m.sees {
        Some(true) => 0,
        None => 1,
        Some(false) => 2,
    };
    models.sort_by(|a, b| score(a).cmp(&score(b)).then_with(|| (a.id.to_lowercase(), &a.id).cmp(&(b.id.to_lowercase(), &b.id))));
    Ok(server(false, models))
}

#[cfg(test)] // only built for tests
mod tests {
    use super::*; // the code above

    fn reply(status: u16, body: Value) -> Result<Response, NoAnswer> {
        Ok(Response { status, body: body.to_string().into_bytes() })
    }

    #[test]
    fn judges_a_key() {
        let say = |id: &str, status: u16| check_key(id, "m", "k", |_| reply(status, json!({})));
        assert_eq!(say("openai", 200), Ok(()));
        assert!(say("openai", 401).unwrap_err().contains("didn't accept this key"));
        assert!(say("openai", 404).unwrap_err().contains("can't use that model"));
        assert!(say("gemini", 400).unwrap_err().contains("didn't accept this key"));
        assert!(say("openrouter", 429).unwrap_err().contains("out of credit"));
    }

    #[test]
    fn tests_which_models_see() {
        let send = |request: &Request| match &request.body {
            None => reply(200, json!({ "data": [{ "id": "text-only" }, { "id": "llava" }, { "id": "embed-x" }] })),
            Some(body) => {
                let words = if body["model"] == "llava" { "Red, blue" } else { "I cannot see" };
                reply(200, json!({ "choices": [{ "finish_reason": "stop", "message": { "role": "assistant", "content": words } }] }))
            }
        };
        let server = inspect_server("https://example.com/v1", "k", "", send).unwrap();
        let seen: Vec<_> = server.models.iter().map(|m| (m.id.as_str(), m.sees)).collect();
        assert_eq!(seen, [("llava", Some(true)), ("text-only", Some(false))]);
    }

    #[test]
    fn leaves_a_local_server_untested() {
        let send = |_: &Request| reply(200, json!({ "data": [{ "id": "a" }] }));
        let server = inspect_server("http://127.0.0.1:1234/v1", "", "", send).unwrap();
        assert!(server.deferred && !server.open);
        assert_eq!(server.models, [found("a", None)]);
    }
}
