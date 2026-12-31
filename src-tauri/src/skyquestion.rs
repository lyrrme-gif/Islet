// The words of an approval question, ported from Opensky's app/controls/question.js (MIT).
// They come only from what this computer can see, never from the AI's account of its plan.
// Left out: Mac and Linux wording, and translations (English only).
// Not used by the engine yet.

/// Shows line breaks and hidden characters, so nothing in the text is invisible.
pub fn visible(text: &str) -> String {
    let text = text.replace("\r\n", "\n").replace('\r', "\n"); // one kind of line break
    let mut out = String::new(); // the result being built
    let mut before = [' ', ' ']; // the two characters before the current one
    for c in text.chars() {
        // walk through the text
        if c == '\n' {
            out.push_str("↵\n"); // show the break and keep it
        } else if c == '\t' {
            out.push('⇥'); // show the tab
        } else if c == '\u{200D}' && joins_emoji(before) {
            out.push(c); // an emoji made of several parts stays whole
        } else if hidden(c) {
            out.push_str(&format!("[U+{:04X}]", c as u32)); // name the hidden character
        } else {
            out.push(c); // a normal character
        }
        before = [before[1], c]; // remember the last two
    }
    out // the safe text
}

/// True for characters that cannot be seen on screen.
fn hidden(c: char) -> bool {
    c.is_control() // control codes
        || matches!(c as u32, // format marks, line separators and blank fillers
            0xAD | 0x600..=0x605 | 0x61C | 0x6DD | 0x70F | 0x890..=0x891 | 0x8E2 | 0x180E
            | 0x200B..=0x200F | 0x2028..=0x202E | 0x2060..=0x2064 | 0x2066..=0x206F
            | 0xFEFF | 0xFFF9..=0xFFFB | 0x110BD | 0x110CD | 0x13430..=0x1343F
            | 0x1BCA0..=0x1BCA3 | 0x1D173..=0x1D17A | 0xE0001 | 0xE0020..=0xE007F
            | 0x115F | 0x1160 | 0x3164 | 0xFFA0)
}

/// True when the character before a joiner is an emoji (close to Unicode's list, not exact).
fn joins_emoji(before: [char; 2]) -> bool {
    let last = if before[1] == '\u{FE0F}' { before[0] } else { before[1] }; // skip the emoji style mark
    matches!(last as u32, 0xA9 | 0xAE | 0x2300..=0x23FF | 0x2600..=0x27BF | 0x2B00..=0x2BFF
        | 0x1F000..=0x1F3FA | 0x1F400..=0x1FAFF) // emoji blocks, without skin tones
}

/// Writes a key chord the way Windows users read it, for example "Ctrl + L".
pub fn key_names(chord: &str) -> String {
    chord
        .split('+') // one key at a time
        .map(|key| match key {
            "primary" => "Ctrl".to_string(), // the main shortcut key
            "meta" => "Win".to_string(), // the Windows key
            "enter" => "Enter".to_string(),
            "pageup" => "Page Up".to_string(),
            "pagedown" => "Page Down".to_string(),
            _ => {
                let mut letters = key.chars(); // any other key: capital first letter
                letters
                    .next()
                    .map(|first| first.to_uppercase().collect::<String>() + letters.as_str())
                    .unwrap_or_default() // an empty key stays empty
            }
        })
        .collect::<Vec<_>>()
        .join(" + ") // put the plus signs back
}

/// Everything the question is made from.
#[derive(Default)]
pub struct Ask<'a> {
    pub action: &'a str, // click, type, press, ...
    pub text: &'a str, // text to type, or keys to press
    pub seconds: u32, // length of a recording
    pub badge: Option<u32>, // the number shown on the control
    pub name: Option<&'a str>, // the control's own name
    pub scope: &'a str, // the box the control sits in
    pub kind: &'a str, // pay, delete, send, run, move, agree or empty
    pub app: &'a str, // the app in front
    pub words: &'a str, // the message being sent or command being run
    pub strict: bool, // be strict when hearing the answer
    pub browser: bool, // the control is on a web page
    pub number: Option<u32>, // number to say to allow by voice
    pub keys: &'a str, // keys that allow
}

/// A question that can be answered by voice.
pub struct Spoken {
    pub yes: String, // the word for yes
    pub no: String, // the word for no
    pub number: u32, // the number to say
    pub hint: String, // what the speech model is told (never the real number)
    pub strict: bool, // be strict when hearing
}

/// The finished question.
pub struct Question {
    pub title: String, // the big line
    pub details: String, // the smaller text
    pub no: String, // label of the refuse button
    pub yes: String, // label of the allow button
    pub how: String, // how to answer
    pub spoken: Option<Spoken>, // voice answer, when there is a number
    pub click: bool, // the action is a click
}

