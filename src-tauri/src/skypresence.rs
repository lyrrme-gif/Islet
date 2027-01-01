// What the tray menu offers and where it opens, ported from app/presence.js (MIT).
// Not used by the engine yet: Islet's tray menu is its own.
// Left out: the tray icon, taskbar button and menu window (Tauri's and Islet's job), Mac parts.

/// One line of the menu. An empty `id` is a dividing line.
#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    pub id: String,
    pub label: String,
    pub hint: String, // the shortcut shown beside it
}

/// What is going on right now.
#[derive(Default)]
pub struct State {
    pub busy: bool,              // a task is running
    pub listening: Option<bool>, // None = no voice
    pub fix: Option<Entry>,      // something that needs fixing
    pub keys: Vec<String>,       // the keys that open the bar
    pub updates: bool,           // can check for updates
    pub update_ready: bool,      // one is waiting
    pub settings: bool,          // has a settings window
}

fn entry(id: &str, label: &str) -> Entry {
    Entry { id: id.into(), label: label.into(), hint: String::new() }
}

/// The entries that make sense now: what needs fixing, Stop, then everything else.
pub fn entries(state: &State) -> Vec<Entry> {
    let mut list: Vec<Entry> = state.fix.iter().cloned().collect();
    if state.busy {
        list.push(entry("stop", "Stop"));
    }
    list.push(Entry { hint: state.keys.join(" + "), ..entry("show", "Ask Islet") });
    if let Some(listening) = state.listening.filter(|_| !state.busy) {
        list.push(if listening { entry("stop", "Stop listening") } else { entry("listen", "Start listening") });
    }
    list.push(entry("", ""));
    if state.settings {
        list.push(entry("settings", "Settings\u{2026}"));
    }
    if state.updates {
        list.push(entry("updates", if state.update_ready { "Restart to update" } else { "Check for updates" }));
    }
    if list.last().is_some_and(|e| !e.id.is_empty()) {
        list.push(entry("", ""));
    }
    list.push(entry("quit", "Quit Islet"));
    list
}

/// Only what the menu offered may be chosen.
pub fn offered(state: &State, id: &str) -> bool {
    !id.is_empty() && entries(state).iter().any(|e| e.id == id)
}

/// Where the menu goes: next to its icon and 10 inside the screen.
/// Rectangles are [left, top, width, height]; `bounds` is the whole screen, `work` without the taskbar.
pub fn beside(icon: [i32; 4], width: i32, height: i32, bounds: [i32; 4], work: [i32; 4]) -> [i32; 4] {
    let middle = (icon[0] + icon[2] / 2, icon[1] + icon[3] / 2);
    let top = middle.1 < bounds[1] + bounds[3] / 2; // is the icon in the upper half?
    let x = (middle.0 - width / 2).min(work[0] + work[2] - width - 10).max(work[0] + 10);
    let y = if top {
        (work[1] + 5).max(icon[1] + icon[3] + 5) // below the icon
    } else {
        (work[1] + work[3] - height - 10).min(icon[1] - height - 10) // above it
    };
    [x, y, width, height]
}

#[cfg(test)] // only built for tests
mod tests {
    use super::*; // the code above

    #[test]
    fn lists_what_makes_sense() {
        let state = State { busy: true, listening: Some(true), settings: true, ..State::default() };
        let ids: Vec<String> = entries(&state).into_iter().map(|e| e.id).collect();
        assert_eq!(ids, ["stop", "show", "", "settings", "", "quit"]);
        assert!(offered(&state, "quit") && !offered(&state, "listen") && !offered(&state, ""));
    }

    #[test]
    fn stays_inside_the_screen() {
        let screen = [0, 0, 1920, 1080];
        let work = [0, 0, 1920, 1040];
        assert_eq!(beside([1900, 1050, 20, 20], 250, 100, screen, work), [1660, 930, 250, 100]);
        assert_eq!(beside([0, 0, 20, 20], 250, 100, screen, work), [10, 25, 250, 100]);
    }
}
