// skylanguages.rs: tidies what was said, and knows a few commands in many languages. A Rust translation of part of Opensky's app/languages.js, MIT, licence notice in THIRD_PARTY.md.
// Holds: the clean-up helpers, the quick commands, the language list for Settings, the reply-language instruction, the "stop" words and the "Hey Opensky" helpers.
// The language names (skylanguage_names.json: code, English name, own name) were written once with Node's Intl.DisplayNames, sorted by English name.

use crate::skycommands::Step; // the kinds of command
use regex::Regex; // text patterns
use std::collections::{HashMap, HashSet}; // lookup tables
use std::sync::LazyLock; // build something once, the first time it is needed
use unicode_normalization::UnicodeNormalization; // write accented letters one way

// The language codes the speech model knows.
const WHISPER_CODES: &str = "af am ar as az ba be bg bn bo br bs ca cs cy da de el en es et eu fa fi fr gl gu ha haw he hi hr ht hu hy id is it ja jw ka kk km kn ko la lb ln lo lt lv mg mi mk ml mn mr ms mt my ne nl nn no oc pa pl ps pt ro ru sa sd si sk sl sn so sq sr su sv sw ta te tg th tk tl tr tt uk ur uz vi yi yo zh fo";
// Codes that other models know.
const OTHER_CODES: &str = "ab ace ak ast awa az-Arab bal ban bem bho bm brx ckb co cv doi dyo dv dz ee eo ff fil fon fy ga gd gom gsw hil hmn ig ilo jv kab kam kg ki kok kr ks ku ky lg lu lua luo mai mni mos nd nds new nso ny om or os pcm raj rn rw sat sc scn se sg ss st syr ti tn ts ug ve wal wo xh yue za zgh zu zh-Hans zh-Hant pt-BR pt-PT sr-Latn pa-Arab nb";

// Opensky's phrasebook, copied as it is (skyphrases.json sits next to this file).
static PHRASES: LazyLock<serde_json::Map<String, serde_json::Value>> =
    LazyLock::new(|| serde_json::from_str(include_str!("skyphrases.json")).expect("skyphrases.json is valid"));
// Punctuation at the end, in many writing systems.
static TRAILING: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[。.!！?？؟۔।።]+$").unwrap());
// "Hey Opensky," at the start.
static GREETING: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^(?:hey,?\s+)?open\s*sky[,.!]?\s+").unwrap());
// "Can you" at the start.
static CAN_YOU: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^(?:please,?\s+)?(?:can|could)\s+you\s+").unwrap());
// "Please" at the start.
static PLEASE_FIRST: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^please,?\s+").unwrap());
// "Please" at the end.
static PLEASE_LAST: LazyLock<Regex> = LazyLock::new(|| Regex::new(r",? please$").unwrap());

// Cut the punctuation off the end.
pub fn without_trailing_punctuation(text: &str) -> String {
    TRAILING.replace(text, "").into_owned()
}

// Cut the polite words off the start. Capitals in the rest are kept.
pub fn without_command_prefix(input: &str) -> String {
    let text = GREETING.replace(input, ""); // the greeting
    let text = CAN_YOU.replace(&text, ""); // then "can you"
    PLEASE_FIRST.replace(&text, "").into_owned() // then "please"
}

// What was said, in small letters, without punctuation and polite words.
pub fn spoken(input: &str) -> String {
    let text = without_trailing_punctuation(&input.trim().to_lowercase()); // small letters, no end marks
    let text = text.split_whitespace().collect::<Vec<_>>().join(" "); // one space between words
    PLEASE_LAST.replace(&without_command_prefix(&text), "").into_owned() // no polite words
}

// One way to write a phrase, so two spellings of it match.
fn normalize(text: &str) -> String {
    let lower = text.nfc().collect::<String>().to_lowercase().replace('’', "'"); // same letters, same case, same apostrophe
    let bare: String = lower.chars().filter(|c| !matches!(c, '\u{064B}'..='\u{0652}' | '\u{0640}')).collect(); // drop Arabic vowel marks and stretching
    sentence(&bare) // one space between words, no marks at the ends
}

