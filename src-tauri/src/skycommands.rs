// skycommands.rs: how spoken or typed words become a command. A Rust translation of Opensky's app/commands.js, MIT, licence notice in THIRD_PARTY.md.
// Ported so far: app nicknames and keyboard shortcut names. Not used by the engine yet.

// Names people and models use for the same program ("google chrome" means chrome).
const APP_ALIASES: [(&str, &str); 17] = [("safari", "browser"), ("web browser", "browser"), ("default browser", "browser"), ("google chrome", "chrome"), ("microsoft edge", "edge"), ("microsoft word", "word"), ("microsoft excel", "excel"), ("microsoft teams", "teams"), ("visual studio code", "vscode"), ("vs code", "vscode"), ("finder", "files"), ("file explorer", "files"), ("system settings", "settings"), ("system preferences", "settings"), ("photo booth", "camera"), ("apple music", "music"), ("windows explorer", "files")];
// Other spellings of key names, and the one we keep.
const KEY_ALIASES: [(&str, &str); 45] = [("control", "ctrl"), ("ctl", "ctrl"), ("cmd", "primary"), ("command", "primary"), ("win", "meta"), ("windows", "meta"), ("super", "meta"), ("os", "meta"), ("gui", "meta"), ("option", "alt"), ("opt", "alt"), ("return", "enter"), ("cr", "enter"), ("esc", "escape"), ("del", "delete"), ("bs", "backspace"), ("spacebar", "space"), ("space bar", "space"), ("arrowup", "up"), ("arrow_up", "up"), ("arrow up", "up"), ("arrowdown", "down"), ("arrow_down", "down"), ("arrow down", "down"), ("arrowleft", "left"), ("arrow_left", "left"), ("arrow left", "left"), ("arrowright", "right"), ("arrow_right", "right"), ("arrow right", "right"), ("pgup", "pageup"), ("page_up", "pageup"), ("page up", "pageup"), ("prior", "pageup"), ("pgdn", "pagedown"), ("page_down", "pagedown"), ("page down", "pagedown"), ("next", "pagedown"), ("equal", "="), ("equals", "="), ("minus", "-"), ("dash", "-"), ("hyphen", "-"), ("comma", ","), ("period", ".")];
// The rest of the same list.
const MORE_KEY_ALIASES: [(&str, &str); 7] = [("dot", "."), ("slash", "/"), ("forwardslash", "/"), ("bracketleft", "["), ("leftbracket", "["), ("bracketright", "]"), ("rightbracket", "]")];
// The keys that hold others down.
const MODIFIERS: [&str; 5] = ["primary", "ctrl", "alt", "shift", "meta"];
// Keys with a word for a name.
const NAMED_KEYS: [&str; 13] = ["space", "enter", "tab", "escape", "backspace", "delete", "home", "end", "left", "right", "up", "down", "pageup"];

// Capitals and doubled spaces do not matter.
fn tidy(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase()
}

// The program meant by a name.
pub fn app_name(text: &str) -> String {
    let name = tidy(text);
    let name = name.strip_suffix(".app").unwrap_or(&name);
    APP_ALIASES.iter().find(|(from, _)| *from == name).map_or(name, |(_, to)| to).to_string()
}

// Write a shortcut one way. Empty parts stay, so "ctrl++a" is refused later instead of being repaired.
pub fn normalize_shortcut(value: &str) -> String {
    tidy(value)
        .split('+')
        .map(str::trim)
        .map(|part| KEY_ALIASES.iter().chain(MORE_KEY_ALIASES.iter()).find(|(from, _)| *from == part).map_or(part, |(_, to)| to))
        .collect::<Vec<_>>()
        .join("+")
}

// Is it one key, or up to four held keys and one key? Held keys alone do not count.
pub fn is_chord(value: &str) -> bool {
    let lower = value.to_lowercase();
    let parts: Vec<&str> = lower.split('+').map(str::trim).collect();
    let Some((key, held)) = parts.split_last() else { return false };
    let one_sign = key.len() == 1 && key.chars().all(|c| c.is_ascii_alphanumeric() || ",./=[]-".contains(c));
    held.len() <= 4 && held.iter().all(|h| MODIFIERS.contains(h)) && (one_sign || NAMED_KEYS.contains(key) || *key == "pagedown")
}

// Checks run by "cargo test skycommands".
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn names_and_keys() {
        assert_eq!(app_name("  Google   Chrome.app"), "chrome");
        assert_eq!(app_name("Spotify"), "spotify");
        assert_eq!(normalize_shortcut("Control + Page Down"), "ctrl+pagedown");
        assert!(is_chord("ctrl+shift+p") && is_chord("enter") && is_chord("primary+."));
        assert!(!is_chord("ctrl") && !is_chord("ctrl++a") && !is_chord("+delete") && !is_chord("hello"));
    }
}
