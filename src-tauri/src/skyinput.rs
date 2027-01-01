// Sends real input: click, scroll, key combination, typed text. Ported from Opensky (app/native.js windows(),
// app/input-guard.js windowsClick), MIT, see THIRD_PARTY.md. Only the sender may call this, after the safety check.
// Also from it: the "more rights than Islet" refusal, signs that need Shift on this keyboard, and the input method switched off while typing.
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

use windows::Win32::Foundation::{CloseHandle, HANDLE, HWND, LPARAM, POINT, WPARAM}; // handles, windows, points
use windows::Win32::Security::{GetTokenInformation, TokenIntegrityLevel, TOKEN_QUERY}; // how much a program is allowed
use windows::Win32::System::Threading::{GetCurrentProcessId, OpenProcess, OpenProcessToken, PROCESS_QUERY_LIMITED_INFORMATION}; // opening a program to ask that
use windows::Win32::UI::Input::Ime::ImmGetDefaultIMEWnd; // the input method's own window
use windows::Win32::UI::Input::KeyboardAndMouse::VkKeyScanExW; // which key writes a sign on this keyboard
use windows::Win32::UI::WindowsAndMessaging::{GetCursorPos, GetGUIThreadInfo, SendMessageTimeoutW, WindowFromPoint, GUITHREADINFO, SMTO_ABORTIFHUNG}; // boxes and messages

// How much Windows allows a program (its integrity level). None = unknown.
fn rights(process: u32) -> Option<u32> {
    unsafe {
        let program = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, process).ok()?; // open it just to ask
        let mut token = HANDLE::default(); // its pass card
        let mut data = [0u32; 24]; // room for the answer (96 bytes)
        let mut size = 0u32; // how much of it was filled
        let read = OpenProcessToken(program, TOKEN_QUERY, &mut token).is_ok()
            && GetTokenInformation(token, TokenIntegrityLevel, Some(data.as_mut_ptr().cast()), 96, &mut size).is_ok(); // ask for the level
        if !token.is_invalid() {
            let _ = CloseHandle(token); // give the card back
        }
        let _ = CloseHandle(program); // and the program
        (read && (12..=96).contains(&size)).then(|| data[size as usize / 4 - 1]) // the level is the last number
    }
}

// Windows silently drops input for an app with more rights (run as administrator), so say it instead.
fn may_use(window: HWND) -> Result<(), &'static str> {
    let mut process = 0u32; // the program that owns the window
    unsafe { GetWindowThreadProcessId(window, Some(&mut process)) };
    match (rights(unsafe { GetCurrentProcessId() }), rights(process)) {
        (Some(own), Some(theirs)) if theirs > own => Err(BLOCKED), // it is above us
        _ => Ok(()), // same or lower, or unknown
    }
}

// The box that has the keyboard, or the window in front if there is none.
fn focused() -> HWND {
    let mut state = GUITHREADINFO { cbSize: std::mem::size_of::<GUITHREADINFO>() as u32, ..Default::default() }; // Windows needs the size
    match unsafe { GetGUIThreadInfo(0, &mut state) } {
        Ok(()) if !state.hwndFocus.is_invalid() => state.hwndFocus, // the box
        _ => unsafe { GetForegroundWindow() }, // the window
    }
}

// Japanese and Taiwan Chinese input methods would keep our letters as an unfinished word. Switch one that is on off; returns the window to switch back on.
fn ime_off() -> Option<HWND> {
    unsafe {
        let window = focused(); // where the text goes
        let language = GetKeyboardLayout(GetWindowThreadProcessId(window, None)).0 as usize & 0xffff; // its keyboard language
        if language != 0x411 && language != 0x404 {
            return None; // others leave our letters alone
        }
        let ime = ImmGetDefaultIMEWnd(window); // the input method window
        if ime.is_invalid() || ime_ask(ime, 5, 0) == 0 {
            return None; // none, or already off
        }
        ime_ask(ime, 6, 0); // switch it off
        Some(ime)
    }
}

// One question to the input method (5 = is it on, 6 = set on or off). Never waits for a frozen app.
fn ime_ask(ime: HWND, what: usize, value: isize) -> usize {
    let mut answer = 0usize; // what it says
    unsafe { SendMessageTimeoutW(ime, 0x283, WPARAM(what), LPARAM(value), SMTO_ABORTIFHUNG, 100, Some(&mut answer)) }; // 0x283 = input method control
    answer
}

// The usual key for / writes # on a German keyboard. For a sign pressed alone, use the key (and Shift, Ctrl, Alt) of this keyboard.
fn sign_keys(text: &str) -> Option<Vec<u16>> {
    let sign = match text {
        "=" | "," | "." | "/" | "[" | "]" | "-" => text.as_bytes()[0] as u16, // only these signs move around
        _ => return None,
    };
    let found = unsafe { VkKeyScanExW(sign, GetKeyboardLayout(GetWindowThreadProcessId(focused(), None))) }; // ask this keyboard
    with_held(found)
}

// Windows' answer (low byte = key, high byte = Shift 1, Ctrl 2, Alt 4) as keys to hold, then the key.
fn with_held(found: i16) -> Option<Vec<u16>> {
    let held = found >> 8; // what must be held
    if !(0..=7).contains(&held) {
        return None; // no key has it, or it needs something else
    }
    let mut keys: Vec<u16> = [(2, 17), (4, 18), (1, 16)].iter().filter(|(bit, _)| held & bit != 0).map(|&(_, key)| key).collect(); // Ctrl, Alt, Shift
    keys.push(found as u16 & 0xff); // the key itself goes last
    Some(keys)
}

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
    may_use(unsafe { GetForegroundWindow() })?; // the app in front
    may_use(unsafe { WindowFromPoint(POINT { x: at.0, y: at.1 }) })?; // and the window under the spot
    send(&click_events(at, area, right, swapped, count).ok_or(STALE)?)
}

// Turn the wheel. Above zero = down, as the model says it.
pub fn scroll(dy: i32) -> Result<(), &'static str> {
    let mut at = POINT::default(); // where the pointer is
    unsafe { GetCursorPos(&mut at) }.map_err(|_| STALE)?;
    may_use(unsafe { GetForegroundWindow() })?; // the app in front
    may_use(unsafe { WindowFromPoint(at) })?; // and the window under the pointer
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
    let codes = sign_keys(text).or_else(|| chord(text)).ok_or("Unsupported shortcut")?; // this keyboard's key first
    may_use(unsafe { GetForegroundWindow() })?; // checked before any key goes down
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
    may_use(unsafe { GetForegroundWindow() })?; // the app must accept our input
    let ime = ime_off(); // input method off for the text
    let result = text.encode_utf16().try_for_each(|unit| {
        check()?;
        if unit == b'\n' as u16 && in_browser() {
            press_keys("shift+enter")?;
        } else {
            send(&letter(unit))?;
        }
        Ok(())
    });
    if let Some(ime) = ime {
        ime_ask(ime, 6, 1); // switch it back on, even after an error
    }
    result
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

    #[test]
    fn a_shifted_sign_holds_its_keys() {
        assert_eq!(with_held(0x0137), Some(vec![16, 0x37])); // Shift + 7
        assert_eq!(with_held(0x00BF), Some(vec![0xBF])); // plain key
        assert_eq!(with_held(-1), None); // no key writes it
    }
}