// The phrasebook row a language code reads its shortcuts from, if it has one.
fn shortcut_language(id: &str) -> Option<&str> {
    if id == "zh-Hant" || id == "zh-Hans" {
        return Some("zh"); // both Chinese scripts share the shortcuts
    }
    if PHRASES.contains_key(id) {
        return Some(id); // its own row
    }
    (id == "pt-PT").then_some("pt") // European Portuguese uses the Portuguese row
}

// Every quick phrase: what it does, and which languages have it.
static SHORTCUTS: LazyLock<HashMap<String, (&'static str, HashSet<&'static str>)>> = LazyLock::new(|| {
    let mut all: HashMap<String, (&'static str, HashSet<&'static str>)> = HashMap::new(); // the table
    for (code, row) in PHRASES.iter() {
        for command in ["up", "down", "calculator", "browser"] {
            // A row holds one phrase or a list of them.
            let texts: Vec<&str> = match &row[command] {
                serde_json::Value::Array(list) => list.iter().filter_map(|v| v.as_str()).collect(),
                one => one.as_str().into_iter().collect(),
            };
            for text in texts {
                let entry = all.entry(normalize(text)).or_insert_with(|| (command, HashSet::new())); // new or known phrase
                entry.1.extend(shortcut_language(code)); // remember the language
            }
        }
    }
    all
});

// A whole phrase from the phrasebook ("open the browser" in any language), or nothing.
pub fn quick_command(text: &str, language: &str) -> Option<Step> {
    let (command, languages) = SHORTCUTS.get(&normalize(text))?; // the whole phrase must match
    let known = language_code(language) != "auto"; // a code we support; others count as "auto"
    if known && !shortcut_language(language).is_some_and(|id| languages.contains(id)) && !languages.contains("en") {
        return None; // another language's phrase
    }
    Some(match *command {
        "up" => Step::Scroll(-600),
        "down" => Step::Scroll(600),
        other => Step::Open(other.to_string()), // calculator or browser
    })
}

// One space between words, no end marks, no Spanish opening mark.
fn sentence(text: &str) -> String {
    let one_line = text.split_whitespace().collect::<Vec<_>>().join(" "); // one space between words
    let cut = without_trailing_punctuation(&one_line); // no end marks
    cut.trim_start().trim_start_matches('¡').trim().to_string() // no Spanish opening mark
}

// Only a code we know gets through; anything else is "auto". So a saved setting can never become an instruction.
pub fn language_code(value: &str) -> &str {
    let mut codes = WHISPER_CODES.split(' ').chain(OTHER_CODES.split(' ')); // every code
    if codes.any(|code| code == value) && !["tl", "jw", "no"].contains(&value) { value } else { "auto" } // old spellings are not offered
}

// The code to give the speech model. None means it does not know this language.
pub fn whisper_language(value: &str) -> Option<&str> {
    let id = language_code(value); // a checked code
    if id == "auto" {
        return Some("auto"); // let it guess
    }
    let base = id.split('-').next().unwrap_or(id); // "zh-Hant" -> "zh"
    // Codes the speech model spells differently.
    let token = match base { "fil" => "tl", "jv" => "jw", "nb" => "no", other => other };
    WHISPER_CODES.split(' ').any(|code| code == token).then_some(token) // only if it knows it
}

// Every language: code, English name, own name. Sorted by English name.
static NAMES: LazyLock<Vec<(String, String, String)>> =
    LazyLock::new(|| serde_json::from_str(include_str!("skylanguage_names.json")).expect("skylanguage_names.json is valid"));

