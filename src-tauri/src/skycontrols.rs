// The simple look-only calls of the safety check's "Controls": the window in front, its program, picture delay, screen size.
// Ported from Opensky (app/controls/front.js, app/native.js, app/main.js frontNow, app/pointer.js pictureLag), MIT, see THIRD_PARTY.md.
// Nothing here presses or changes anything.
#![allow(dead_code)] // not used by the engine yet

use crate::skyguard::Rect; // a place on the screen
use windows::core::PWSTR; // a text buffer Windows writes into
use windows::Win32::Foundation::{CloseHandle, HWND}; // handles
use windows::Win32::System::Threading::{OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION}; // a program's file name
use windows::Win32::UI::WindowsAndMessaging::{GetClassNameW, GetForegroundWindow, GetWindowThreadProcessId}; // which window is in front

// How late a picture of the screen can be on Windows, in ms (measured by Opensky).
pub const LAG: u64 = 120;

// The taskbar can hold the keyboard for a moment while Windows moves between programs.
fn passing(class: &str) -> bool {
    matches!(class, "Shell_TrayWnd" | "Shell_SecondaryTrayWnd" | "NotifyIconOverflowWindow" | "TopLevelWindowForOverflowXamlIsland")
}

// The last part of a path: "C:\Apps\notepad.exe" gives "notepad.exe". None if there is nothing.
fn file_name(path: &str) -> Option<String> {
    path.rsplit('\\').next().filter(|name| !name.is_empty()).map(str::to_string)
}

// The window in front, as its number written out. None = there is none, or it is only the taskbar.
pub fn in_front() -> Option<String> {
    unsafe {
        let window: HWND = GetForegroundWindow();
        if window.is_invalid() {
            return None;
        }
        let mut name = [0u16; 64]; // the window's kind
        let length = GetClassNameW(window, &mut name).max(0) as usize;
        (!passing(&String::from_utf16_lossy(&name[..length]))).then(|| (window.0 as isize).to_string())
    }
}

// The file name of the program in front. None = unknown, and then the safety check asks first.
pub fn front_app() -> Option<String> {
    unsafe {
        let window = GetForegroundWindow();
        let mut process = 0u32; // the program's number
        GetWindowThreadProcessId(window, Some(&mut process));
        if window.is_invalid() || process == 0 {
            return None;
        }
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, process).ok()?; // may be refused
        let mut path = [0u16; 1024]; // where Windows writes the path
        let mut size = path.len() as u32;
        let read = QueryFullProcessImageNameW(handle, PROCESS_NAME_WIN32, PWSTR(path.as_mut_ptr()), &mut size);
        let _ = CloseHandle(handle); // always give the handle back
        read.ok()?;
        file_name(&String::from_utf16_lossy(&path[..size as usize]))
    }
}

// The longest side of the screen in the picture.
pub fn longest(screen: Rect) -> f64 {
    screen.w.max(screen.h)
}

// Checks run by "cargo test skycontrols".
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sorts_names_and_sizes() {
        assert!(passing("Shell_TrayWnd") && !passing("Notepad"));
        assert_eq!(file_name(r"C:\Apps\notepad.exe").as_deref(), Some("notepad.exe"));
        assert_eq!(file_name(""), None);
        assert_eq!(longest(Rect { x: 0.0, y: 0.0, w: 1920.0, h: 1080.0 }), 1920.0);
    }

    // Live check of whatever is in front (prints only yes / no): cargo test skycontrols -- --ignored --nocapture
    #[test]
    #[ignore]
    fn reads_the_front_window() {
        println!("window: {}, program: {}", in_front().is_some(), front_app().is_some());
    }
}