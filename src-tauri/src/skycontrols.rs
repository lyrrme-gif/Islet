// The look-only calls of the safety check's "Controls": the window in front, its program, its buttons, picture delay, screen size.
// Ported from Opensky (app/controls/front.js, app/native.js, app/main.js frontNow, app/pointer.js pictureLag), MIT, see THIRD_PARTY.md.
// Nothing here presses or changes anything.
#![allow(dead_code)] // not used by the engine yet

use crate::skyguard::Rect; // a place on the screen
use crate::skymap::{control_map, Frame, Item}; // turns the raw list into the safety check's list
use crate::{screencontrols, skyfocus}; // the walk over a window, and the name tags
use serde_json::{json, Value}; // the record of each control
use std::time::Duration; // time limits
use windows::Win32::UI::Accessibility::{IUIAutomation, IUIAutomationElement}; // UI Automation
use windows::core::PWSTR; // a text buffer Windows writes into
use windows::Win32::Foundation::{CloseHandle, HWND}; // handles
use windows::Win32::System::Threading::{OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION}; // a program's file name
use windows::Win32::UI::WindowsAndMessaging::{GetClassNameW, GetForegroundWindow, GetWindowThreadProcessId}; // which window is in front
use windows::Win32::UI::WindowsAndMessaging::{GetTopWindow, GetWindow, GetWindowLongW, GetWindowRect, IsIconic, IsWindowVisible, GWL_EXSTYLE, GW_HWNDNEXT, WS_EX_TRANSPARENT}; // walking the window pile
use windows::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED}; // is it really shown
use windows::Win32::Foundation::RECT; // a window's place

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

// "Did they press a key since then?" and "did nobody do anything since then?"
// Opensky can only tell on Linux, so on Windows both answer no. The click and key counts (skyhands.rs) do this job.
pub fn pressed(_since: u64) -> bool {
    false
}

pub fn untouched(_since: u64) -> bool {
    false
}

// The longest side of the screen in the picture.
pub fn longest(screen: Rect) -> f64 {
    screen.w.max(screen.h)
}

// Opensky's word for a kind of control. None = a kind the safety check does not offer.
fn kind(role: &str) -> Option<&'static str> {
    match role {
        "button" => Some("button"),
        "switch" => Some("switch"),
        "link" => Some("link"),
        "checkbox" => Some("checkbox"),
        "tab" => Some("tab"),
        "option" => Some("radio"),
        "menu item" => Some("menuitem"),
        "list item" => Some("listitem"),
        _ => None,
    }
}

// Read the buttons of the window in front, on this thread. None = no other app's window can be read.
unsafe fn collect(named: bool, at: Option<(i64, i64)>) -> Option<(Value, Vec<IUIAutomationElement>)> {
    let automation: IUIAutomation = screencontrols::start().ok()?;
    let front = GetForegroundWindow(); // to notice a switch while reading
    let window = match at { Some(dot) => window_at(dot)?, None => front }; // the one behind, or the one in front
    let mut owner = 0u32;
    GetWindowThreadProcessId(window, Some(&mut owner));
    if window.is_invalid() || owner == 0 || owner == std::process::id() {
        return None;
    }
    let root = automation.ElementFromHandle(window).ok()?;
    let name = skyfocus::window_tag(&root, window, owner)?;
    let limit = Duration::from_millis(if named { 3000 } else { 600 }); // a name search must see everything
    let (found, cut) = screencontrols::walk_as(&automation, window, limit, Some(named)).ok()?;
    let mut controls = Vec::new();
    let mut elements = Vec::new(); // the live controls, in the same order
    for control in found {
        let Some(role) = kind(control.role) else { continue };
        let (Ok(area), Ok(process), Some(number)) = (control.element.CurrentBoundingRectangle(), control.element.CurrentProcessId(), skyfocus::runtime_id(&control.element)) else { continue }; // it just vanished
        controls.push(json!({
            "id": skyfocus::tag(&process.to_string(), &number), "role": role, "name": control.name, "state": control.state,
            "x": area.left, "y": area.top, "width": area.right - area.left, "height": area.bottom - area.top,
        }));
        elements.push(control.element);
    }
    // The person switched windows meanwhile: the list would be about the wrong one.
    (GetForegroundWindow() == front).then(|| (json!({ "window": name, "controls": controls, "truncated": cut }), elements))
}

// The same on its own thread, because a program that hangs can block UI Automation.
fn snapshot(named: bool, at: Option<(i64, i64)>) -> Option<Value> {
    let (send, receive) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = send.send(unsafe { collect(named, at) }.map(|(list, _)| list)); // the live controls stay on their thread
    });
    receive.recv_timeout(Duration::from_secs(if named { 4 } else { 2 })).ok().flatten()
}