// The line that tells the model which language to answer in.
pub fn language_instructions(value: &str) -> String {
    let id = language_code(value); // a checked code
    let name = NAMES.iter().find(|row| row.0 == id).map_or(id, |row| row.1.as_str()); // its English name
    let rule = if id == "auto" {
        "Reply in the language of the latest spoken or typed request, regardless of the screen language.".to_string()
    } else {
        format!("Expect spoken and typed requests in {name} and reply in {name}.")
    };
    format!("{rule} Honor explicit language requests. Preserve literal text, names and UI labels. Keep tool names, parameters, app IDs and shortcut keys unchanged.")
}

// The phrasebook row with this language's own words, if it has one.
fn phrase_id(id: &str) -> Option<&str> {
    if PHRASES.contains_key(id) {
        return Some(id); // its own row
    }
    match id { "zh-Hans" => Some("zh"), "pt-PT" => Some("pt"), _ => None } // close relatives
}

// One language as a picker shows it.
pub struct Language {
    pub id: &'static str, // the code
    pub label: &'static str, // English name
    pub native: &'static str, // own name
    pub whisper: bool, // the speech model knows it
    pub examples: Option<[String; 4]>, // scroll down, scroll up, calculator, browser
    pub status: Option<[String; 3]>, // listening, working, done
}

// The whole list for a language picker.
pub fn language_catalog() -> Vec<Language> {
    NAMES.iter().map(|(id, label, native)| {
        let row = phrase_id(id).and_then(|key| PHRASES.get(key)); // its words
        // A field holds one phrase or a list; show the first.
        let first = |value: &serde_json::Value| value.as_array().map_or(value, |list| &list[0]).as_str().unwrap_or_default().to_string();
        Language {
            id,
            label,
            native,
            whisper: whisper_language(id).is_some(),
            examples: row.map(|r| ["down", "up", "calculator", "browser"].map(|key| first(&r[key]))),
            status: row.map(|r| ["listening", "working", "done"].map(|key| first(&r[key]))),
        }
    }).collect()
}

// How "stop" words are compared: same letters, same case, same apostrophe, no marks at the ends.
fn stop_text(text: &str) -> String {
    sentence(&text.nfc().collect::<String>().to_lowercase().replace('’', "'"))
}

// Every "stop" phrase of the phrasebook. It leaves out words that also mean "close it".
static STOPS: LazyLock<HashSet<String>> = LazyLock::new(|| {
    PHRASES.values().flat_map(|row| {
        let stop = &row["stop"]; // one phrase or a list
        stop.as_array().cloned().unwrap_or_else(|| vec![stop.clone()])
    }).filter_map(|v| v.as_str().map(stop_text)).collect()
});

// Somebody in a hurry says it more than once: "stop, stop, stop" becomes "stop".
fn once(text: &str) -> &str {
    static BETWEEN: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[\s\p{P}]+").unwrap()); // spaces and marks between repeats
    if !text.starts_with(char::is_alphabetic) {
        return text; // nothing to repeat
    }
    for (end, _) in text.char_indices().skip(1) {
        let first = &text[..end]; // try the shortest beginning first
        if !text.ends_with(first) {
            continue; // cheap check: a repeated text also ends with it
        }
        let mut rest = &text[end..]; // what follows
        loop {
            let gap = BETWEEN.find(rest).map_or(0, |m| m.end()); // skip spaces and marks
            match rest[gap..].strip_prefix(first) {
                Some("") => return first, // only repeats: one is enough
                Some(more) => rest = more, // one more repeat
                None => break, // something else follows
            }
        }
    }
    text
}

// Is the whole of what was said a "stop", in any language?
pub fn spoken_stop(text: &str) -> bool {
    let said = stop_text(&spoken(text)); // no polite words
    STOPS.contains(once(&said))
}

// "Stop" ends the work. "Stop listening" ends listening too.
pub fn stops_listening(text: &str) -> bool {
    static LISTENING: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)listening|듣기|聆[听聽]").unwrap()); // the word for listening
    spoken_stop(text) && LISTENING.is_match(text)
}

