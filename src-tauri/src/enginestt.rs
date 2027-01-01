// enginestt.rs: SPEECH TO TEXT (task 103, step E4b). The page records what the user said while Right Ctrl was held and hands the sound to this file as base64 text. We send it to a Whisper service (Groq or OpenAI, chosen in Settings > Engine > Voice) with the API key from the key store, and give back the words.
// The key is only put into the request header here. It is never printed, never put into an error text and never sent to the page.

// JSON values.
use serde_json::Value;
// base64: the page sends the sound as text; "Engine" is the trait that gives .decode().
use base64::engine::general_purpose::STANDARD;
use base64::Engine;

// The longest recording we accept, in bytes (about 25 MB is the services' own limit; we stop earlier because a voice command is a few seconds).
const MAX_AUDIO_BYTES: usize = 10 * 1024 * 1024;

// One Whisper service: its short name (same as the key store), the address and the model name.
struct Service {
    // "groq" or "openai".
    id: &'static str,
    // Where we post the sound.
    url: &'static str,
    // Which model turns it into text.
    model: &'static str,
}

// The two services we support. Groq is very fast and cheap; OpenAI is the classic one.
const SERVICES: [Service; 2] = [
    Service { id: "groq", url: "https://api.groq.com/openai/v1/audio/transcriptions", model: "whisper-large-v3" },
    Service { id: "openai", url: "https://api.openai.com/v1/audio/transcriptions", model: "whisper-1" },
];

// The fixed line that separates the parts of the upload ("multipart/form-data"). It only has to be a text that never appears inside the sound.
const BOUNDARY: &str = "----IsletBoundary7f3a9c21d4e85b60";

// The longest hint we send, in characters (Groq accepts at most 896).
const MAX_HINT_CHARS: usize = 600;

// Build the hint: the command words and a plain list of names, so Whisper knows how to spell them. No "Open X." sentences: Whisper copied them and put "Open" in front of what was said. The playing song comes last (Whisper listens most to the end). Pure function, easy to test.
fn build_hint(apps: &[String], track: Option<(String, String)>) -> String {
    // Nothing to name: no hint.
    if apps.is_empty() && track.is_none() {
        return String::new();
    }
    // The first words: what people say to a computer.
    let start = "Voice commands: open, close, press, click, type, play, pause.";
    // The song part (empty when nothing is playing).
    let song = match track {
        Some((title, artist)) => format!(" Now playing: {title} by {artist}."),
        None => String::new(),
    };
    // How many characters are left for the app names.
    let room = MAX_HINT_CHARS.saturating_sub(start.chars().count() + song.chars().count() + 8);
    // Add app names one by one while they fit.
    let mut names = String::new();
    for app in apps {
        // Each name with a comma after it.
        let next = format!(" {app},");
        // Full: stop here.
        if names.chars().count() + next.chars().count() > room {
            break;
        }
        names.push_str(&next);
    }
    // The list part, only when a name fitted.
    let list = if names.is_empty() { String::new() } else { format!(" Names:{}.", names.trim_end_matches(',')) };
    // All parts, cut to the limit in case the song title is huge.
    format!("{start}{list}{song}").chars().take(MAX_HINT_CHARS).collect()
}

// The language to tell the service: a two letter code from Settings > Brain > Opensky > Language. "auto" or anything odd = none, and none while interpreting (two languages are spoken then).
fn spoken(language: Option<&str>, interpreting: bool) -> &str {
    let code = language.unwrap_or(""); // nothing sent = no language
    let good = code.len() == 2 && code.bytes().all(|b| b.is_ascii_lowercase()); // like "fr"
    if good && !interpreting { code } else { "" }
}

