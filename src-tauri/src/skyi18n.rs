// skyi18n.rs: Opensky's messages in Korean and Chinese, ported from app/i18n.js (MIT, see THIRD_PARTY.md).
// The words are in skyi18n_words.json. Left out: translating a web page's own text (Islet's pages are English only).
// Not used by the engine yet.
#![allow(dead_code)] // used once messages are shown in these languages

use std::collections::HashMap; // English text -> translated text
use std::sync::LazyLock; // read the words once

// The three tables, read the first time they are needed.
static TABLES: LazyLock<HashMap<String, HashMap<String, String>>> =
    LazyLock::new(|| serde_json::from_str(include_str!("skyi18n_words.json")).expect("the word list is valid"));

/// The table to use for a system locale such as "zh-TW". Anything else is English.
pub fn language(locale: &str) -> &'static str {
    let lower = locale.to_ascii_lowercase().replace('_', "-"); // one spelling
    let mut parts = lower.split('-'); // language, then script or region
    match parts.next() {
        Some("ko") => "ko", // Korean
        // A script or region says which Chinese.
        Some("zh") if matches!(parts.next(), Some("hant" | "tw" | "hk" | "mo")) => "zh-Hant",
        Some("zh") => "zh-Hans", // simplified otherwise
        _ => "en", // English
    }
}

/// The message in that language (English when unknown), with {name} places filled in.
pub fn translate(locale: &str, text: &str, values: &[(&str, &str)]) -> String {
    let message = TABLES.get(locale).and_then(|table| table.get(text)).map_or(text, String::as_str); // translated, or as it was
    let mut out = String::with_capacity(message.len()); // the result
    let mut rest = message; // not looked at yet
    // One pass, so a filled-in value is never filled in again.
    while let Some(open) = rest.find('{') {
        out.push_str(&rest[..open]); // the text before
        rest = &rest[open..]; // from the brace on
        let found = values.iter().find(|(key, _)| rest[1..].strip_prefix(key).is_some_and(|after| after.starts_with('}'))); // a known place?
        match found {
            Some((key, value)) => {
                out.push_str(value); // fill it
                rest = &rest[key.len() + 2..]; // skip {key}
            }
            None => {
                out.push('{'); // an ordinary brace
                rest = &rest[1..]; // go on
            }
        }
    }
    out.push_str(rest); // the tail
    out
}

#[cfg(test)]
mod tests {
    use super::*; // the code above

    #[test]
    fn picks_the_language() {
        assert_eq!((language("ko-KR"), language("zh_TW"), language("zh-Hans-HK"), language("fr-FR")), ("ko", "zh-Hant", "zh-Hans", "en"));
    }

    #[test]
    fn translates_and_fills_in() {
        assert_ne!(translate("ko", "Workflow draft discarded.", &[]), "Workflow draft discarded."); // has a Korean line
        assert_eq!(translate("en", "Saved {workflow}", &[("workflow", "{x}")]), "Saved {x}"); // filled once
        assert_eq!(translate("ko", "no such {thing}", &[]), "no such {thing}"); // unknown stays
        assert_eq!(TABLES.len(), 3); // all three were read
    }
}
