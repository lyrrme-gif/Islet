// The one shortcut that opens Opensky from any app, ported from app/hotkey.js (MIT).
// Shortcuts are written like "Control+Space". Not used by the engine yet.
// Left out: the Mac parts (its own list of taken shortcuts, symbols, French number keys).

/// The keys held and the last key.
#[derive(Debug, PartialEq)]
pub struct Shortcut<'a> {
    pub keys: Vec<&'a str>, // Control, Alt, Shift
    pub key: &'a str,       // the key pressed with them
}

const MODIFIERS: [&str; 5] = ["Command", "Control", "Alt", "Shift", "Super"]; // keys that are held
const NAMED: [&str; 7] = ["Space", "Enter", "Tab", "Up", "Down", "Left", "Right"]; // keys with a name
/// Tried in this order when nothing was saved.
pub const STANDARDS: [&str; 3] = ["Control+Space", "Alt+Space", "Control+Alt+Space"];

// F1 to F24.
fn function_key(key: &str) -> bool {
    key.strip_prefix('F').filter(|n| !n.starts_with(['0', '+'])).and_then(|n| n.parse::<u8>().ok()).is_some_and(|n| (1..=24).contains(&n))
}

/// Is this a shortcut we can use on Windows?
pub fn parse(value: &str) -> Option<Shortcut<'_>> {
    let mut keys: Vec<&str> = value.split('+').collect();
    let key = keys.pop()?; // the last one is the key itself
    let letter = key.len() == 1 && key.chars().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit());
    let repeated = keys.iter().enumerate().any(|(i, k)| !MODIFIERS.contains(k) || keys[..i].contains(k));
    if keys.is_empty() || repeated || !(NAMED.contains(&key) || letter || function_key(key)) {
        return None;
    }
    // Shift alone would catch ordinary typing. Windows keeps its own key.
    if keys.iter().all(|k| *k == "Shift") && !function_key(key) {
        return None;
    }
    if keys.contains(&"Command") || keys.contains(&"Super") {
        return None;
    }
    Some(Shortcut { keys, key })
}

/// The words printed on the keyboard.
pub fn labels(value: &str) -> Vec<String> {
    let Some(shortcut) = parse(value) else { return Vec::new() };
    shortcut.keys.iter().chain([&shortcut.key]).map(|k| if *k == "Control" { "Ctrl".into() } else { k.to_string() }).collect()
}

/// What registers shortcuts with Windows.
pub trait Keys {
    fn register(&mut self, value: &str) -> bool; // false = another app has it
    fn unregister(&mut self, value: &str);
    fn is_registered(&self, value: &str) -> bool;
}

/// Why new keys were not taken.
#[derive(Debug, PartialEq)]
pub enum Refused {
    Unsuitable, // not a usable shortcut
    Taken,      // another app has it
    Unsaved,    // could not be written to settings
}

/// Holds the current shortcut.
#[derive(Default)]
pub struct Hotkey {
    pub current: Option<String>, // the registered keys
    pub lost: bool,              // the saved keys stopped being available
    paused: bool,                // someone is pressing new keys
}

impl Hotkey {
    /// Register the saved keys, or the first standard ones that are free.
    pub fn start(&mut self, keys: &mut impl Keys, saved: &str) -> Option<String> {
        if self.current.is_some() {
            return self.current.clone();
        }
        let wanted = parse(saved).map(|_| saved);
        for value in wanted.into_iter().chain(STANDARDS.into_iter().filter(|s| Some(*s) != wanted)) {
            if keys.register(value) {
                self.current = Some(value.to_string());
                if self.paused {
                    keys.unregister(value);
                }
                self.lost = wanted.is_some() && value != saved; // say so
                return self.current.clone();
            }
        }
        None
    }

    /// While new keys are being pressed, the old ones must not hide the window.
    pub fn pause(&mut self, keys: &mut impl Keys) {
        self.paused = true;
        if let Some(current) = &self.current {
            keys.unregister(current);
        }
    }

    pub fn resume(&mut self, keys: &mut impl Keys) {
        self.paused = false;
        let Some(current) = &self.current else { return };
        if !keys.is_registered(current) && !keys.register(current) {
            self.current = None; // another app claimed them meanwhile
            self.lost = true;
        }
    }

    /// Take new keys. The old ones stay until the new ones are registered and saved.
    pub fn change(&mut self, keys: &mut impl Keys, value: &str, save: impl FnOnce(&str) -> bool) -> Result<(), Refused> {
        if parse(value).is_none() {
            self.resume(keys);
            return Err(Refused::Unsuitable);
        }
        let same = self.current.as_deref() == Some(value);
        self.resume(keys);
        let got = if same { self.current.is_some() } else { keys.register(value) };
        if !got {
            return Err(Refused::Taken);
        }
        if !save(value) {
            if !same {
                keys.unregister(value);
            }
            return Err(Refused::Unsaved);
        }
        if let Some(old) = self.current.as_deref().filter(|_| !same) {
            keys.unregister(old);
        }
        self.current = Some(value.to_string());
        self.lost = false;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*; // the code above

    // Pretend Windows: registered keys, and keys another app holds.
    #[derive(Default)]
    struct Pretend {
        on: Vec<String>,    // ours
        taken: Vec<String>, // theirs
    }

    impl Keys for Pretend {
        fn register(&mut self, v: &str) -> bool {
            let free = !self.taken.iter().any(|t| t == v);
            if free {
                self.on.push(v.into());
            }
            free
        }
        fn unregister(&mut self, v: &str) {
            self.on.retain(|o| o != v);
        }
        fn is_registered(&self, v: &str) -> bool {
            self.on.iter().any(|o| o == v)
        }
    }

    #[test]
    fn accepts_only_usable_keys() {
        assert!(parse("Control+Space").is_some() && parse("Shift+F5").is_some() && parse("Control+Alt+K").is_some());
        for bad in ["Space", "Shift+A", "Super+A", "Command+A", "Control+Control+A", "Control+a", "Control+F25", "Control+F05", "Hyper+A"] {
            assert_eq!(parse(bad), None, "{bad}");
        }
        assert_eq!(labels("Control+Space"), ["Ctrl", "Space"]);
    }

    #[test]
    fn keeps_the_old_keys_until_the_new_ones_work() {
        let mut keys = Pretend { taken: vec!["Control+Space".into()], ..Pretend::default() };
        let mut hotkey = Hotkey::default();
        assert_eq!(hotkey.start(&mut keys, "Control+Space").as_deref(), Some("Alt+Space"));
        assert!(hotkey.lost);
        assert_eq!(hotkey.change(&mut keys, "Control+Space", |_| true), Err(Refused::Taken));
        assert_eq!(hotkey.change(&mut keys, "Control+K", |_| false), Err(Refused::Unsaved));
        assert_eq!(keys.on, ["Alt+Space"]);
        assert_eq!(hotkey.change(&mut keys, "Control+K", |_| true), Ok(()));
        assert_eq!(keys.on, ["Control+K"]);
    }
}
