// Sends one request to the model on this PC and reads the reply. Ported from Opensky's complete(), sort(),
// sized() and timed() in app/local-vision.js (MIT, see THIRD_PARTY.md). The request body and the reading
// of the reply are in skylocalvision.rs. Speech and Opensky's own packaged server are handled elsewhere.
#![allow(dead_code)] // not used by the engine yet

use crate::skylocalservices::endpoint; // the address of a local server
use crate::skylocalvision::{kind, reply_text, sort_messages, sorting}; // reading and sorting
use serde_json::Value; // JSON data
use std::time::{Duration, Instant}; // limits and measuring

pub const MODEL_TIMEOUT: Duration = Duration::from_secs(120); // longest wait for a reply
const SLOW_PICTURE: Duration = Duration::from_secs(30); // slower than this: send smaller pictures

// Remembers that this PC is slow, so later pictures are made smaller.
#[derive(Default)] // starts as not slow
pub struct Pace {
    pub slow: bool, // a reply has been slow
}

impl Pace {
    // Runs one request and notes if it took too long, also when it failed.
    pub fn timed<T>(&mut self, work: impl FnOnce() -> T) -> T {
        let start = Instant::now();
        let done = work();
        if start.elapsed() > SLOW_PICTURE {
            self.slow = true;
        }
        done
    }
}

// Where the question goes: Studio speaks the OpenAI shape, otherwise it is Ollama.
pub fn chat_url(studio: bool, port: Option<&str>) -> Result<String, String> {
    let (name, path) = if studio { ("studio", "/v1/chat/completions") } else { ("ollama", "/api/chat") };
    Ok(format!("{}{path}", endpoint(name, port)?))
}

// Sends the body and gives back the model's words. Never redirected.
pub fn send(url: &str, body: &Value, studio: bool, limit: Duration) -> Result<String, String> {
    let who = if studio { "MonstarX Studio" } else { "Ollama" };
    let agent = ureq::AgentBuilder::new().redirects(0).timeout(limit).build();
    let start = Instant::now();
    let late = || format!("The local model took more than {} seconds to reply. Try a smaller model or a shorter request.", limit.as_secs());
    let bad_status = |code: u16| format!("{who} returned {code}. Check your vision model and context length.");
    let reply = match agent.post(url).set("Content-Type", "application/json").send_string(&body.to_string()) {
        Ok(reply) if reply.status() < 300 => reply,
        Ok(reply) => return Err(bad_status(reply.status())), // a redirect is refused
        Err(ureq::Error::Status(code, _)) => return Err(bad_status(code)),
        Err(_) if start.elapsed() >= limit => return Err(late()),
        Err(error) => return Err(error.to_string()), // the server is not there
    };
    let text = reply.into_string().map_err(|_| if start.elapsed() >= limit { late() } else { "Invalid local model response.".to_string() })?;
    let data: Value = serde_json::from_str(&text).map_err(|_| "Invalid local model response.".to_string())?;
    reply_text(&data, studio).map_err(str::to_string)
}

// "Words or action?": asks with the sorting rules and reads the kind. "complete" takes messages and reply shape.
pub fn sort(said: &str, complete: impl FnOnce(Value, Value) -> Result<String, String>) -> Result<String, String> {
    let reply = complete(sort_messages(said), sorting())?;
    kind(&reply).ok_or_else(|| "Invalid local model response.".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write}; // a tiny stand-in server

    // A server on this PC that answers one request with the given text. Returns its address.
    fn serve(status: &'static str, body: &'static str) -> String {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        std::thread::spawn(move || {
            let (mut socket, _) = listener.accept().unwrap();
            let mut got = Vec::new();
            let mut part = [0u8; 1024];
            while !got.ends_with(b"{}") {
                // read until the whole test body arrived
                let n = socket.read(&mut part).unwrap();
                if n == 0 { break }
                got.extend_from_slice(&part[..n]);
            }
            let _ = write!(socket, "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
        });
        url
    }

    #[test]
    fn reads_a_good_reply_and_explains_a_bad_one() {
        let limit = Duration::from_secs(5);
        let good = serve("200 OK", r#"{"message":{"content":"hi"},"done":true}"#);
        assert_eq!(send(&good, &serde_json::json!({}), false, limit), Ok("hi".into()));
        let bad = serve("500 Oops", "");
        assert!(send(&bad, &serde_json::json!({}), true, limit).unwrap_err().starts_with("MonstarX Studio returned 500."));
    }

    #[test]
    fn sorting_needs_the_expected_shape() {
        assert!(sort("open it", |_, _| Ok("nonsense".into())).is_err());
    }
}
