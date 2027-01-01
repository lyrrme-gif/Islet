// When the bar hides, comes back and lets go of the keyboard, ported from app/visibility.js (MIT).
// Not used by the engine yet.
// Left out: the Hyprland and Mac parts; always-on-top and page messages (Tauri does those);
// the 200 ms timer that watches the front window (the caller runs its own).

/// What we need from our own window.
pub trait Bar {
    fn visible(&self) -> bool; // is it on screen?
    fn focused(&self) -> bool; // does it have the keyboard?
    fn bounds(&self) -> [f64; 4]; // left, top, width, height
    fn hide(&mut self); // take it off the screen
    fn show_quietly(&mut self); // show it without taking the keyboard
    fn blur(&mut self); // drop the keyboard
}

/// Only a window we parked ourselves is brought back.
#[derive(Default)] // starts with nothing parked
pub struct Visibility {
    parked: bool, // did we hide it ourselves?
}

impl Visibility {
    // Hide it for a moment. `point` = only when this spot lies under the window.
    pub fn park(&mut self, win: &mut impl Bar, point: Option<(f64, f64)>) -> bool {
        if !win.visible() || win.focused() {
            return false; // already gone, or the person is using it
        }
        if let Some((x, y)) = point {
            let [left, top, width, height] = win.bounds(); // where the window is
            if x < left || y < top || x >= left + width || y >= top + height {
                return false; // the spot is not covered
            }
        }
        self.parked = true; // remember that we did it
        win.hide(); // now hide
        true // it is parked
    }

    // Show a parked window for a question, or hide it again before checking the target.
    pub fn review(&self, win: &mut impl Bar, visible: bool) {
        if !self.parked {
            return; // not ours to move
        }
        if visible {
            win.show_quietly(); // show the question
        } else if !win.focused() {
            win.hide(); // hide, unless the person took the keyboard
        }
    }

    // Bring back what we parked.
    pub fn restore(&mut self, win: &mut impl Bar) {
        if !self.parked {
            return; // the person hid it: leave it
        }
        self.parked = false; // no longer parked
        if !win.visible() {
            win.show_quietly(); // back on screen
        }
    }

    // Automatic listening can hand the keyboard back before the first paint.
    pub fn show_on_ready(&self, win: &mut impl Bar, listening: bool, activate: impl FnOnce()) {
        if !listening {
            activate(); // the person asked for it: take the keyboard
        } else if !self.parked && !win.visible() {
            win.show_quietly(); // listening: show only
        }
    }
}

/// The part of a screen that a window covers, as [left, top, width, height] from 0 to 1.
pub fn coverage(window: [f64; 4], screen: [f64; 4]) -> Option<[f64; 4]> {
    // One direction at a time: where it starts and how long it is.
    let part = |start: f64, size: f64, from: f64, length: f64| {
        let low = ((start - from) / length).max(0.0); // cut at the near edge
        let high = ((start + size - from) / length).min(1.0); // cut at the far edge
        (high > low).then_some((low, high - low)) // nothing when off the screen
    };
    let across = part(window[0], window[2], screen[0], screen[2])?; // sideways
    let down = part(window[1], window[3], screen[1], screen[3])?; // up and down
    Some([across.0, down.0, across.1, down.1]) // the covered part
}

/// Give the keyboard back to the window the person came from. True = the bar had to be
/// hidden and shown again.
pub fn let_go<T: Copy>(win: &mut impl Bar, target: Option<T>, mut focus: impl FnMut(T) -> bool) -> bool {
    if !target.is_some_and(&mut focus) {
        win.blur(); // no luck: drop the keyboard
        if let Some(t) = target {
            focus(t); // and ask once more
        }
    }
    if !win.visible() || !win.focused() {
        return false; // the keyboard is gone from the bar
    }
    win.hide(); // Windows left it on the bar: hide
    win.show_quietly(); // show again without it
    if let Some(t) = target {
        focus(t); // last request
    }
    true // it needed the extra step
}

/// Windows can refuse the bar the keyboard although the window says it has it.
/// `front` = the window in front, None when there is none (too early to say).
pub fn true_focus(says: bool, own: u64, front: Option<u64>) -> bool {
    says && front.is_none_or(|f| f == own) // both must agree
}

#[cfg(test)] // only built for tests
mod tests {
    use super::*; // the code above

    // A pretend window.
    struct Pretend {
        visible: bool, // on screen
        focused: bool, // has the keyboard
    }

    impl Bar for Pretend {
        fn visible(&self) -> bool {
            self.visible // as set
        }
        fn focused(&self) -> bool {
            self.focused // as set
        }
        fn bounds(&self) -> [f64; 4] {
            [10.0, 10.0, 100.0, 50.0] // a fixed place
        }
        fn hide(&mut self) {
            self.visible = false; // gone
        }
        fn show_quietly(&mut self) {
            self.visible = true; // back
            self.focused = false; // without the keyboard
        }
        fn blur(&mut self) {} // Windows ignores it here
    }

    #[test]
    fn parks_and_restores_only_its_own() {
        let mut win = Pretend { visible: true, focused: false }; // shown, not in use
        let mut state = Visibility::default(); // nothing parked
        assert!(!state.park(&mut win, Some((0.0, 0.0)))); // spot not covered
        assert!(state.park(&mut win, Some((20.0, 20.0)))); // spot covered
        state.restore(&mut win); // bring it back
        assert!(win.visible); // it is back
        win.hide(); // the person hides it
        state.restore(&mut win); // not ours
        assert!(!win.visible); // stays hidden
    }

    #[test]
    fn measures_the_covered_part() {
        let screen = [0.0, 0.0, 100.0, 100.0]; // a small screen
        assert_eq!(coverage([50.0, 0.0, 100.0, 25.0], screen), Some([0.5, 0.0, 0.5, 0.25])); // half off the side
        assert_eq!(coverage([200.0, 0.0, 10.0, 10.0], screen), None); // fully off
    }

    #[test]
    fn lets_go_of_the_keyboard() {
        let mut win = Pretend { visible: true, focused: true }; // stuck with the keyboard
        assert!(let_go(&mut win, Some(1), |_| false)); // needs hide and show
        assert!(!win.focused && win.visible); // shown without it
        assert!(!true_focus(true, 1, Some(2))); // another window is in front
        assert!(true_focus(true, 1, None)); // too early to say
    }
}