// The controls on screen now. "named" = read all of them, for a search by name.
pub fn list(screen: Rect, named: bool) -> Vec<Item> {
    let bounds = Frame { x: screen.x, y: screen.y, width: screen.w, height: screen.h };
    snapshot(named, None).map(|s| control_map(&s, bounds, named)).unwrap_or_default()
}

// The topmost real window under this dot, without raising it. Our own windows and click-through layers are skipped.
unsafe fn window_at(dot: (i64, i64)) -> Option<HWND> {
    let mut next = GetTopWindow(None).ok(); // start at the top of the pile
    while let Some(window) = next {
        next = GetWindow(window, GW_HWNDNEXT).ok(); // the one below
        let mut owner = 0u32;
        GetWindowThreadProcessId(window, Some(&mut owner)); // whose it is
        let mut area = RECT::default();
        if owner == std::process::id() || !IsWindowVisible(window).as_bool() || IsIconic(window).as_bool() || GetWindowRect(window, &mut area).is_err() { continue }
        let (x, y) = (dot.0 as i32, dot.1 as i32);
        if x < area.left || x >= area.right || y < area.top || y >= area.bottom { continue } // not under the dot
        if GetWindowLongW(window, GWL_EXSTYLE) as u32 & WS_EX_TRANSPARENT.0 != 0 { continue } // clicks pass through it
        let mut hidden = 0u32; // Windows keeps some windows "visible" but not shown
        let _ = DwmGetWindowAttribute(window, DWMWA_CLOAKED, &mut hidden as *mut u32 as *mut _, 4);
        if hidden == 0 { return Some(window) }
    }
    None
}

// The controls of the window at this dot.
pub fn list_at(screen: Rect, at: (i64, i64)) -> Vec<Item> {
    let bounds = Frame { x: screen.x, y: screen.y, width: screen.w, height: screen.h };
    snapshot(false, Some(at)).map(|s| control_map(&s, bounds, false)).unwrap_or_default()
}

// The name tag of the window the controls are in.
pub fn window_now() -> Option<Value> {
    snapshot(false, None).map(|s| s["window"].clone())
}

// Is it still the very same control: same window, name, kind, place and state?
// Opensky asks about one spot. We read the window again, which is slower but copes with Islet's own window lying on top.
pub fn matches(item: &Item) -> bool {
    snapshot(true, item.at).is_some_and(|s| same(&s, item))
}

// After "open": is the wanted program in front? None = nobody can tell.
pub fn at_app(expected: Option<&str>) -> Option<bool> {
    Some(front_app()?.eq_ignore_ascii_case(expected?))
}

// Does the app still show the checkbox as it was? When it cannot be read, say yes: nothing is proven.
pub fn still_as_was(item: &Item) -> bool {
    snapshot(true, item.at).is_none_or(|s| same(&s, item))
}

// The control itself, on the caller's thread, for pressing it. None = it is gone or changed.
pub(crate) unsafe fn find(item: &Item) -> Option<IUIAutomationElement> {
    let (list, mut elements) = collect(true, item.at)?;
    let at = list["controls"].as_array()?.iter().position(|c| *c == item.control)?;
    (list["window"].as_str() == Some(item.window.as_str()) && at < elements.len()).then(|| elements.swap_remove(at))
}

fn same(snapshot: &Value, item: &Item) -> bool {
    snapshot["window"].as_str() == Some(item.window.as_str()) && snapshot["controls"].as_array().is_some_and(|all| all.contains(&item.control))
}

// Checks run by "cargo test skycontrols".
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_same_control_must_be_unchanged() {
        assert_eq!((kind("option"), kind("menu item"), kind("password field")), (Some("radio"), Some("menuitem"), None));
        let screen = Frame { x: 0.0, y: 0.0, width: 1000.0, height: 1000.0 };
        let mut now = json!({ "window": "w", "truncated": false, "controls": [{ "id": "a", "role": "button", "name": "Send", "state": null, "x": 10, "y": 10, "width": 50, "height": 20 }] });
        let item = control_map(&now, screen, false).remove(0);
        assert!(same(&now, &item));
        now["controls"][0]["name"] = json!("Delete");
        assert!(!same(&now, &item));
    }

    // Live check with Calculator (prints only counts and yes / no): cargo test skycontrols::tests::reads_calculator -- --ignored --nocapture
    #[test]
    #[ignore]
    fn reads_calculator() {
        let _ = std::process::Command::new("calc.exe").spawn();
        std::thread::sleep(Duration::from_secs(4));
        let items = list(Rect { x: -10000.0, y: -10000.0, w: 20000.0, h: 20000.0 }, false);
        let five = items.iter().find(|i| i.name == "Five");
        let started = std::time::Instant::now();
        let still = five.is_some_and(matches);
        println!("controls: {}, has Five: {}, still the same: {still}, check took {} ms", items.len(), five.is_some(), started.elapsed().as_millis());
    }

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