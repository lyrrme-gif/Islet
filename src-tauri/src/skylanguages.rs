// skylanguages.rs: tidies what was said, and knows a few commands in many languages. A Rust translation of part of Opensky's app/languages.js, MIT, licence notice in THIRD_PARTY.md.
// Ported so far: the clean-up helpers and the quick commands. Not ported yet: the language list for Settings, the reply-language instructions, "stop" words and the "Hey Opensky" helpers.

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
    let one_line = bare.split_whitespace().collect::<Vec<_>>().join(" "); // one space between words
    let cut = without_trailing_punctuation(&one_line); // no end marks
    cut.trim_start().trim_start_matches('¡').trim().to_string() // no Spanish opening mark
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
    let known = WHISPER_CODES.split(' ').chain(OTHER_CODES.split(' ')).any(|code| code == language && !["tl", "jw", "no"].contains(&code)); // a code we support; others count as "auto"
    if known && !shortcut_language(language).is_some_and(|id| languages.contains(id)) && !languages.contains("en") {
        return None; // another language's phrase
    }
    Some(match *command {
        "up" => Step::Scroll(-600),
        "down" => Step::Scroll(600),
        other => Step::Open(other.to_string()), // calculator or browser
    })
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