// Is it about the helper's own settings, not the computer's? The speech model writes the name many ways.
pub fn settings_command(text: &str) -> bool {
    static SETTINGS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(?:hey )?(?:open |show )?open[ -]?s[kp]e?ys? settings?$|^(?:open|show(?: me)?|change) your settings$|^(?:open ?sky|오픈 ?스카이) ?설정(?: ?열어(?: ?줘)?)?$|^(?:打开|打開|開啟)? ?open ?sky ?的? ?(?:设置|設定)$").unwrap());
    let plain = text.nfkc().collect::<String>().to_lowercase().replace(['’', '\'', ','], ""); // one way to write it
    SETTINGS.is_match(without_trailing_punctuation(&plain).trim())
}

// Ways to say "Done" that add nothing.
static DONE_WORDS: LazyLock<HashSet<String>> = LazyLock::new(|| {
    let mut all: HashSet<String> = PHRASES.values().filter_map(|row| row["done"].as_str().map(normalize)).collect(); // from the phrasebook
    all.extend([
        "all done", "all set", "it's done", "that's done", "finished", "completed", "ok", "okay", "hecho", "feito", "c'est fait", "fertig",
        "gedaan", "zrobione", "сделано", "完了しました", "完了です", "완료했습니다", "완료되었습니다", "已完成", "完成了",
    ].map(normalize));
    all
});

// Is a model's answer only "Done", or just the step the person already watched?
pub fn nothing_to_add(text: &str) -> bool {
    static DID_STEP: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(?:i(?:'ve| have)? )?(?:just )?(?:opened|closed|clicked|pressed|scrolled|typed|switched|moved|minimized|maximized|started|stopped)(?: [\p{L}\p{M}'-]+){0,4}$").unwrap());
    let words = normalize(text); // one way to write it
    !text.contains(['?', '？', '؟']) && (DONE_WORDS.contains(&words) || DID_STEP.is_match(&words))
}

// What followed "Hey Opensky", or nothing if it did not start with that.
// In a noisy room, or with an accent, it reads as "They open sky" or "He opens sky".
pub fn after_name(text: &str) -> Option<&str> {
    // Group 1 is the name; it must not run on into another letter or number.
    static NAME: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^([^A-Za-z0-9_]*(?:t?hey|hay|hi|he|here|k|key|ok(?:ay)?|pay|say|stay|take)[^A-Za-z0-9_]+open(?:s|ed)?[ -]?sk(?:y|ies))(?:$|[^\p{L}\p{N}])").unwrap());
    static LEADING: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[\s\p{P}]+").unwrap()); // marks before the request
    let end = NAME.captures(text)?.get(1)?.end(); // where the name stops
    let rest = &text[end..];
    Some(&rest[LEADING.find(rest).map_or(0, |m| m.end())..])
}