/// Builds the approval question.
pub fn question(a: &Ask) -> Question {
    let name = a.name.map(|n| {
        let badge = a.badge.map(|b| format!("{b} · ")).unwrap_or_default(); // "3 · " in front
        let own = if a.browser { visible(n) } else { n.to_string() }; // web names are cleaned
        badge + &own
    });
    let name = name.filter(|n| !n.is_empty()); // an empty name counts as none
    let in_app = if a.app.is_empty() { String::new() } else { format!(" in {}", a.app) }; // " in Chrome"
    let in_line = format!("In {}.", a.app); // used under some titles
    // What the click, key or text does, in the plainest terms we have.
    let effect = if a.action == "type" {
        format!("“{}”", visible(a.text))
    } else if a.action == "press" {
        format!("Opensky will press {}{in_app}.", key_names(a.text))
    } else if let Some(n) = &name {
        format!("Opensky will click “{n}”{in_app}.")
    } else {
        "Opensky can’t read what this button does. Check the picture first.".to_string()
    };
    let shown = name.clone().unwrap_or_default(); // the name, or nothing
    let web_entry = a.browser && (a.action == "type" || a.action == "select"); // filling a web field
    let mut no = "Cancel"; // the usual refuse label
    let (title, mut details) = if web_entry {
        let title = if a.action == "select" {
            format!("Choose an option for “{shown}”?")
        } else {
            format!("Replace text in “{shown}”?")
        };
        (title, in_line.clone())
    } else if a.kind == "pay" {
        no = "Don’t pay";
        ("Pay for this?".to_string(), effect)
    } else if a.kind == "delete" {
        no = "Keep it";
        ("Delete this?".to_string(), effect)
    } else if a.kind == "send" {
        no = "Don’t send";
        let details = if !a.words.is_empty() && a.action != "type" {
            format!("“{}”\n{effect}", visible(a.words)) // the message, then the action
        } else {
            effect
        };
        ("Send this?".to_string(), details)
    } else if a.kind == "run" {
        no = "Don’t run";
        let details = if a.action != "type" && !a.words.is_empty() { visible(a.words) } else { effect };
        ("Run this command?".to_string(), details)
    } else if a.kind == "move" {
        ("Move or rename this?".to_string(), effect)
    } else if a.action == "record" {
        let details = "Video only, no sound. It saves to your Videos folder.".to_string();
        (format!("Record your screen for {} seconds?", a.seconds), details)
    } else if a.action == "copy_region" {
        let details = "It replaces what’s on your clipboard.".to_string();
        ("Copy a picture of your screen?".to_string(), details)
    } else if a.action == "type" {
        ("Type this?".to_string(), effect)
    } else if a.action == "press" {
        let details = if a.app.is_empty() { String::new() } else { in_line.clone() };
        (format!("Press {}?", key_names(a.text)), details)
    } else if let Some(n) = &name {
        let verb = match a.action {
            "double_click" => "Double-click",
            "right_click" => "Right-click",
            _ => "Click",
        };
        let details = if a.kind == "agree" {
            "This can give access or accept terms.".to_string()
        } else if a.app.is_empty() {
            String::new()
        } else {
            in_line.clone()
        };
        (format!("{verb} “{n}”?"), details)
    } else {
        ("Click here?".to_string(), effect)
    };
    if a.browser && a.kind == "agree" {
        details += &format!("\n{in_line}"); // say which app is agreeing
    }
    if a.browser && !a.scope.is_empty() {
        details += &format!("\nInside “{}”.", visible(a.scope)); // where on the page
    }
    if web_entry {
        details += &format!("\n“{}”", visible(a.text)); // what goes into the field
    }
    let spoken = a.number.map(|number| Spoken {
        yes: "Allow".to_string(),
        no: no.to_string(),
        number,
        hint: EXAMPLES.map(|n| format!("Allow {n}.")).join(" "), // example numbers only
        strict: a.strict,
    });
    let how = match a.number {
        Some(n) => format!("Say “Allow {n}” or “{no}”"),
        None if !a.keys.is_empty() => format!("{} allows. Esc cancels.", a.keys),
        None => String::new(),
    };
    Question {
        title,
        details,
        no: no.to_string(),
        yes: "Allow".to_string(),
        how,
        spoken,
        click: a.action.contains("click"),
    }
}

/// Numbers used only in the speech hint.
pub const EXAMPLES: [u32; 2] = [21, 35];

/// A new number for each question: 22 to 99, no tens, not the last one.
/// `random` gives any random whole number.
pub fn new_number(last: Option<u32>, mut random: impl FnMut() -> u32) -> u32 {
    loop {
        let number = 22 + random() % 78; // a number from 22 to 99
        if number % 10 != 0 && Some(number) != last && !EXAMPLES.contains(&number) {
            return number; // good: use it
        }
    }
}

#[cfg(test)] // only built when testing
mod tests {
    use super::*; // everything above

    #[test]
    fn hidden_characters_are_shown() {
        assert_eq!(visible("a\r\nb\tc\u{202E}"), "a↵\nb⇥c[U+202E]");
        assert_eq!(visible("👨\u{200D}👩"), "👨\u{200D}👩"); // the family emoji stays whole
        assert_eq!(visible("a\u{200D}b"), "a[U+200D]b");
    }

    #[test]
    fn pay_question() {
        let q = question(&Ask { action: "click", kind: "pay", name: Some("Buy"), app: "Edge", ..Default::default() });
        assert_eq!(q.title, "Pay for this?");
        assert_eq!(q.details, "Opensky will click “Buy” in Edge.");
        assert_eq!(q.no, "Don’t pay");
        assert!(q.click && q.spoken.is_none());
    }

    #[test]
    fn keys_and_numbers() {
        assert_eq!(key_names("primary+shift+l"), "Ctrl + Shift + L");
        let mut tries = [8, 13, 20].into_iter(); // gives 30, 35, then 42
        assert_eq!(new_number(None, || tries.next().unwrap()), 42);
    }
}