// Build the body of the upload: a "model" part, a "response_format" part and the "file" part with the sound. Pure function, easy to test.
fn build_multipart(model: &str, mime: &str, audio: &[u8], hint: &str, language: &str) -> Vec<u8> {
    // The body is bytes (the sound is not text).
    let mut body: Vec<u8> = Vec::with_capacity(audio.len() + 512);
    // Two simple text parts.
    for (name, value) in [("model", model), ("response_format", "json")] {
        body.extend_from_slice(format!("--{BOUNDARY}\r\nContent-Disposition: form-data; name=\"{name}\"\r\n\r\n{value}\r\n").as_bytes());
    }
    // The hint part, only when there is one (the services call it "prompt").
    if !hint.is_empty() {
        body.extend_from_slice(format!("--{BOUNDARY}\r\nContent-Disposition: form-data; name=\"prompt\"\r\n\r\n{hint}\r\n").as_bytes());
    }
    // The language part, only when the person chose one.
    if !language.is_empty() {
        body.extend_from_slice(format!("--{BOUNDARY}\r\nContent-Disposition: form-data; name=\"language\"\r\n\r\n{language}\r\n").as_bytes());
    }
    // The file part: the file name ends with the right ending so the service knows the format.
    let ending = if mime.contains("ogg") { "ogg" } else if mime.contains("mp4") { "mp4" } else if mime.contains("wav") { "wav" } else { "webm" };
    body.extend_from_slice(format!("--{BOUNDARY}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"speech.{ending}\"\r\nContent-Type: {mime}\r\n\r\n").as_bytes());
    // The sound itself.
    body.extend_from_slice(audio);
    // The closing line.
    body.extend_from_slice(format!("\r\n--{BOUNDARY}--\r\n").as_bytes());
    body
}

// Read the words out of the service's answer ({"text": "..."}). Gives an error text when the shape is wrong.
fn parse_text(answer: &str) -> Result<String, String> {
    // The answer is JSON.
    let value: Value = serde_json::from_str(answer).map_err(|_| "The speech service did not answer with JSON.".to_string())?;
    // The words, without spaces at the ends.
    Ok(value.get("text").and_then(|t| t.as_str()).unwrap_or("").trim().to_string())
}

// The page hands over the recording. Gives back the words (an empty text = nothing was understood) or a short error.
#[tauri::command]
pub async fn engine_transcribe(audio_base64: String, mime: String, service: String, hint: Option<bool>, language: Option<String>) -> Result<String, String> {
    // Waiting for the web belongs on a thread meant for waiting.
    tauri::async_runtime::spawn_blocking(move || -> Result<String, String> {
        // The chosen service (anything unknown falls back to Groq).
        let chosen = SERVICES.iter().find(|s| s.id == service).unwrap_or(&SERVICES[0]);
        // Turn the text back into sound bytes.
        let audio = STANDARD.decode(audio_base64.trim()).map_err(|_| "The recording was damaged.".to_string())?;
        // Nothing recorded, or far too much.
        if audio.is_empty() {
            return Err("The recording was empty.".to_string());
        }
        if audio.len() > MAX_AUDIO_BYTES {
            return Err("The recording was too long.".to_string());
        }
        // Offline: Parakeet on this PC (parakeet.rs), no key and no upload.
        if service == "parakeet" {
            return crate::parakeet::transcribe(&audio);
        }
        // The key (locked on disk, unlocked only here).
        let keys = crate::enginekeys::get_keys(chosen.id);
        if keys.is_empty() {
            return Err(format!("No {} key. Add it in Settings > Engine to use your voice.", chosen.id));
        }
        // Build and send the upload.
        // The names hint, only for voice commands (dictation sends none, so its text is not pushed towards app names).
        let words = if hint == Some(true) {
            // The names of the installed apps.
            let apps: Vec<String> = crate::picker::installed_apps().into_iter().map(|(name, _path)| name).collect();
            // The song that is playing now, if any (title and artist).
            let track = crate::media::playing_track().map(|(_app, title, artist)| (title, artist));
            build_hint(&apps, track)
        } else {
            String::new()
        };
        let code = spoken(language.as_deref(), crate::engine::interpreting()); // the person's language, if chosen
        let body = build_multipart(chosen.model, &mime, &audio, &words, code);
        // A key that is out of audio time or refused hands over to the next one.
        crate::engineapi::try_keys(&keys, |key| {
            let request = crate::engineapi::agent()
                .post(chosen.url)
                .set("Authorization", &format!("Bearer {key}"))
                .set("Content-Type", &format!("multipart/form-data; boundary={BOUNDARY}"));
            match request.send_bytes(&body) {
                // Worked: read the words.
                Ok(response) => parse_text(&response.into_string().map_err(|e| e.to_string())?),
                // The service answered with an error code.
                Err(ureq::Error::Status(code, response)) => {
                    let text = response.into_string().unwrap_or_default();
                    Err(format!("{} said HTTP {}: {}", chosen.id, code, crate::engineapi::short_error(&text)))
                }
                // No answer at all.
                Err(ureq::Error::Transport(t)) => Err(format!("Could not reach {}: {}", chosen.id, t)),
            }
        })
    })
    .await
    .map_err(|e| e.to_string())?
}