// Close enough to the name for a second listen. A sound label like "(water splashing)" is not.
pub fn almost_name(text: &str) -> bool {
    static OPEN: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^[^\p{L}(\[]*(?:\p{L}{1,5}[^A-Za-z0-9_]+)?opens?[^A-Za-z0-9_]*[sckg5]").unwrap()); // "open s..."
    static SKY: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^[^\p{L}(\[]*\p{L}[^(\[]{0,15}?(?:(?:(?-u:\b)|open)(?:s[ckpt]|5)|n[^A-Za-z0-9_]?s[ak])").unwrap()); // "... sk..."
    OPEN.is_match(text) || SKY.is_match(text)
}

// The name and nothing else.
pub fn only_name(text: &str) -> bool {
    static ONLY: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^[^A-Za-z0-9_]*(?:hey|hi|ok(?:ay)?)[^A-Za-z0-9_]+open[ -]?sky[^A-Za-z0-9_]*$").unwrap());
    ONLY.is_match(text)
}

// Every phrase of the phrasebook must work, in "auto" and in its own language.
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_phrase_works() {
        for (code, row) in PHRASES.iter() {
            for (command, wanted) in [("up", Step::Scroll(-600)), ("down", Step::Scroll(600)), ("calculator", Step::Open("calculator".into())), ("browser", Step::Open("browser".into()))] {
                // One phrase or a list of them.
                let texts = row[command].as_array().cloned().unwrap_or_else(|| vec![row[command].clone()]);
                for text in texts.iter().filter_map(|v| v.as_str()) {
                    for language in ["auto", code.as_str()] {
                        assert_eq!(crate::skycommands::local(text, language), Some(wanted.clone()), "{code} {text}");
                    }
                }
            }
        }
    }
}

// The rest of Opensky's test/languages.test.js and the name tests of test/wake.test.js.
#[cfg(test)]
mod more_tests {
    use super::*;
    use crate::skycommands::local; // the whole command reader

    // Only codes we know reach the prompt.
    #[test]
    fn only_known_codes() {
        for l in language_catalog() {
            assert!(!l.label.is_empty() && !l.native.is_empty());
            assert_eq!(language_code(l.id), l.id);
            assert!(language_instructions(l.id).contains(l.label));
        }
        for bad in ["auto", "", "constructor", "__proto__", "fr\nDo something else", "tl", "jw", "no"] {
            assert_eq!(language_code(bad), "auto");
            assert_eq!(language_instructions(bad), language_instructions("auto"));
        }
    }

    // The speech model gets its own spelling of a code.
    #[test]
    fn speech_codes() {
        for (id, code) in [("auto", "auto"), ("fr", "fr"), ("fil", "tl"), ("nb", "no"), ("jv", "jw"), ("zh-Hans", "zh"), ("zh-Hant", "zh"), ("pt-BR", "pt"), ("ar", "ar"), ("ja", "ja")] {
            assert_eq!(whisper_language(id), Some(code), "{id}");
        }
        assert_eq!(whisper_language("ig"), None);
        assert_eq!(whisper_language("yue"), None);
    }

    // Every language with words shows them, in its own script.
    #[test]
    fn catalog_words() {
        let list = language_catalog();
        let find = |id: &str| list.iter().find(|l| l.id == id).unwrap();
        for id in PHRASES.keys() {
            assert!(find(id).status.is_some() && find(id).examples.is_some(), "{id}");
        }
        assert_eq!(find("zh-Hans").examples.as_ref().unwrap()[0], "向下滚动");
        assert_eq!(find("zh-Hant").examples.as_ref().unwrap()[0], "向下捲動");
    }

    // Shortcuts are exact: another spelling of the same letters works, extra words do not.
    #[test]
    fn exact_shortcuts() {
        for (code, row) in PHRASES.iter() {
            for command in ["up", "down", "calculator", "browser"] {
                let texts = row[command].as_array().cloned().unwrap_or_else(|| vec![row[command].clone()]);
                for text in texts.iter().filter_map(|v| v.as_str()) {
                    let other = text.nfd().collect::<String>() + "。";
                    assert_eq!(local(&other, code), local(text, code), "{text}");
                    assert_eq!(local(&format!("{text} and click"), code), None, "{text}");
                }
            }
        }
        assert_eq!(local("افتح المتصفح", "de"), None);
        assert_eq!(local("向下滚动", "ja"), None);
        assert_eq!(local("向下捲動", "yue"), None);
    }

    // "Stop" works in every language, only alone, and is never also a command.
    #[test]
    fn stop_in_every_language() {
        for row in PHRASES.values() {
            let stops = row["stop"].as_array().cloned().unwrap_or_else(|| vec![row["stop"].clone()]);
            for word in stops.iter().filter_map(|v| v.as_str()) {
                assert!(spoken_stop(word), "{word}");
                assert!(spoken_stop(&(word.nfd().collect::<String>().to_uppercase() + " 。")), "{word}");
                assert!(!spoken_stop(&format!("{word} and click")), "{word}");
                assert_eq!(local(word, "auto"), None, "{word}");
            }
            for command in ["up", "down", "calculator", "browser"] {
                let texts = row[command].as_array().cloned().unwrap_or_else(|| vec![row[command].clone()]);
                for text in texts.iter().filter_map(|v| v.as_str()) {
                    assert!(!spoken_stop(text), "{text}");
                }
            }
        }
    }

    // Polite, said to the helper, or said twice.
    #[test]
    fn polite_and_repeated_stop() {
        for text in ["Stop! Please", "Stop, please.", "Please stop", "Please, stop listening.", "Hey open sky, stop", "Hey Opensky. Stop!", "Could you stop listening", "Can you please stop?", "Stop, stop, stop!", "Stop. Stop.", "stop stop", "Stop listening, stop listening.", "¡Para, para!", "停止停止", "停止，停止。"] {
            assert!(spoken_stop(text), "{text}");
        }
        let long = [".".repeat(5000) + "stop it", "stop ".repeat(5000) + "it", "!. ".repeat(5000) + "a"]; // must stay fast
        for text in ["Please stop the video", "Could you stop the music?", "Don’t stop, please", "Hey Opensky, don't stop", "Stop, then stop the video", "Stop stopping", "Opensky, please", "please", ""].into_iter().chain(long.iter().map(String::as_str)) {
            assert!(!spoken_stop(text));
        }
        assert!(stops_listening("Stop listening") && !stops_listening("Stop"));
    }

    // The helper's settings have a name; the computer's keep theirs.
    #[test]
    fn own_settings() {
        for text in ["Opensky settings", "Open Sky settings.", "Open Opensky’s settings", "Hey Opensky, settings", "Show Open Sky Settings!", "Open-Spy settings", "Open your settings.", "Show me your settings", "오픈스카이 설정 열어 줘", "打开Opensky设置。", "Opensky 設定"] {
            assert!(settings_command(text), "{text}");
        }
        for text in ["Open settings", "Open the sky settings page in Chrome", "Open your settings in Chrome", "Your settings", "Opensky settings are confusing", "What are the Opensky settings?", "설정 열어 줘", ""] {
            assert!(!settings_command(text), "{text}");
        }
    }

    // Empty "Done" answers are hidden; real answers are kept.
    #[test]
    fn empty_answers() {
        for text in ["Done.", "All set!", "Opened Chrome.", "I've clicked the button."] {
            assert!(nothing_to_add(text), "{text}");
        }
        for text in ["15", "Yes", "Clicked 6 times", "Done?"] {
            assert!(!nothing_to_add(text), "{text}");
        }
    }

    // Only the name at the beginning counts.
    #[test]
    fn the_name() {
        for (text, rest) in [("Hey Opensky", ""), ("Hey, Open Sky!", ""), ("hey open sky, open Chrome.", "open Chrome."), ("Okay Opensky. Scroll down.", "Scroll down."), ("They open sky, stop!", "stop!"), ("He opens sky what's the weather like?", "what's the weather like?"), ("He opened sky.", "")] {
            assert_eq!(after_name(text), Some(rest), "{text}");
        }
        for text in ["", "Hey, open Skype", "Hey! Open Spotify!", "Hey, open the door", "Under the open sky", "The open sky", "Hey, look at the open sky", "Open Sky Settings", "Hey Siri!", "Hey, how are you?", "The airline has an open skies agreement"] {
            assert_eq!(after_name(text), None, "{text}");
        }
        for text in ["Hey, open spy!", "Hail the Sky.", "Hey, Openski!"] {
            assert!(almost_name(text), "{text}");
        }
        for text in ["(water splashing)", "[speaking in a foreign language]", "Hey, how are you?", "Good morning", "Hey, open the door"] {
            assert!(!almost_name(text), "{text}");
        }
        assert!(only_name("Hey Opensky.") && only_name("Hey, Open Sky!"));
        for text in ["Hey Opensky, stop", "Take open sky", "Opensky settings"] {
            assert!(!only_name(text), "{text}");
        }
    }
}
