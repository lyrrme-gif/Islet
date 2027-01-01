// "One window only", ported from app/window-only.js (MIT). A grant names one real window:
// never by title, order or a cut-out of the screen. Not used by the engine yet.
// Left out: the Mac text pieces and window numbers.

use regex::Regex; // text patterns
use serde_json::Value; // steps are JSON
use std::sync::LazyLock; // build a pattern once

pub const LOST: &str = "Focus the window, open the bar with your shortcut and type \u{201c}use this window\u{201d}.";
pub const UNSUPPORTED: &str = "One window only allows typing, navigation keys and verified buttons.";

/// A window as it was found.
#[derive(Clone, PartialEq)]
pub struct Target {
    pub id: String,           // the window's number
    pub token: String,        // a tag that changes if the window is replaced
    pub frame: [i32; 4],      // left, top, width, height
    pub display: i64,         // which screen
    pub scale: u32,           // its scale in percent
    pub rotation: u32,        // degrees
    pub bounds: [i32; 4],     // the screen's rectangle
}

/// What the grant needs from the system.
pub trait Windows {
    fn foreground(&mut self) -> Option<Target>;
    fn sources(&mut self) -> Vec<String>; // windows that can be pictured, as "window:<id>:0"
}

fn require(ok: bool) -> Result<(), &'static str> {
    ok.then_some(()).ok_or(LOST)
}

// May these steps go to one window?
pub fn scoped_batch(steps: &[Value]) -> Result<(), &'static str> {
    static KEYS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^(?:tab|shift\+tab|left|right|up|down|home|end|pageup|pagedown|enter|escape)$").expect("fixed pattern"));
    for step in steps {
        let action = step["action"].as_str().unwrap_or("");
        let text = step["text"].as_str();
        let fine = match action {
            "label" | "line" | "box" | "wait" => true,
            "click" => step["x"].is_number() && step["y"].is_number(),
            "type" => text.is_some_and(|t| !t.chars().any(char::is_control)),
            "press" => text.is_some_and(|t| KEYS.is_match(t)),
            _ => false,
        };
        if !fine {
            return Err(UNSUPPORTED);
        }
    }
    Ok(())
}

/// The grant. It ends when cleared; it never outlives the program.
#[derive(Default)]
pub struct WindowOnly {
    pin: Option<Target>, // the one window allowed
}

impl WindowOnly {
    pub fn clear(&mut self) {
        self.pin = None;
    }

    pub fn display(&self, active: bool) -> Result<i64, &'static str> {
        require(active)?;
        self.pin.as_ref().map(|p| p.display).ok_or(LOST)
    }

    // Is the window in front still exactly this one?
    fn check(system: &mut impl Windows, target: &Target) -> Result<(), &'static str> {
        require(system.foreground().as_ref() == Some(target))
    }

    // Exactly one picture source for the window, and it is still in front.
    fn find(system: &mut impl Windows, target: &Target) -> Result<String, &'static str> {
        let wanted = format!("window:{}:0", target.id);
        let matches = system.sources().into_iter().filter(|s| *s == wanted).count();
        require(matches == 1)?;
        Self::check(system, target)?;
        Ok(wanted)
    }

    /// Grant the window the person meant (`intended` is its tag).
    pub fn select(&mut self, system: &mut impl Windows, active: bool, intended: &str) -> Result<(), &'static str> {
        self.clear();
        require(active && !intended.is_empty())?;
        let target = system.foreground().ok_or(LOST)?;
        let number = !target.id.is_empty() && target.id.len() <= 20 && !target.id.starts_with('0') && target.id.bytes().all(|b| b.is_ascii_digit());
        require(!target.token.is_empty() && number && target.frame[2] > 0 && target.frame[3] > 0)?;
        require(intended == target.token)?;
        Self::find(system, &target)?; // publish only after checking the exact source
        self.pin = Some(target);
        Ok(())
    }

    /// The pinned window, checked again.
    pub fn verify(&self, system: &mut impl Windows, active: bool) -> Result<&Target, &'static str> {
        require(active)?;
        let pin = self.pin.as_ref().ok_or(LOST)?;
        Self::check(system, pin)?;
        Ok(pin)
    }

    /// The picture source of the pinned window.
    pub fn source(&self, system: &mut impl Windows, active: bool) -> Result<String, &'static str> {
        let pin = self.verify(system, active)?;
        Self::find(system, pin)
    }

    /// Read something, and keep it only if the window was the same before and after.
    pub fn read<T>(&self, system: &mut impl Windows, active: bool, read: impl FnOnce() -> T) -> Result<T, &'static str> {
        self.verify(system, active)?;
        let result = read();
        self.verify(system, active)?;
        Ok(result)
    }
}

#[cfg(test)]
mod tests {
    use super::*; // the code above
    use serde_json::json;

    struct Pretend {
        front: Target,
        sources: Vec<String>,
    }

    impl Windows for Pretend {
        fn foreground(&mut self) -> Option<Target> {
            Some(self.front.clone())
        }
        fn sources(&mut self) -> Vec<String> {
            self.sources.clone()
        }
    }

    #[test]
    fn grants_one_window_and_loses_it_when_it_moves() {
        let front = Target { id: "7".into(), token: "t".into(), frame: [0, 0, 10, 10], display: 1, scale: 100, rotation: 0, bounds: [0, 0, 100, 100] };
        let mut system = Pretend { front, sources: vec!["window:7:0".into()] };
        let mut grant = WindowOnly::default();
        assert!(grant.select(&mut system, true, "other").is_err());
        assert!(grant.select(&mut system, true, "t").is_ok());
        assert_eq!(grant.source(&mut system, true).unwrap(), "window:7:0");
        system.front.frame[0] = 5;
        assert_eq!(grant.read(&mut system, true, || 1), Err(LOST));
    }

    #[test]
    fn allows_only_careful_steps() {
        assert!(scoped_batch(&[json!({ "action": "type", "text": "a" }), json!({ "action": "press", "text": "Enter" })]).is_ok());
        assert_eq!(scoped_batch(&[json!({ "action": "press", "text": "ctrl+w" })]), Err(UNSUPPORTED));
        assert_eq!(scoped_batch(&[json!({ "action": "type", "text": "a\n" })]), Err(UNSUPPORTED));
    }
}
