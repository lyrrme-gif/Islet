// The checks of Opensky's app/local-services.js on sound clips and on what Whisper wrote.
// Left to port: the request to Whisper itself and the choice between two readings.

use serde_json::Value; // Whisper's JSON answer

const HEADER: usize = 44; // bytes before the samples in a WAV file
const SHORT_WINDOW: usize = 512; // Small's short window: 10.24 seconds
const FULL_WINDOW: usize = 1500; // 30 seconds, 20 ms per position

// A little-endian number of 2 or 4 bytes inside the file.
fn number(audio: &[u8], at: usize, size: usize) -> u64 {
    audio[at..at + size].iter().rev().fold(0, |all, &byte| all * 256 + byte as u64) // last byte counts most
}

// How many 30 second parts Whisper will read. At least one.
pub fn parts(audio: &[u8]) -> u64 {
    if audio.len() <= HEADER {
        return 1; // no sound
    }
    let per_part = number(audio, 28, 4) * 30; // bytes per second times 30
    if per_part == 0 {
        return 1; // broken header
    }
    ((audio.len() - HEADER) as u64).div_ceil(per_part) // round up
}

// True for the sound our own microphone code sends: 16 kHz, mono, 16 bit.
pub fn our_sound(audio: &[u8]) -> bool {
    audio.len() > HEADER
        && &audio[0..4] == b"RIFF" // a WAV file
        && &audio[8..16] == b"WAVEfmt "
        && number(audio, 16, 4) == 16 // plain header
        && number(audio, 20, 2) == 1 // not compressed
        && number(audio, 22, 2) == 1 // one channel
        && number(audio, 24, 4) == 16000 // samples per second
        && number(audio, 34, 2) == 16 // bits per sample
        && &audio[36..40] == b"data"
        && number(audio, 40, 4) as usize == audio.len() - HEADER // all of it is there
}

// The length of our clip in Whisper's positions of 20 ms.
pub fn speech_positions(audio: &[u8]) -> Option<usize> {
    our_sound(audio).then(|| (audio.len() - HEADER).div_ceil(640)) // 640 bytes = 20 ms
}

// True when no 40 ms piece looks like a voice: neighbouring samples never move together.
pub fn only_hiss(audio: &[u8]) -> bool {
    let piece = 2 * 640; // bytes in 40 ms
    if audio.len() < HEADER + piece || audio.len() % 2 != 0 {
        return false; // too short to judge
    }
    (HEADER..audio.len()).step_by(piece).all(|start| {
        let end = (start + piece).min(audio.len()); // the last piece reaches back
        let (mut energy, mut product, mut previous) = (0f64, 0f64, 0f64); // running sums
        for pair in audio[end - piece..end].chunks_exact(2) {
            let sample = i16::from_le_bytes([pair[0], pair[1]]) as f64; // one sample
            energy += sample * sample; // loudness
            product += previous * sample; // likeness to the one before
            previous = sample;
        }
        product.abs() <= 0.3 * energy // hardly alike = hiss
    })
}

// A shorter window to answer sooner, or None for the full one.
pub fn speech_window(small_model: bool, inference_ms: Option<f64>, frames: usize) -> Option<usize> {
    if frames == 0 {
        return None; // unknown length
    }
    if small_model && (40..=256).contains(&frames) {
        return Some(SHORT_WINDOW); // a short command
    }
    if !inference_ms.is_some_and(|ms| ms >= 300.0) {
        return None; // fast enough as it is
    }
    let positions = (frames + 512).max(1024); // room for padding
    (positions < FULL_WINDOW).then_some(positions)
}

