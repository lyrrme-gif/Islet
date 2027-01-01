// Finding one label among the words read off a picture, ported from matchLabel in
// app/pointing.js (MIT). It accepts only a complete, single match and never presses anything.
// Not used by the engine yet. Left out: reading the words (the original's OCR worker).

/// One word as the reader saw it.
pub struct Word {
    pub text: String,
    pub line_end: bool,  // the last word of its line
    pub confidence: f64, // 0 to 1
    pub left: f64,
    pub top: f64,
    pub right: f64,
    pub bottom: f64,
}

// Small letters, digits and single spaces only.
fn clean(text: &str) -> String {
    let lower = text.to_lowercase();
    let parts: Vec<&str> = lower.split(|c: char| !c.is_ascii_lowercase() && !c.is_ascii_digit()).filter(|p| !p.is_empty()).collect();
    parts.join(" ")
}

/// The place of `target` in 0..1000, if exactly one line says it.
pub fn match_label(words: &[Word], target: &str, width: f64, height: f64) -> Option<(i32, i32)> {
    let cleaned = clean(target);
    let full = cleaned.strip_prefix("the ").unwrap_or(&cleaned);
    // "the copy link" may name a "Copy link" control or a "Copy" link.
    let short = [" button", " tab", " link"].iter().find_map(|end| full.strip_suffix(end)).unwrap_or(full);
    if short.len() < 2 || !target.is_ascii() {
        return None;
    }
    let mut matches = Vec::new();
    let mut line: Vec<(String, &Word)> = Vec::new();
    for word in words {
        let text = clean(&word.text);
        if !text.is_empty() {
            line.push((text, word));
        }
        if !word.line_end {
            continue;
        }
        // An icon is often read as a doubtful "l" or "1" in front.
        if line.len() > 1 && line[0].1.confidence < 0.65 && ["ii", "ll", "il", "li", "1"].contains(&line[0].0.as_str()) {
            line.remove(0);
        }
        let said = line.iter().map(|(t, _)| t.as_str()).collect::<Vec<_>>().join(" ");
        if (said == full || said == short) && line.iter().all(|(_, w)| w.confidence >= 0.78) {
            if let (Some(first), Some(last)) = (line.first(), line.last()) {
                let top = line.iter().map(|(_, w)| w.top).fold(f64::INFINITY, f64::min);
                let bottom = line.iter().map(|(_, w)| w.bottom).fold(f64::NEG_INFINITY, f64::max);
                let x = (500.0 * (first.1.left + last.1.right) / width).round() as i32;
                let y = (500.0 * (top + bottom) / height).round() as i32;
                if (0..=1000).contains(&x) && (0..=1000).contains(&y) {
                    matches.push((x, y));
                }
            }
        }
        line.clear();
    }
    if matches.len() == 1 { Some(matches[0]) } else { None }
}

#[cfg(test)]
mod tests {
    use super::*; // the code above

    fn word(text: &str, line_end: bool, confidence: f64, left: f64) -> Word {
        Word { text: text.into(), line_end, confidence, left, top: 10.0, right: left + 40.0, bottom: 30.0 }
    }

    #[test]
    fn one_clear_match_only() {
        let mut words = vec![word("il", false, 0.3, 0.0), word("Copy", false, 0.9, 50.0), word("link", true, 0.9, 100.0)];
        assert_eq!(match_label(&words, "the copy link", 1000.0, 100.0), Some((95, 200)));
        words.push(word("Copy", false, 0.9, 500.0));
        words.push(word("link", true, 0.9, 550.0));
        assert_eq!(match_label(&words, "copy link", 1000.0, 100.0), None); // two of them
        assert_eq!(match_label(&[word("Save", true, 0.5, 0.0)], "save", 100.0, 100.0), None); // unsure
        assert_eq!(match_label(&[word("a", true, 0.9, 0.0)], "a", 100.0, 100.0), None); // too short
    }
}
