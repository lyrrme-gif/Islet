// Which box gets the keys. Ported from Opensky's Focus (app/controls/windows-helper.cs, MIT, see THIRD_PARTY.md).
// Only a scrambled name tag and a place are read. Never a name, a kind or any text.
#![allow(dead_code)] // not used by the engine yet

use crate::screencontrols; // gets UI Automation ready
use crate::skyguard::Rect; // a place on the screen
use crate::skyguardclass::Raw; // the answer the safety check understands
use sha2::{Digest, Sha256}; // makes the scrambled name tag
use windows::Win32::Foundation::{CloseHandle, FILETIME, HWND, RECT}; // handles, times and boxes
use windows::Win32::System::Ole::{SafeArrayAccessData, SafeArrayDestroy, SafeArrayGetLBound, SafeArrayGetUBound, SafeArrayUnaccessData}; // reads Windows' list of numbers
use windows::Win32::System::Threading::{GetProcessTimes, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION}; // when a program started
use windows::Win32::UI::Accessibility::{IUIAutomation, IUIAutomationElement}; // UI Automation
use windows::Win32::UI::Input::KeyboardAndMouse::IsWindowEnabled; // is the window usable
use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId, IsIconic, IsWindowVisible}; // which window is in front

// A scrambled name tag: the same thing always gives the same tag, and it cannot be read back.
pub(crate) fn tag(prefix: &str, numbers: &[i32]) -> String {
    let joined = numbers.iter().map(|n| n.to_string()).collect::<Vec<_>>().join("."); // "1.2.3"
    let bytes = Sha256::digest(format!("{prefix}:{joined}").as_bytes()); // scramble
    bytes.iter().map(|b| format!("{b:02x}")).collect() // as hex letters
}

// Windows' own number for a thing on the screen. None = it has none.
pub(crate) unsafe fn runtime_id(element: &IUIAutomationElement) -> Option<Vec<i32>> {
    let array = element.GetRuntimeId().ok()?; // a list made by Windows, we must free it
    if array.is_null() {
        return None;
    }
    let mut numbers = Vec::new(); // our own copy
    if let (Ok(first), Ok(last)) = (SafeArrayGetLBound(array, 1), SafeArrayGetUBound(array, 1)) {
        let mut data = std::ptr::null_mut(); // where the numbers are
        if SafeArrayAccessData(array, &mut data).is_ok() {
            let count = (last - first + 1).max(0) as usize; // how many
            numbers = std::slice::from_raw_parts(data as *const i32, count).to_vec();
            let _ = SafeArrayUnaccessData(array); // let go again
        }
    }
    let _ = SafeArrayDestroy(array); // free it
    (!numbers.is_empty()).then_some(numbers)
}

// When a program started. Keeps a reused program number from looking like the old program.
unsafe fn started(process: u32) -> Option<u64> {
    let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, process).ok()?; // may be refused
    let (mut made, mut ended, mut kernel, mut user) = (FILETIME::default(), FILETIME::default(), FILETIME::default(), FILETIME::default());
    let read = GetProcessTimes(handle, &mut made, &mut ended, &mut kernel, &mut user);
    let _ = CloseHandle(handle); // always give the handle back
    read.ok()?;
    Some((u64::from(made.dwHighDateTime) << 32) | u64::from(made.dwLowDateTime))
}

// Windows' box (two corners) as our box (corner and size). None = no size, nothing to see.
fn place(area: RECT) -> Option<Rect> {
    let (w, h) = (area.right - area.left, area.bottom - area.top);
    (w > 0 && h > 0).then(|| Rect { x: area.left.into(), y: area.top.into(), w: w.into(), h: h.into() })
}

// Is this window still in front, visible, usable, not minimised and still the same program's?
unsafe fn active(window: HWND, owner: u32) -> bool {
    let mut now = 0u32; // who owns it now
    GetWindowThreadProcessId(window, Some(&mut now));
    !window.is_invalid() && now == owner && GetForegroundWindow() == window && IsWindowVisible(window).as_bool() && IsWindowEnabled(window).as_bool() && !IsIconic(window).as_bool()
}

