// What to show while something happens, and whether an opened app arrived. Ported from Opensky's
// doing(), progress(), openLocal() and alreadyThere() in app/main.js (MIT, see THIRD_PARTY.md).
#![allow(dead_code)] // not used by the engine yet

// The words for one step. Never the text being typed.
pub fn doing(action: &str, text: &str) -> String {
    if action == "open" {
        let mut letters = text.chars();
        let name: String = letters.next().into_iter().flat_map(char::to_uppercase).chain(letters).collect(); // capital first letter
        return format!("Opening {name}");
    }
    match action {
        "move" => "Moving the mouse",
        "click" | "double_click" | "right_click" => "Clicking",
        "type" => "Typing",
        "press" => "Pressing keys",
        "scroll" => "Scrolling",
        "copy_region" => "Taking a screenshot",
        "record" => "Recording",
        _ => "Working",
    }
    .to_string()
}

// A connection's report in our words. None = it is a reply still being written (or "Listening").
pub fn step_words(report: &str) -> Option<&'static str> {
    Some(match report {
        "Transcribing locally\u{2026}" => "Working",
        "Looking\u{2026}" => "Looking at your screen",
        "Thinking\u{2026}" | "Thinking locally\u{2026}" => "Thinking",
        "Checking\u{2026}" => "Checking the result",
        "Connecting to ChatGPT\u{2026}" => "Connecting to ChatGPT",
        _ => return None,
    })
}

// After opening an app: waits up to 1.2 s for it to come to the front. It never opens twice and sends
// nothing to find out. False = the launch is not confirmed. "expected" None = nobody can tell which app.
pub fn arrived(
    expected: Option<&str>,
    mut front: impl FnMut() -> Option<String>,
    mut wait: impl FnMut(u64) -> Result<(), &'static str>, // pauses; an error means the person stopped
) -> Result<bool, &'static str> {
    let Some(expected) = expected else { return Ok(false) };
    for _ in 0..6 {
        wait(200)?; // give a cold start a moment
        if front().is_some_and(|app| app.eq_ignore_ascii_case(expected)) {
            return Ok(true);
        }
    }
    Ok(false)
}

// Would opening bring back the window that is already in front? Most Windows apps open another one.
// Only a link-style target ("ms-settings:") that names the front program reuses its window.
pub fn already_there(target: &str, front: Option<&str>) -> bool {
    let (Some(front), Some(name)) = (front, target.strip_suffix(':')) else { return false };
    front.eq_ignore_ascii_case(&format!("{name}.exe"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn says_what_happens_without_the_typed_words() {
        assert_eq!(doing("open", "notepad"), "Opening Notepad");
        assert_eq!(doing("type", "a secret"), "Typing");
        assert_eq!(step_words("Looking\u{2026}"), Some("Looking at your screen"));
        assert_eq!(step_words("Here is"), None);
    }

    #[test]
    fn waits_for_the_opened_app() {
        let mut looks = 0;
        let got = arrived(Some("calc.exe"), || { looks += 1; (looks == 3).then(|| "Calc.exe".to_string()) }, |_| Ok(()));
        assert_eq!((got, looks), (Ok(true), 3));
        assert_eq!(arrived(Some("x.exe"), || None, |_| Err("stopped")), Err("stopped"));
        assert!(already_there("spotify:", Some("Spotify.exe")) && !already_there("calc", Some("calc.exe")));
    }
}
