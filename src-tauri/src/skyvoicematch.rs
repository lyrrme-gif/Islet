// Naming a button by voice (from Opensky's app/settings.js). The rest of that file is its own settings screen.
// Left out: Unicode NFKC folding, typing into fields, switching pages.

use regex::Regex; // patterns
use std::sync::LazyLock; // builds each once

static OTHER: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[^\p{L}\p{M}\p{N}]+").unwrap()); // not a letter or number
// "open X" in English and Chinese.
static BEFORE: LazyLock<Regex> = LazyLock::new(|| Regex::new("^(turn on|turn off|switch on|switch off|open|click|press|choose|select|go to|\u{6253}\u{5f00}|\u{6253}\u{958b}|\u{958b}\u{555f}|\u{5173}\u{95ed}|\u{95dc}\u{9589}|\u{9009}\u{62e9}|\u{9078}\u{64c7}|\u{70b9}\u{51fb}|\u{9ede}\u{64ca}) ?(?:the )?(.+)$").unwrap());
// "X open" in Korean.
static AFTER: LazyLock<Regex> = LazyLock::new(|| Regex::new("^(.+?) ?(\u{cf1c}|\u{aebc}|\u{c5f4}\u{c5b4}|\u{b20c}\u{b7ec}|\u{c120}\u{d0dd})(?: ?\u{c918})?$").unwrap());

// Small letters, no apostrophes, single spaces.
pub fn plain(text: &str) -> String {
    let lower = text.to_lowercase().replace(['\'', '\u{2019}'], "");
    OTHER.replace_all(&lower, " ").trim().to_string()
}

// How much two names look alike, 0 to 1. Spaces do not count.
pub fn likeness(a: &str, b: &str) -> f64 {
    let letters = |text: &str| text.chars().filter(|&c| c != ' ').collect::<Vec<char>>();
    let (a, b) = (letters(a), letters(b));
    if b.is_empty() {
        return 0.0;
    }
    let mut row: Vec<usize> = (1..=b.len()).collect(); // edit distances so far
    for (i, x) in a.iter().enumerate() {
        let (mut before, mut left) = (i, i + 1);
        for (j, above) in row.iter_mut().enumerate() {
            left = (*above + 1).min(left + 1).min(before + usize::from(*x != b[j]));
            before = *above;
            *above = left;
        }
    }
    1.0 - row[b.len() - 1] as f64 / a.len().max(b.len()) as f64
}

// What was meant: the words, the name without its verb, and on or off when said.
pub struct Meant {
    pub said: String,
    pub name: String,
    pub on: Option<bool>,
}

pub fn meant(text: &str) -> Meant {
    let said = plain(text);
    let (verb, name) = match (BEFORE.captures(&said), AFTER.captures(&said)) {
        (Some(found), _) => (found[1].to_string(), found[2].to_string()),
        (None, Some(found)) => (found[2].to_string(), found[1].to_string()),
        _ => (String::new(), String::new()),
    };
    let has = |words: &[&str]| words.iter().any(|word| verb.contains(word));
    let on = if verb.ends_with("on") || has(&["\u{cf1c}", "\u{6253}\u{5f00}", "\u{6253}\u{958b}", "\u{958b}\u{555f}"]) {
        Some(true)
    } else if verb.ends_with("off") || has(&["\u{aebc}", "\u{5173}\u{95ed}", "\u{95dc}\u{9589}"]) {
        Some(false)
    } else {
        None
    };
    Meant { said, name, on }
}

// Which button was named. `names` holds each button's names, already plain. A close name wins only when
// no other comes near; `exact` pages and `careful` names need the exact words. Gives (button, whole sentence matched).
pub fn nearest(names: &[Vec<String>], wanted: &Meant, exact: bool, careful: &[&str]) -> Option<(usize, bool)> {
    let best = |own: &[String], words: &str| {
        if words.is_empty() { 0.0 } else { own.iter().map(|n| likeness(n, words)).fold(0.0, f64::max) }
    };
    let mut ranked: Vec<(usize, bool, f64, bool)> = names.iter().enumerate().map(|(i, own)| {
        let itself = best(own, &wanted.said);
        let strict = exact || own.iter().any(|n| careful.contains(&n.as_str()));
        (i, itself == 1.0, itself.max(best(own, &wanted.name)), strict)
    }).collect();
    ranked.sort_by(|a, b| b.1.cmp(&a.1).then(b.2.total_cmp(&a.2)));
    let &(i, itself, like, strict) = ranked.first()?;
    let second = ranked.get(1).map_or(0.0, |other| other.2);
    (like == 1.0 || (!strict && like >= 0.6 && like - second >= 0.1)).then_some((i, itself))
}

#[cfg(test)] // only built for tests
mod tests {
    use super::*; // the functions above

    // Close names match; careful ones need the exact word.
    #[test]
    fn finds_the_named_button() {
        let names = vec![vec!["slower mouse".to_string()], vec!["never".to_string()]];
        assert_eq!(meant("Turn off Slower mouse").on, Some(false));
        assert_eq!(nearest(&names, &meant("slow mouse"), false, &["never"]), Some((0, false)));
        assert_eq!(nearest(&names, &meant("nevr"), false, &["never"]), None);
        assert_eq!(plain("A.I.  Log\u{2019}in"), "a i login");
    }
}