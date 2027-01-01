// Small drawings for "Things you can say" in setup, ported from app/examples.js (MIT).
// Fixed pictures that ship with the program: nothing from the screen or an AI ends up here.
// Each drawing is the inside of an SVG 118 wide and 72 high. Not used by the program yet.

// A rounded box.
fn boxed(x: u32, y: u32, w: u32, h: u32, colour: &str) -> String {
    format!(r#"<rect x="{x}" y="{y}" width="{w}" height="{h}" rx="4" fill="{colour}"/>"#)
}

// A white rounded box.
fn white(x: u32, y: u32, w: u32, h: u32) -> String {
    boxed(x, y, w, h, "#fff")
}

// The background.
fn paper(colour: &str) -> String {
    format!(r#"<rect width="118" height="72" fill="{colour}"/>"#)
}

/// What to say, what it does, and its drawing.
pub fn examples() -> Vec<(&'static str, &'static str, String)> {
    let dark = [
        paper("#8cc8fa"),
        r##"<path d="M59 0h59v72H59z" fill="#0b1c44"/>"##.into(),
        white(22, 16, 37, 40),
        r##"<path d="M59 16h33a4 4 0 0 1 4 4v32a4 4 0 0 1-4 4H59z" fill="#25304a"/>"##.into(),
        boxed(30, 25, 22, 4, "#b9c9de"),
        boxed(30, 34, 16, 4, "#d5dfec"),
        boxed(66, 25, 22, 4, "#5d6d8e"),
        boxed(66, 34, 16, 4, "#46546f"),
    ];
    let captions = [
        paper("#dcebfb"),
        white(14, 12, 90, 48),
        boxed(22, 22, 40, 4, "#b9c9de"),
        boxed(22, 33, 52, 4, "#d5dfec"),
        boxed(22, 44, 34, 4, "#d5dfec"),
        r##"<rect x="80" y="28" width="16" height="10" rx="5" fill="#9fb2cd"/><rect x="74" y="22" width="28" height="22" rx="9" fill="none" stroke="#268bff" stroke-width="3"/>"##.into(),
    ];
    // Six bars, the last one over budget.
    let mut budget = vec![paper("#e8f1fb")];
    for (i, h) in [18u32, 20, 17, 22, 24, 46].into_iter().enumerate() {
        let colour = if i > 4 { "#1f6fe5" } else { "#a9c9ee" };
        budget.push(format!(r#"<rect x="{}" y="{}" width="10" height="{h}" rx="3" fill="{colour}"/>"#, 17 + i * 15, 60 - h));
    }
    let mut folder = vec![paper("#2f7bd8")];
    for (x, y) in [(16, 10), (24, 17), (32, 24)] {
        folder.push(format!(r##"<rect x="{x}" y="{y}" width="36" height="26" rx="3" fill="#9fd2fb" stroke="#fff" stroke-width="2"/>"##));
    }
    folder.push(r##"<path d="M72 26a4 4 0 0 1 4-4h9l4 5h13a4 4 0 0 1 4 4v19a4 4 0 0 1-4 4H76a4 4 0 0 1-4-4z" fill="#bfe4ff"/>"##.into());
    let mut form = vec![
        paper("#dcebfb"),
        white(12, 12, 38, 48),
        boxed(18, 20, 20, 4, "#1f6fe5"),
        boxed(18, 30, 26, 4, "#c4d2e4"),
        boxed(18, 40, 18, 4, "#c4d2e4"),
        white(62, 12, 44, 48),
    ];
    for (i, y) in [20, 33, 46].into_iter().enumerate() {
        let colour = if i < 2 { "#cfe3fb" } else { "none" };
        form.push(format!(r##"<rect x="68" y="{y}" width="32" height="8" rx="3" fill="{colour}" stroke="#7fb2ee" stroke-width="1.5"/>"##));
    }
    let error = [
        paper("#c9d8ea"),
        white(24, 14, 70, 44),
        r##"<circle cx="38" cy="29" r="6" fill="#f0564f"/>"##.into(),
        boxed(50, 25, 34, 4, "#8fa3bf"),
        boxed(50, 34, 24, 4, "#c4d2e4"),
        boxed(64, 44, 22, 8, "#1f6fe5"),
    ];
    vec![
        ("\u{201c}Turn on dark mode\u{201d}", "Changes a setting without the hunt.", dark.concat()),
        ("\u{201c}Where do I turn on captions?\u{201d}", "Points to it on your screen.", captions.concat()),
        ("\u{201c}Where did I go over budget?\u{201d}", "Reads the sheet in front of you and explains it.", budget.concat()),
        ("\u{201c}Put my screenshots in a folder\u{201d}", "Tidies up, and checks before it moves anything.", folder.concat()),
        ("\u{201c}Fill in this form from the PDF\u{201d}", "Copies details from one window to another.", form.concat()),
        ("\u{201c}What does this error mean?\u{201d}", "Tells you in plain words, and what to do next.", error.concat()),
    ]
}

#[cfg(test)]
mod tests {
    // Six drawings, each with its background.
    #[test]
    fn six_drawings() {
        let all = super::examples();
        assert_eq!(all.len(), 6);
        assert!(all.iter().all(|(say, does, art)| say.starts_with('\u{201c}') && !does.is_empty() && art.starts_with("<rect width=\"118\"")));
    }
}