// One line, single spaces.
pub fn plain(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

// All the word pieces of a detailed answer. None when a part has none or a score is bad.
fn tokens(data: &Value) -> Option<Vec<(&str, f64)>> {
    let mut all = Vec::new(); // word and score
    for part in data["segments"].as_array()? {
        for token in part["words"].as_array()? {
            let odd = token["probability"].as_f64().filter(|p| (0.0..=1.0).contains(p))?; // 0 to 1
            all.push((token["word"].as_str()?, odd));
        }
    }
    Some(all)
}

// A "type ..." request with a word Whisper was unsure of: worth a second look.
pub fn doubtful_typing(text: &str, data: &Value) -> bool {
    let Some(all) = tokens(data) else { return false }; // no scores
    let joined: String = all.iter().map(|(word, _)| *word).collect(); // the words put together
    if plain(&joined) != plain(text) {
        return false; // the scores are not about this text
    }
    let words: Vec<_> = all.iter().filter(|(word, _)| word.chars().any(char::is_alphanumeric)).collect(); // no lone punctuation
    words.len() >= 2
        && words[0].0.trim().eq_ignore_ascii_case("type")
        && words.iter().enumerate().any(|(i, (_, odd))| *odd < if i == 0 { 0.1 } else { 0.3 }) // one weak word
}

// How sure Whisper was: the mean log of its scores. Only to compare two readings.
pub fn sureness(data: &Value) -> Option<f64> {
    let all = tokens(data).filter(|all| !all.is_empty())?;
    Some(all.iter().map(|(_, odd)| odd.max(1e-4).ln()).sum::<f64>() / all.len() as f64)
}

// The most likely language. This computer's own count ten times, English three times.
pub fn likeliest(odds: &Value, own: &[&str]) -> Option<String> {
    let (mut best, mut most) = (None, 0.0); // winner so far
    for (token, odd) in odds.as_object()? {
        let weight = if token == "en" { 3.0 } else if own.contains(&token.as_str()) { 10.0 } else { 1.0 };
        let score = odd.as_f64().unwrap_or(0.0) * weight;
        if score > most {
            (best, most) = (Some(token.clone()), score); // new winner
        }
    }
    best
}

// The items of a comma list, without quotes and full stops, in several scripts.
fn listed(text: &str) -> Vec<String> {
    let bare: String = text.chars().filter(|c| !"\u{300c}\u{300d}.\u{3002}\u{964}".contains(*c)).collect();
    bare.split([',', '\u{3001}', '\u{ff0c}', '\u{60c}']).map(|item| item.trim().to_string()).collect()
}

// What Whisper writes for noise: a sound label, music, subtitles or a video goodbye.
fn noise(text: &str) -> bool {
    let lower = text.to_lowercase();
    let around = |a: char, b: char| lower.len() > 1 && lower.starts_with(a) && lower.ends_with(b); // wrapped
    let subtitles = lower.strip_prefix("\u{5b57}\u{5e55}").is_some_and(|rest| {
        rest.split(char::is_whitespace).next().is_some_and(|first| first.contains([':', '\u{ff1a}'])) // a credit line
    });
    around('[', ']') || around('(', ')') || around('*', '*') || lower.starts_with('\u{266a}') || subtitles
        || ["you", "thank you", "thanks for watching"].contains(&lower.as_str())
}

// True when the transcript holds no request: noise, or just words from the hint list.
pub fn wordless(text: &str, hint: Option<&str>) -> bool {
    if noise(text) {
        return true;
    }
    let items = listed(text);
    let words = hint.map(listed).unwrap_or_default();
    items.len() > 2 && items.iter().all(|item| words.contains(item))
}

// Did a second reading hear roughly the same? `in_script` tells if a letter is of the expected script.
pub fn heard_again(text: &str, again: &str, in_script: impl Fn(char) -> bool) -> bool {
    if again.is_empty() || !again.chars().any(in_script) {
        return !again.is_empty(); // another script still counts as heard
    }
    let letters = |t: &str| t.to_lowercase().chars().filter(|c| c.is_alphanumeric()).collect::<Vec<_>>();
    let mut rest = letters(again);
    let first = letters(text);
    let most = first.len().max(rest.len());
    let mut same = 0; // letters found in both
    for letter in first {
        if let Some(at) = rest.iter().position(|&c| c == letter) {
            rest.remove(at); // use each once
            same += 1;
        }
    }
    same as f64 > most as f64 * 0.2 // a noise shares next to nothing
}

#[cfg(test)] // only built for tests
mod tests {
    use super::*; // the functions above
    use serde_json::json; // short way to write JSON

    // A clip like our microphone's, with the given samples.
    fn clip(samples: &[i16]) -> Vec<u8> {
        let size = samples.len() as u32 * 2; // bytes of sound
        let mut out = b"RIFF\0\0\0\0WAVEfmt ".to_vec();
        for value in [16u32, 0x0001_0001, 16000, 32000, 0x0010_0002] {
            out.extend(value.to_le_bytes()); // header fields
        }
        out.extend(b"data");
        out.extend(size.to_le_bytes());
        out.extend(samples.iter().flat_map(|s| s.to_le_bytes()));
        out
    }

    // Length, shape and hiss of a clip.
    #[test]
    fn reads_clips() {
        let flat = clip(&[1000; 640]); // neighbours alike
        let jumpy: Vec<i16> = [1000, 0, -1000, 0].repeat(160); // neighbours unrelated
        assert!(our_sound(&flat));
        assert_eq!((parts(&flat), speech_positions(&flat)), (1, Some(2)));
        assert!(!only_hiss(&flat) && only_hiss(&clip(&jumpy)));
        assert_eq!(speech_window(true, None, 100), Some(512));
        assert_eq!(speech_window(false, Some(400.0), 100), Some(1024));
    }

    // Noise and doubtful words.
    #[test]
    fn judges_transcripts() {
        assert!(wordless("[Music]", None) && wordless("Thank you", None));
        assert!(wordless("Chrome, tab, window", Some("Chrome, tab, window.")));
        assert!(!wordless("open Chrome", Some("Chrome, tab")));
        let data = json!({"segments": [{"words": [{"word": "type", "probability": 0.9}, {"word": " hi", "probability": 0.2}]}]});
        assert!(doubtful_typing("type hi", &data) && sureness(&data).is_some());
        assert_eq!(likeliest(&json!({"en": 0.2, "fr": 0.1}), &["fr"]), Some("fr".to_string()));
        assert!(heard_again("abc", "abd", |_| true) && !heard_again("abc", "xyz", |_| true));
    }
}