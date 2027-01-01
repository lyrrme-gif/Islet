// Speech to text with a whisper-server you start yourself: transcribe() of Opensky's app/local-services.js (MIT, see THIRD_PARTY.md).
// The server packaged with Opensky (shorter windows, restarts, language guessing) is not ported.
#![allow(dead_code)] // not used by the engine yet

use crate::skytranscript::{heard_again, our_sound, parts, plain, wordless}; // judging what was heard
use serde_json::Value; // the server answers in JSON

const BOUNDARY: &str = "----IsletBoundary7f3a9c21d4e85b60"; // separates the parts of the upload
const FAILED: &str = "Local speech recognition failed. Check whisper-server.";

// The upload: the sound, then the settings.
fn form(audio: &[u8], language: &str, hint: Option<&str>) -> Vec<u8> {
    let mut body = format!("--{BOUNDARY}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"command.wav\"\r\nContent-Type: audio/wav\r\n\r\n").into_bytes();
    body.extend_from_slice(audio);
    body.extend_from_slice(b"\r\n");
    let fields = [("response_format", "json"), ("temperature", "0"), ("language", language), ("translate", "false")];
    for (name, value) in fields.into_iter().chain(hint.map(|h| ("prompt", h))) {
        body.extend_from_slice(format!("--{BOUNDARY}\r\nContent-Disposition: form-data; name=\"{name}\"\r\n\r\n{value}\r\n").as_bytes());
    }
    body.extend_from_slice(format!("--{BOUNDARY}--\r\n").as_bytes());
    body
}

// Send one upload to the server. Never redirected. "seconds" is the longest wait.
pub fn send(url: &str, body: &[u8], seconds: u64) -> Result<Value, String> {
    let agent = ureq::AgentBuilder::new().redirects(0).timeout(std::time::Duration::from_secs(seconds)).build();
    let reply = agent.post(url).set("Content-Type", &format!("multipart/form-data; boundary={BOUNDARY}")).send_bytes(body);
    let reply = reply.map_err(|error| match error {
        ureq::Error::Status(..) => FAILED.to_string(),
        error if error.to_string().contains("timed out") => format!("Local Whisper took more than {seconds} seconds. Try a shorter command or a smaller Whisper model."),
        _ => "Local Whisper disconnected. Restart whisper-server and try again.".to_string(),
    })?;
    if reply.status() >= 300 {
        return Err(FAILED.into());
    }
    serde_json::from_str(&reply.into_string().map_err(|_| FAILED)?).map_err(|_| FAILED.into())
}

// In these languages the hint words can turn a cough into words. Tells if a letter is of the language's script.
fn script(language: &str) -> Option<fn(char) -> bool> {
    let han = |c: char| matches!(c, '\u{3400}'..='\u{9FFF}');
    match language {
        "ja" => Some(|c| matches!(c, '\u{3040}'..='\u{30FF}' | '\u{3400}'..='\u{9FFF}')),
        "ko" => Some(|c| matches!(c, '\u{AC00}'..='\u{D7AF}' | '\u{1100}'..='\u{11FF}')),
        "zh" => Some(han),
        "hi" => Some(|c| matches!(c, '\u{0900}'..='\u{097F}')),
        "ar" => Some(|c| matches!(c, '\u{0600}'..='\u{06FF}')),
        _ => None,
    }
}

// The words said in a WAV clip. Empty = nothing was asked (noise). "post" is send(), or a stand-in in the tests.
pub fn transcribe(
    audio: &[u8],
    language: &str, // the person's language setting
    hint: Option<&str>, // words to listen for
    address: &str, // from endpoint("whisper")
    post: &dyn Fn(&str, &[u8], u64) -> Result<Value, String>,
) -> Result<String, String> {
    let token = crate::skylanguages::whisper_language(language).ok_or("Whisper has no speech model for this language. Type a command or choose another connection.")?;
    let url = format!("{address}/inference");
    let seconds = 30 * parts(audio); // 30 seconds for each 30 seconds of sound
    let read = |hint: Option<&str>| -> Result<String, String> {
        let data = post(&url, &form(audio, token, hint), seconds)?;
        let text = data["text"].as_str().ok_or("Missing local transcript.")?;
        Ok(crate::skycommands::clean_transcript(&plain(text), language))
    };
    let text = read(hint)?;
    let echoed = hint.is_some_and(|h| h.trim_end_matches(['.', '?', ',', '\u{3002}']) == text); // it repeated our hint
    if echoed || wordless(&text, hint) {
        return Ok(String::new());
    }
    // No voice in the sound: listen again without the hint, and keep it only if it says the same.
    if let Some(script) = script(token).filter(|_| hint.is_some() && our_sound(audio) && !crate::skyvoiced::voiced(&audio[44..])) {
        if !heard_again(&text, &read(None)?, script) {
            return Ok(String::new());
        }
    }
    Ok(text)
}

// Tests, run with: cargo test skytranscribe. No server is needed.
#[cfg(test)]
mod tests {
    use super::*; // the code above
    use serde_json::json; // stand-in answers

    #[test]
    fn the_upload_carries_sound_and_settings() {
        let body = String::from_utf8(form(b"SOUND", "en", Some("open, close"))).unwrap();
        assert!(body.contains("SOUND") && body.contains("name=\"language\"\r\n\r\nen") && body.contains("open, close"));
    }

    #[test]
    fn words_come_back_and_thanks_for_watching_does_not() {
        let said = |_: &str, _: &[u8], _: u64| Ok(json!({"text": " open\n notepad "}));
        assert_eq!(transcribe(b"x", "English", None, "http://a", &said), Ok("open notepad".to_string()));
        let noise = |_: &str, _: &[u8], _: u64| Ok(json!({"text": "Thanks for watching"}));
        assert_eq!(transcribe(b"x", "English", None, "http://a", &noise), Ok(String::new()));
    }
}