#[cfg(test)]
mod tests {
    // Use everything above.
    use super::*;

    // The upload has the model, the format, the file part with the sound inside, and the closing line.
    #[test]
    fn multipart_has_all_parts() {
        // Four fake sound bytes.
        let body = build_multipart("whisper-1", "audio/webm;codecs=opus", &[1, 2, 3, 4], "Open Discord.", "fr");
        assert!(text_of(&body).contains("name=\"language\"\r\n\r\nfr")); // the chosen language
        assert!(text_of(&body).contains("name=\"prompt\"\r\n\r\nOpen Discord."));
        // As text (lossy: the sound bytes may not be text, the rest is).
        let text = String::from_utf8_lossy(&body).to_string();
        assert!(text.contains("name=\"model\"\r\n\r\nwhisper-1"));
        assert!(text.contains("name=\"response_format\"\r\n\r\njson"));
        assert!(text.contains("filename=\"speech.webm\""));
        assert!(text.contains("Content-Type: audio/webm;codecs=opus"));
        assert!(text.ends_with(&format!("--{BOUNDARY}--\r\n")));
        // The four sound bytes sit in the body unchanged.
        assert!(body.windows(4).any(|w| w == [1, 2, 3, 4]));
    }

    // Only a real code is sent, and none while interpreting.
    #[test]
    fn language_is_sent_only_when_useful() {
        assert_eq!(spoken(Some("fr"), false), "fr"); // chosen
        assert_eq!(spoken(Some("auto"), false), ""); // the service guesses
        assert_eq!(spoken(Some("fr"), true), ""); // interpreter on
        assert_eq!(spoken(None, false), ""); // nothing sent
    }

    // The upload as text, for the check above.
    fn text_of(body: &[u8]) -> String {
        String::from_utf8_lossy(body).to_string()
    }

    // The hint ends with the song, and never passes the limit.
    #[test]
    fn hint_fits_and_ends_with_the_song() {
        // Far more apps than fit.
        let apps: Vec<String> = (0..200).map(|n| format!("App number {n}")).collect();
        let hint = build_hint(&apps, Some(("Song".to_string(), "Singer".to_string())));
        assert!(hint.chars().count() <= MAX_HINT_CHARS);
        assert!(hint.ends_with("Now playing: Song by Singer."));
        // No "Open ..." sentences.
        assert!(!hint.contains("Open App"));
        // Nothing to say = no hint.
        assert_eq!(build_hint(&[], None), "");
    }

    // The words are read out of a normal answer, and trimmed.
    #[test]
    fn reads_the_text() {
        assert_eq!(parse_text("{\"text\": \" open spotify \"}").unwrap(), "open spotify");
        // A missing text is an empty text (nothing understood).
        assert_eq!(parse_text("{}").unwrap(), "");
        // Not JSON is an error.
        assert!(parse_text("oops").is_err());
    }
}