// The MiniCPM live model, which only captions what it sees and hears, ported from
// app/minicpm.js (MIT). Its words are never treated as desktop actions. Not used by the
// engine yet. Left out: the web socket and its time limit (no live connection yet).

use base64::Engine; // bytes as base64 text
use serde_json::{json, Value}; // messages are JSON

pub const RATE: usize = 16000; // samples per second
const BLOCK: usize = 640; // one microphone block in bytes (20 ms)
const KEEP: usize = 3000; // the longest caption, in characters
pub const BEHIND: &str = "MiniCPM is falling behind. Close other models and try again.";
const ENDED: &str = "MiniCPM session ended. Check the model files and close any other session.";

/// The first message once the socket is open.
pub fn session_init() -> Value {
    json!({ "type": "session.init", "payload": { "mode": "full_duplex", "use_tts": false } })
}

/// What one message from the server means.
#[derive(Debug, PartialEq)]
pub enum Said {
    Nothing,
    Ready,           // the session works
    Caption(String), // text to show
    End(&'static str), // stop, with this sentence
}

/// One session.
#[derive(Default)]
pub struct MiniCpm {
    connected: bool,
    caption: String,          // what is being said
    emitted: bool,            // was a piece of this answer already shown?
    response: Option<String>, // which answer that was
    missed: u32,              // inputs without any reply
    sound: Vec<u8>,           // blocks collected up to one second
}

// Keep only the end of a long text.
fn last(text: String) -> String {
    let extra = text.chars().count().saturating_sub(KEEP);
    text.chars().skip(extra).collect()
}

impl MiniCpm {
    /// Read one message.
    pub fn read(&mut self, raw: &str) -> Said {
        let Some(event) = serde_json::from_str::<Value>(raw).ok().filter(Value::is_object) else { return Said::End("Unexpected MiniCPM reply.") };
        let kind = event["type"].as_str().unwrap_or("");
        if kind == "session.closed" || kind == "error" {
            return Said::End(ENDED);
        }
        if !self.connected {
            if kind != "session.created" || event["mode"] != "full_duplex" {
                return Said::End("This server doesn't support MiniCPM Live.");
            }
            self.connected = true;
            return Said::Ready;
        }
        if kind != "response.output.delta" && kind != "response.done" {
            return Said::Nothing;
        }
        self.missed = 0; // it is keeping up
        if event["kind"] == "listen" {
            self.caption.clear();
            self.emitted = false;
            self.response = None;
            return Said::Nothing;
        }
        let Some(text) = event["text"].as_str().filter(|t| !t.is_empty()) else { return Said::Nothing };
        let delta = kind == "response.output.delta";
        // A space can arrive alone: keep it for the next word.
        if text.trim().is_empty() {
            if delta && !self.caption.is_empty() {
                self.caption = last(format!("{}{text}", self.caption));
            }
            return Said::Nothing;
        }
        // Some builds send the whole answer again at the end.
        let id = event["response_id"].as_str().map(str::to_string);
        if kind == "response.done" && self.emitted && self.response == id {
            self.emitted = false;
            return Said::Nothing;
        }
        self.emitted = delta;
        self.response = id;
        self.caption = last(format!("{}{text}", self.caption));
        Said::Caption(self.caption.trim().to_string())
    }

    /// Take one microphone block. Gives a full second of sound once 50 are in.
    pub fn audio(&mut self, block: &[u8]) -> Option<Vec<u8>> {
        if !self.connected || block.len() != BLOCK {
            return None;
        }
        self.sound.extend_from_slice(block);
        (self.sound.len() >= BLOCK * 50).then(|| std::mem::take(&mut self.sound))
    }

    /// The message for one second of sound and the screen. `busy` = the last one is still
    /// being prepared or the upload is backed up. `picture` is base64 JPEG.
    pub fn input(&mut self, second: &[u8], picture: &str, busy: bool) -> Result<Value, &'static str> {
        if busy || self.missed >= 10 {
            return Err(BEHIND);
        }
        // Whole numbers become fractions between -1 and 1.
        let floats: Vec<u8> = second.chunks_exact(2).take(RATE).flat_map(|s| (f32::from(i16::from_le_bytes([s[0], s[1]])) / 32768.0).to_le_bytes()).collect();
        self.missed += 1;
        let audio = base64::engine::general_purpose::STANDARD.encode(floats);
        Ok(json!({ "type": "input.append", "input": { "audio": audio, "video_frames": [picture], "max_slice_nums": 1 } }))
    }
}

#[cfg(test)] // only built for tests
mod tests {
    use super::*; // the code above

    fn piece(kind: &str, text: &str) -> String {
        json!({ "type": kind, "text": text, "response_id": "r" }).to_string()
    }

    #[test]
    fn builds_captions_once() {
        let mut live = MiniCpm::default();
        assert_eq!(live.read(r#"{"type":"session.created","mode":"full_duplex"}"#), Said::Ready);
        assert_eq!(live.read(&piece("response.output.delta", "a")), Said::Caption("a".into()));
        assert_eq!(live.read(&piece("response.output.delta", " ")), Said::Nothing);
        assert_eq!(live.read(&piece("response.output.delta", "cat")), Said::Caption("a cat".into()));
        assert_eq!(live.read(&piece("response.done", "a cat")), Said::Nothing);
        assert_eq!(live.read("[]"), Said::End("Unexpected MiniCPM reply."));
    }

    #[test]
    fn collects_a_second_and_notices_silence_from_the_server() {
        let mut live = MiniCpm { connected: true, ..MiniCpm::default() };
        let second = (0..50).filter_map(|_| live.audio(&[0; BLOCK])).next().unwrap();
        assert_eq!(second.len(), RATE * 2);
        for _ in 0..10 {
            assert!(live.input(&second, "p", false).is_ok());
        }
        assert_eq!(live.input(&second, "p", false), Err(BEHIND));
    }
}
