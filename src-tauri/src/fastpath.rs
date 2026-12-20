// fastpath.rs: THE FAST PATH (task 103, step E7). Plain commands like "pause", "next song", "volume 40" or "mute" do NOT need an AI model: they are recognised here by simple word lists and run at once, free and instant (no internet, no waiting). Anything that does not match EXACTLY goes to the model as usual.
// Words are matched after a cleaning: lower case, punctuation gone, little filler words ("please", "the", "can you" ...) removed. English and French are understood here; any other language simply goes to the model.
// The match must cover the WHOLE sentence. "pause the music in 10 minutes" is not a fast command, so the model handles it.

// JSON values for the tool arguments.
use serde_json::{json, Value};

// What a fast command does. Each one maps to a tool in enginetools.rs (to_call).
#[derive(Clone, Debug, PartialEq)]
pub enum Fast {
    // play / pause / next / previous on the playing app.
    Media(&'static str),
    // Mute (true) or unmute (false).
    Mute(bool),
    // Volume to an exact percent.
    VolumeSet(f64),
    // Volume louder / quieter by this many points.
    VolumeChange(f64),
    // Brightness to an exact percent.
    BrightnessSet(f64),
    // Brightness brighter / dimmer by this many points.
    BrightnessChange(f64),
    // "Undo that": take the last thing back (engineundo.rs).
    Undo,
}

// Split a sentence into clean lower-case words: letters and digits stay (accents too), everything else is a space.
pub fn normalize(text: &str) -> Vec<String> {
    text.to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(|w| w.to_string()).collect()
}

// Little words that carry no meaning for a command. They are dropped before matching.
const FILLER: [&str; 31] = [
    "please", "hey", "islet", "can", "could", "would", "you", "for", "me", "the", "my", "a", "now", "just", "s", "il", "te", "vous", "plait", "plaît", "stp", "svp", "merci", "la", "le", "les", "l", "est", "ce", "que", "tu",
];

// The phrase lists. A phrase is the cleaned words joined by one space.
const PAUSE: [&str; 11] = ["pause", "pause music", "pause song", "pause it", "stop", "stop music", "stop song", "stop playing", "mets en pause", "met en pause", "mets pause"];
const PLAY: [&str; 14] = ["play", "play music", "play song", "resume", "resume music", "resume playing", "continue", "joue", "joue musique", "lecture", "reprends", "reprendre", "mets musique", "lance musique"];
// "Undo that" and its friends.
const UNDO: [&str; 12] = ["undo", "undo that", "undo it", "undo this", "never mind", "nevermind", "revert", "revert that", "put it back", "annule", "annule ca", "annuler"];
const NEXT: [&str; 13] = ["next", "next song", "next track", "skip", "skip song", "skip track", "skip this song", "skip this track", "suivant", "chanson suivante", "morceau suivant", "musique suivante", "passe"];
const PREVIOUS: [&str; 10] = ["previous", "previous song", "previous track", "last song", "last track", "go back", "précédent", "chanson précédente", "morceau précédent", "musique précédente"];
const MUTE: [&str; 8] = ["mute", "mute sound", "mute volume", "mute audio", "coupe son", "mets en sourdine", "sourdine", "silence"];
const UNMUTE: [&str; 7] = ["unmute", "unmute sound", "unmute volume", "unmute audio", "remets son", "remet son", "réactive son"];
const VOLUME_UP: [&str; 14] = ["volume up", "turn up", "turn it up", "turn volume up", "turn up volume", "louder", "increase volume", "raise volume", "volume plus", "monte son", "monte volume", "augmente son", "augmente volume", "plus fort"];
const VOLUME_DOWN: [&str; 14] = ["volume down", "turn down", "turn it down", "turn volume down", "turn down volume", "quieter", "lower volume", "decrease volume", "reduce volume", "volume moins", "baisse son", "baisse volume", "diminue son", "moins fort"];
const BRIGHT_UP: [&str; 7] = ["brightness up", "increase brightness", "raise brightness", "brighter", "luminosité plus", "augmente luminosité", "plus lumineux"];
const BRIGHT_DOWN: [&str; 7] = ["brightness down", "decrease brightness", "lower brightness", "reduce brightness", "dimmer", "baisse luminosité", "diminue luminosité"];

// The little words allowed around a number in "volume to 40" / "mets le son à 40 pour cent".
const LEVEL_WORDS: [&str; 18] = ["set", "to", "at", "percent", "pour", "cent", "pourcent", "mets", "met", "règle", "regle", "à", "a", "sur", "turn", "change", "make", "it"];
// Words that say the number is about the volume, and words that say it is about the brightness.
const VOLUME_WORDS: [&str; 3] = ["volume", "son", "sound"];
const BRIGHT_WORDS: [&str; 3] = ["brightness", "luminosité", "luminosite"];

// Is the phrase in the list?
fn has(list: &[&str], phrase: &str) -> bool {
    list.iter().any(|p| *p == phrase)
}

// Recognise a fast command, or None (= ask the model). Pure function: easy to test.
pub fn parse(text: &str) -> Option<Fast> {
    // Clean words, without the filler.
    let words: Vec<String> = normalize(text).into_iter().filter(|w| !FILLER.contains(&w.as_str())).collect();
    // Nothing left, or a long sentence: not a fast command.
    if words.is_empty() || words.len() > 6 {
        return None;
    }
    // The phrase to look up.
    let phrase = words.join(" ");
    // Undo.
    if has(&UNDO, &phrase) {
        return Some(Fast::Undo);
    }
    // Music.
    if has(&PAUSE, &phrase) {
        return Some(Fast::Media("pause"));
    }
    if has(&PLAY, &phrase) {
        return Some(Fast::Media("play"));
    }
    if has(&NEXT, &phrase) {
        return Some(Fast::Media("next"));
    }
    if has(&PREVIOUS, &phrase) {
        return Some(Fast::Media("previous"));
    }
    // Sound.
    if has(&MUTE, &phrase) {
        return Some(Fast::Mute(true));
    }
    if has(&UNMUTE, &phrase) {
        return Some(Fast::Mute(false));
    }
    if has(&VOLUME_UP, &phrase) {
        return Some(Fast::VolumeChange(10.0));
    }
    if has(&VOLUME_DOWN, &phrase) {
        return Some(Fast::VolumeChange(-10.0));
    }
    // Screen.
    if has(&BRIGHT_UP, &phrase) {
        return Some(Fast::BrightnessChange(10.0));
    }
    if has(&BRIGHT_DOWN, &phrase) {
        return Some(Fast::BrightnessChange(-10.0));
    }
    // A level: exactly one number (0 to 100), one keyword (volume or brightness) and only small connecting words.
    let numbers: Vec<&String> = words.iter().filter(|w| w.len() <= 3 && w.chars().all(|c| c.is_ascii_digit())).collect();
    if numbers.len() == 1 {
        // The number.
        let value: f64 = numbers[0].parse().ok()?;
        if value > 100.0 {
            return None;
        }
        // Everything that is not the number must be a keyword or a connecting word.
        let rest: Vec<&String> = words.iter().filter(|w| *w != numbers[0]).collect();
        let is_volume = rest.iter().any(|w| VOLUME_WORDS.contains(&w.as_str()));
        let is_bright = rest.iter().any(|w| BRIGHT_WORDS.contains(&w.as_str()));
        let only_known = rest.iter().all(|w| LEVEL_WORDS.contains(&w.as_str()) || VOLUME_WORDS.contains(&w.as_str()) || BRIGHT_WORDS.contains(&w.as_str()));
        if only_known && is_volume && !is_bright {
            return Some(Fast::VolumeSet(value));
        }
        if only_known && is_bright && !is_volume {
            return Some(Fast::BrightnessSet(value));
        }
    }
    None
}

// The tool (name and arguments) that runs a fast command.
pub fn to_call(fast: &Fast) -> (&'static str, Value) {
    match fast {
        Fast::Media(action) => ("media", json!({ "action": action })),
        Fast::Mute(on) => ("mute", json!({ "on": on })),
        Fast::VolumeSet(p) => ("volume_set", json!({ "percent": p })),
        Fast::VolumeChange(d) => ("volume_change", json!({ "delta": d })),
        Fast::BrightnessSet(p) => ("brightness_set", json!({ "percent": p })),
        Fast::BrightnessChange(d) => ("brightness_change", json!({ "delta": d })),
        Fast::Undo => ("undo_that", json!({})),
    }
}

#[cfg(test)]
mod tests {
    // Use everything above.
    use super::*;

