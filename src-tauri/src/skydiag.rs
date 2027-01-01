// "Check my computer", ported from app/diagnostics.js (MIT). Only yes or no and our own words
// come out: no errors, window names, places or pictures. Not used by the engine yet.

use crate::skycapture::Access; // where a permission stands
use crate::skylanguages::spoken; // tidy what was said

/// What was asked: "window", "check" or "invalid". None = something else.
pub fn desktop_command(input: &str) -> Option<&'static str> {
    let said = spoken(input);
    let line = said.trim();
    match line {
        "use this window" => Some("window"),
        "check my computer" => Some("check"),
        _ => {
            let starts = |with: &str| line.strip_prefix(with).is_some_and(|rest| !rest.starts_with(|c: char| c.is_ascii_alphanumeric() || c == '_'));
            (starts("use this window") || starts("check my computer")).then_some("invalid")
        }
    }
}

/// One line of the result.
#[derive(Debug)]
pub struct Row {
    pub name: &'static str,
    pub ok: bool,
    pub detail: String,
    pub skipped: bool, // not tested
}

/// The chosen display: its size in dots and its scale (1.0 = 100%).
#[derive(Clone, Copy)]
pub struct Display {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    pub scale: f64,
}

/// The tests. Each answers false or nothing when it fails.
pub trait Probes {
    fn capture(&mut self) -> bool; // a test picture, thrown away
    fn display(&mut self) -> Option<Display>;
    fn focus(&mut self) -> bool; // can the front window be named?
    fn pointer(&mut self) -> Option<(f64, f64)>;
    fn speech(&mut self) -> bool; // is speech on this computer ready?
}

#[derive(Clone, Copy, PartialEq)]
pub enum Voice {
    Off,
    Here,   // on this computer
    Remote, // a service
}

// A permission that can be tried.
fn available(access: &Access) -> bool {
    matches!(access, Access::Ready | Access::Test)
}

fn row(name: &'static str, ok: bool, yes: &str, no: &str) -> Row {
    Row { name, ok, detail: if ok { yes } else { no }.to_string(), skipped: false }
}

/// Run every test. None = the person stopped it.
pub fn computer_check(
    probes: &mut impl Probes,
    (input, screen, mic): (&Access, &Access, &Access),
    window_only: bool,
    voice: Voice,
    stopped: impl Fn() -> bool,
) -> Option<Vec<Row>> {
    let mut rows = Vec::new();
    let go = || (!stopped()).then_some(());
    go()?;
    let seen = !window_only && available(screen) && probes.capture();
    let why = if window_only { "One window only is on. Screen test skipped." } else { "Islet couldn't see the screen. Check screen capture in Windows Settings." };
    let mut first = row("Screen capture", seen, "The test picture was discarded.", why);
    first.skipped = window_only;
    rows.push(first);
    go()?;
    let monitor = probes.display();
    let valid = monitor.filter(|m| [m.x, m.y, m.width, m.height, m.scale].iter().all(|n| n.is_finite()) && m.width > 0.0 && m.height > 0.0 && m.scale > 0.0);
    let size = valid.map_or(String::new(), |m| format!("{} x {} \u{b7} {}%", m.width, m.height, (m.scale * 100.0).round()));
    rows.push(row("Display", valid.is_some(), &size, "Check your display selection in More."));
    go()?;
    let focused = available(input) && probes.focus();
    rows.push(row("Keyboard focus", focused, "The active window was identified.", "Check input access and focus a window."));
    go()?;
    let point = probes.pointer();
    let inside = matches!((valid, point), (Some(m), Some((x, y))) if x >= m.x && x < m.x + m.width && y >= m.y && y < m.y + m.height);
    rows.push(row("Pointer", inside, "Position checked without clicking.", "Move the pointer onto the selected display."));
    go()?;
    let mut last = if voice == Voice::Off {
        row("Voice", true, "Voice is off.", "")
    } else if !available(mic) {
        row("Voice", false, "", "Check microphone access.")
    } else if voice == Voice::Remote {
        row("Voice", true, "Online voice was not tested.", "")
    } else {
        row("Voice", probes.speech(), "Local speech is ready.", "Check local speech setup.")
    };
    go()?;
    last.skipped = voice == Voice::Off || (voice == Voice::Remote && available(mic));
    rows.push(last);
    Some(rows)
}

#[cfg(test)]
mod tests {
    use super::*; // the code above

    struct Fine;
    impl Probes for Fine {
        fn capture(&mut self) -> bool {
            true
        }
        fn display(&mut self) -> Option<Display> {
            Some(Display { x: 0.0, y: 0.0, width: 1920.0, height: 1080.0, scale: 1.25 })
        }
        fn focus(&mut self) -> bool {
            true
        }
        fn pointer(&mut self) -> Option<(f64, f64)> {
            Some((1920.0, 5.0)) // just past the right edge
        }
        fn speech(&mut self) -> bool {
            true
        }
    }

    #[test]
    fn reports_each_part() {
        let rows = computer_check(&mut Fine, (&Access::Ready, &Access::Test, &Access::Test), false, Voice::Here, || false).unwrap();
        assert_eq!(rows.iter().map(|r| r.ok).collect::<Vec<_>>(), [true, true, true, false, true]);
        assert_eq!(rows[1].detail, "1920 x 1080 \u{b7} 125%");
        assert!(computer_check(&mut Fine, (&Access::Ready, &Access::Test, &Access::Test), false, Voice::Off, || true).is_none());
    }

    #[test]
    fn reads_the_command() {
        assert_eq!(desktop_command("Use this window."), Some("window"));
        assert_eq!(desktop_command("check my computer please now"), Some("invalid"));
        assert_eq!(desktop_command("check my computers"), None);
    }
}
