// Sends real input: click, scroll, key combination, typed text. Ported from Opensky (app/native.js windows(),
// app/input-guard.js windowsClick), MIT, see THIRD_PARTY.md. Only the sender may call this, after the safety check.
// NOT ported: Opensky's "that app has more rights than us" warning (Windows silently drops the input then).
#![allow(dead_code)] // not used by the engine yet

use crate::skyguard::STALE; // "the target changed"
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyboardLayout, MapVirtualKeyExW, SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, INPUT_MOUSE, KEYBDINPUT, KEYEVENTF_EXTENDEDKEY, KEYEVENTF_KEYUP,
    KEYEVENTF_UNICODE, KEYBD_EVENT_FLAGS, MAPVK_VK_TO_VSC, MOUSEEVENTF_ABSOLUTE, MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP, MOUSEEVENTF_MOVE,
    MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP, MOUSEEVENTF_VIRTUALDESK, MOUSEEVENTF_WHEEL, MOUSEINPUT, MOUSE_EVENT_FLAGS, VIRTUAL_KEY,
}; // making input
use windows::Win32::UI::WindowsAndMessaging::{
    GetClassNameW, GetForegroundWindow, GetSystemMetrics, GetWindowThreadProcessId, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN, SM_SWAPBUTTON, SM_XVIRTUALSCREEN,
    SM_YVIRTUALSCREEN,
}; // the screens and the window in front

const BLOCKED: &str = "Windows did not let Islet send that.";

// A point on one side of all the screens, as Windows wants it (0 to 65535). None = it would land on another dot.
fn step(value: i32, size: i32) -> Option<i32> {
    if value < 0 || value >= size {
        return None;
    }
    let (value, size) = (value as i64, size as i64);
    let encoded = (value * 65536 + size - 1) / size; // round up
    (encoded < 65536 && encoded * size / 65536 == value).then_some(encoded as i32)
}

// One mouse event.
fn mouse(x: i32, y: i32, data: i32, flags: MOUSE_EVENT_FLAGS) -> INPUT {
    INPUT { r#type: INPUT_MOUSE, Anonymous: INPUT_0 { mi: MOUSEINPUT { dx: x, dy: y, mouseData: data as u32, dwFlags: flags, time: 0, dwExtraInfo: 0 } } }
}

// One key event.
fn keyboard(code: u16, scan: u16, flags: KEYBD_EVENT_FLAGS) -> INPUT {
    INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: VIRTUAL_KEY(code), wScan: scan, dwFlags: flags, time: 0, dwExtraInfo: 0 } } }
}

// Hand events to Windows. All or an error.
fn send(events: &[INPUT]) -> Result<(), &'static str> {
    let taken = unsafe { SendInput(events, std::mem::size_of::<INPUT>() as i32) } as usize;
    if taken == events.len() {
        Ok(())
    } else {
        Err(BLOCKED)
    }
}

// A move to the spot, then down and up "count" times. "area" is all screens: left, top, width, height.
fn click_events((x, y): (i32, i32), [left, top, width, height]: [i32; 4], right: bool, swapped: bool, count: u32) -> Option<Vec<INPUT>> {
    let place = MOUSEEVENTF_MOVE | MOUSEEVENTF_ABSOLUTE | MOUSEEVENTF_VIRTUALDESK;
    let mut events = vec![mouse(step(x - left, width)?, step(y - top, height)?, 0, place)];
    // With swapped mouse buttons, Windows also swaps what a program sends.
    let (down, up) = if right != swapped { (MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP) } else { (MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP) };
    for _ in 0..count {
        events.extend([mouse(0, 0, 0, down), mouse(0, 0, 0, up)]);
    }
    Some(events)
}

// Click at a spot given in real screen dots. "right" = right button, "count" 2 = double click.
pub fn click(at: (i32, i32), right: bool, count: u32) -> Result<(), &'static str> {
    let (area, swapped) = unsafe {
        ([SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN].map(|m| GetSystemMetrics(m)), GetSystemMetrics(SM_SWAPBUTTON) != 0)
    };
    send(&click_events(at, area, right, swapped, count).ok_or(STALE)?)
}

// Turn the wheel. Above zero = down, as the model says it.
pub fn scroll(dy: i32) -> Result<(), &'static str> {
    send(&[mouse(0, 0, -dy, MOUSEEVENTF_WHEEL)])
}