// The box with the keys inside the window in front, if there is one that is not ours and not the window itself.
unsafe fn field(automation: &IUIAutomation, root: &IUIAutomationElement, window: &str) -> Option<(String, Rect)> {
    let element = automation.GetFocusedElement().ok()?;
    let process = element.CurrentProcessId().ok()?;
    if process as u32 == std::process::id() || !element.CurrentHasKeyboardFocus().ok()?.as_bool() {
        return None;
    }
    if automation.CompareElements(&element, root).ok()?.as_bool() {
        return None; // the window itself, not a box in it
    }
    let area = place(element.CurrentBoundingRectangle().ok()?)?;
    Some((tag(window, &runtime_id(&element)?), area))
}

// The window's name tag: made from its program, when that started, and the window itself.
pub(crate) unsafe fn window_tag(root: &IUIAutomationElement, window: HWND, owner: u32) -> Option<String> {
    let prefix = format!("{owner}:{}:{}", started(owner)?, window.0 as isize);
    Some(tag(&prefix, &runtime_id(root)?))
}

// Read it on this thread. None = no other app's window can be read. Places are in real screen dots.
unsafe fn collect() -> Option<Raw> {
    let automation = screencontrols::start().ok()?;
    let window = GetForegroundWindow();
    let mut owner = 0u32; // the program the window belongs to
    GetWindowThreadProcessId(window, Some(&mut owner));
    if owner == 0 || owner == std::process::id() || !active(window, owner) {
        return None;
    }
    let root = automation.ElementFromHandle(window).ok()?;
    // Our own, a password or a hidden window is not read at all.
    if root.CurrentProcessId().ok()? as u32 == std::process::id() || root.CurrentIsPassword().ok()?.as_bool() || root.CurrentIsOffscreen().ok()?.as_bool() {
        return None;
    }
    let name = window_tag(&root, window, owner)?;
    let frame = place(root.CurrentBoundingRectangle().ok()?);
    let field = field(&automation, &root, &name);
    // The person switched windows meanwhile: the answer would be about the wrong one.
    active(window, owner).then(|| Raw { window: Some(name), source: None, bounds: None, frame, field })
}

// Ask who has the keyboard. A program that hangs can block UI Automation, so wait 1 second at most.
pub fn read() -> Option<Raw> {
    let (send, receive) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = send.send(unsafe { collect() });
    });
    receive.recv_timeout(std::time::Duration::from_secs(1)).ok().flatten()
}

// Checks run by "cargo test skyfocus".
#[cfg(test)]
mod tests {
    use super::*;

    // The same thing gives the same tag; another thing or window gives another.
    #[test]
    fn tags_are_steady() {
        assert_eq!(tag("a", &[1, 2]), tag("a", &[1, 2]));
        assert_ne!(tag("a", &[1, 2]), tag("a", &[12]));
        assert_ne!(tag("a", &[1]), tag("b", &[1]));
        assert_eq!(tag("a", &[1]).len(), 64);
    }

    // A box with no size is no box.
    #[test]
    fn empty_boxes_are_dropped() {
        assert!(place(RECT { left: 5, top: 5, right: 5, bottom: 9 }).is_none());
        assert_eq!(place(RECT { left: 1, top: 2, right: 4, bottom: 8 }), Some(Rect { x: 1.0, y: 2.0, w: 3.0, h: 6.0 }));
    }

    // Live check with Notepad (prints only yes / no): cargo test skyfocus -- --ignored --nocapture
    #[test]
    #[ignore]
    fn reads_who_has_the_keyboard() {
        let _ = std::process::Command::new("notepad.exe").spawn();
        std::thread::sleep(std::time::Duration::from_secs(3));
        let answer = read();
        println!("window: {}, box: {}", answer.is_some(), answer.is_some_and(|a| a.field.is_some()));
    }
}