    // Plain music commands, with capitals, punctuation and filler.
    #[test]
    fn undo_commands() {
        assert_eq!(parse("Undo that"), Some(Fast::Undo));
        assert_eq!(parse("never mind"), Some(Fast::Undo));
        assert_eq!(to_call(&Fast::Undo).0, "undo_that");
    }

    // Plain music commands (second group).
    #[test]
    fn music_commands() {
        assert_eq!(parse("Pause."), Some(Fast::Media("pause")));
        assert_eq!(parse("Can you please pause the music?"), Some(Fast::Media("pause")));
        assert_eq!(parse("play"), Some(Fast::Media("play")));
        assert_eq!(parse("Next song!"), Some(Fast::Media("next")));
        assert_eq!(parse("skip this track"), Some(Fast::Media("next")));
        assert_eq!(parse("previous track"), Some(Fast::Media("previous")));
        // French.
        assert_eq!(parse("Mets en pause, s'il te plaît."), Some(Fast::Media("pause")));
        assert_eq!(parse("Chanson suivante"), Some(Fast::Media("next")));
    }

    // Sound and screen.
    #[test]
    fn sound_and_screen() {
        assert_eq!(parse("Mute."), Some(Fast::Mute(true)));
        assert_eq!(parse("unmute the sound"), Some(Fast::Mute(false)));
        assert_eq!(parse("Louder"), Some(Fast::VolumeChange(10.0)));
        assert_eq!(parse("turn it down"), Some(Fast::VolumeChange(-10.0)));
        assert_eq!(parse("baisse le son"), Some(Fast::VolumeChange(-10.0)));
        assert_eq!(parse("brightness up"), Some(Fast::BrightnessChange(10.0)));
        assert_eq!(parse("dimmer"), Some(Fast::BrightnessChange(-10.0)));
    }