// The Windows number of a named key. None = not a key the model may press.
fn code(name: &str) -> Option<u16> {
    let found = match name {
        "enter" => 13,
        "tab" => 9,
        "space" => 32,
        "escape" => 27,
        "backspace" => 8,
        "delete" => 46,
        "left" => 37,
        "up" => 38,
        "right" => 39,
        "down" => 40,
        "home" => 36,
        "end" => 35,
        "pageup" => 33,
        "pagedown" => 34,
        "primary" | "ctrl" => 17,
        "shift" => 16,
        "alt" => 18,
        "meta" => 91,
        "-" => 189,
        "=" => 187,
        "," => 188,
        "." => 190,
        "/" => 191,
        "[" => 219,
        "]" => 221,
        other => match other.as_bytes() {
            [letter @ b'a'..=b'z'] => (*letter - b'a') as u16 + 65,
            [digit @ b'0'..=b'9'] => *digit as u16,
            _ => return None,
        },
    };
    Some(found)
}

// The keys of a combination such as "ctrl+shift+t": up to 5, all but the last a modifier.
fn chord(text: &str) -> Option<Vec<u16>> {
    let names: Vec<&str> = text.split('+').collect();
    let modifiers = ["primary", "meta", "shift", "ctrl", "alt"];
    if names.len() > 5 || names[..names.len() - 1].iter().any(|name| !modifiers.contains(name)) {
        return None;
    }
    names.into_iter().map(code).collect()
}

// Page Up to the arrows, Delete and the Windows key need the "extended" mark, or Num Lock changes them.
fn extended(code: u16) -> bool {
    matches!(code, 33..=40 | 46 | 91)
}

// One named key going down or up, with the scan code of the keyboard in front (games and remote desktops read that).
fn key(code: u16, down: bool) -> INPUT {
    let scan = unsafe {
        let layout = GetKeyboardLayout(GetWindowThreadProcessId(GetForegroundWindow(), None));
        MapVirtualKeyExW(code as u32, MAPVK_VK_TO_VSC, Some(layout)) as u16 & 0xff
    };
    let mut flags = KEYBD_EVENT_FLAGS(0);
    if extended(code) {
        flags |= KEYEVENTF_EXTENDEDKEY;
    }
    if !down {
        flags |= KEYEVENTF_KEYUP;
    }
    keyboard(code, scan, flags)
}

// Press a combination: hold the keys in order, let go in reverse. A key that went down always comes up again.
pub fn press_keys(text: &str) -> Result<(), &'static str> {
    let codes = chord(text).ok_or("Unsupported shortcut")?;
    let mut held = Vec::new();
    let mut result = Ok(());
    for code in codes {
        result = send(&[key(code, true)]);
        if result.is_err() {
            break;
        }
        held.push(code);
    }
    for code in held.into_iter().rev() {
        result = result.and(send(&[key(code, false)])); // try every release, keep the first error
    }
    result
}

// Is it a web page that gets the text?
fn in_browser() -> bool {
    let mut name = [0u16; 64];
    let length = unsafe { GetClassNameW(GetForegroundWindow(), &mut name) }.max(0) as usize;
    let class = String::from_utf16_lossy(&name[..length]);
    class.starts_with("Chrome_") || class.starts_with("Mozilla")
}

// The two events that type one character unit, whatever the keyboard layout is.
fn letter(unit: u16) -> [INPUT; 2] {
    [keyboard(0, unit, KEYEVENTF_UNICODE), keyboard(0, unit, KEYEVENTF_UNICODE | KEYEVENTF_KEYUP)]
}

// Type text one unit at a time. "check" runs before each, so the person can take over in the middle.
// In a browser a new line is Shift+Enter, because Enter alone could send a half-written message.
pub fn type_text(text: &str, check: &mut dyn FnMut() -> Result<(), &'static str>) -> Result<(), &'static str> {
    for unit in text.encode_utf16() {
        check()?;
        if unit == b'\n' as u16 && in_browser() {
            press_keys("shift+enter")?;
        } else {
            send(&letter(unit))?;
        }
    }
    Ok(())
}

// Checks run by "cargo test skyinput". They only look at what WOULD be sent: nothing is pressed.
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_click_lands_on_exactly_that_dot() {
        for x in [0, 1, 959, 1919] {
            assert_eq!(step(x, 1920).map(|e| e as i64 * 1920 / 65536), Some(x as i64));
        }
        assert_eq!((step(-1, 1920), step(1920, 1920)), (None, None));
        assert_eq!(click_events((10, 10), [0, 0, 100, 100], false, false, 2).map(|e| e.len()), Some(5));
        assert!(click_events((100, 10), [0, 0, 100, 100], false, false, 1).is_none()); // off the screens
    }

    #[test]
    fn only_known_combinations_are_pressed() {
        assert_eq!(chord("ctrl+shift+t"), Some(vec![17, 16, 84]));
        assert_eq!(chord("enter"), Some(vec![13]));
        assert_eq!(chord("a+b"), None); // only modifiers may be held
        assert_eq!(chord("f4"), None);
        assert!(extended(46) && !extended(13));
    }
}