    // Exact levels, in English and French.
    #[test]
    fn levels() {
        assert_eq!(parse("Set volume to 40%"), Some(Fast::VolumeSet(40.0)));
        assert_eq!(parse("volume 75"), Some(Fast::VolumeSet(75.0)));
        assert_eq!(parse("Mets le son à 30 pour cent"), Some(Fast::VolumeSet(30.0)));
        assert_eq!(parse("brightness 50 percent"), Some(Fast::BrightnessSet(50.0)));
        assert_eq!(parse("règle la luminosité à 20"), Some(Fast::BrightnessSet(20.0)));
    }

    // Anything else goes to the model.
    #[test]
    fn everything_else_is_not_fast() {
        assert_eq!(parse("pause the music in ten minutes"), None);
        assert_eq!(parse("what time is it"), None);
        assert_eq!(parse("volume 150"), None);
        assert_eq!(parse("play some jazz"), None);
        assert_eq!(parse("open spotify"), None);
        assert_eq!(parse(""), None);
        assert_eq!(parse("volume and brightness 40"), None);
    }

    // A fast command turns into the right tool call.
    #[test]
    fn maps_to_tools() {
        assert_eq!(to_call(&Fast::Media("next")), ("media", json!({ "action": "next" })));
        assert_eq!(to_call(&Fast::VolumeSet(40.0)), ("volume_set", json!({ "percent": 40.0 })));
    }
}