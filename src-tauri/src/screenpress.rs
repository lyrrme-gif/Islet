// screenpress.rs: PRESSES one button of the window in front (engine tool screen_press). Unless the button is plainly harmless, the gate (guard.rs) asks first.
// After the answer everything is checked again: same window, same title, same button. The idea comes from Opensky (MIT), written new in Rust.

use std::time::{Duration, Instant}; // time limits
use tauri::AppHandle; // to reach the gate
use windows::Win32::Foundation::HWND; // a window's handle
use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED}; // COM, needed by UI Automation
use windows::Win32::UI::Accessibility::*; // UI Automation
use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowTextW, GetWindowThreadProcessId}; // which window is in front
use crate::guard::Risk; // how careful to be

// The whole job must end within this, so a hung app cannot make a press happen much later.
const LIMIT: Duration = Duration::from_secs(45);

// One button found: the thing itself and its full name.
struct Found {
    element: IUIAutomationElement,
    name: String,
}

// A name on one line.
fn clean(name: &str) -> String {
    name.split_whitespace().collect::<Vec<_>>().join(" ")
}

// Which of the names is meant? First the exact name (capitals do not matter), else names containing it. Gives the places of the matches.
fn matching(names: &[String], wanted: &str) -> Vec<usize> {
    let wanted = clean(wanted).to_lowercase();
    if wanted.is_empty() {
        return Vec::new(); // nothing asked for
    }
    let exact: Vec<usize> = (0..names.len()).filter(|&i| names[i].to_lowercase() == wanted).collect();
    if !exact.is_empty() {
        return exact;
    }
    (0..names.len()).filter(|&i| names[i].to_lowercase().contains(&wanted)).collect()
}

// The window in front, its program and its title.
unsafe fn front() -> (HWND, u32, String) {
    let window = GetForegroundWindow();
    let mut owner = 0u32;
    GetWindowThreadProcessId(window, Some(&mut owner));
    let mut title = [0u16; 200];
    let length = GetWindowTextW(window, &mut title).max(0) as usize;
    (window, owner, String::from_utf16_lossy(&title[..length]))
}

// Every button in the window that can be seen and used and is called like "wanted".
unsafe fn find(automation: &IUIAutomation, window: HWND, wanted: &str) -> windows::core::Result<Vec<Found>> {
    let all = automation.ElementFromHandle(window)?.FindAll(TreeScope_Descendants, &automation.CreateTrueCondition()?)?;
    let mut buttons = Vec::new();
    for index in 0..all.Length()? {
        let element = all.GetElement(index)?;
        // Text fields and drop-downs are not pressed.
        let kind = crate::screencontrols::role(element.CurrentControlType()?);
        if matches!(kind, None | Some("text field") | Some("drop-down")) {
            continue;
        }
        // Hidden, greyed out and password things are never touched.
        if element.CurrentIsOffscreen()?.as_bool() || !element.CurrentIsEnabled()?.as_bool() || element.CurrentIsPassword()?.as_bool() {
            continue;
        }
        let name = clean(&element.CurrentName()?.to_string());
        if !name.is_empty() {
            buttons.push(Found { element, name });
        }
    }
    let names: Vec<String> = buttons.iter().map(|b| b.name.clone()).collect();
    let wanted_places = matching(&names, wanted);
    Ok(buttons.into_iter().enumerate().filter(|(i, _)| wanted_places.contains(i)).map(|(_, b)| b).collect())
}

// Press it the way the control supports: click, tick or choose. No mouse is moved.
unsafe fn push(element: &IUIAutomationElement) -> windows::core::Result<()> {
    if let Ok(click) = element.GetCurrentPatternAs::<IUIAutomationInvokePattern>(UIA_InvokePatternId) {
        return click.Invoke();
    }
    if let Ok(tick) = element.GetCurrentPatternAs::<IUIAutomationTogglePattern>(UIA_TogglePatternId) {
        return tick.Toggle();
    }
    element.GetCurrentPatternAs::<IUIAutomationSelectionItemPattern>(UIA_SelectionItemPatternId)?.Select()
}

// The whole job. "allow" shows the question and says whether the user said yes.
unsafe fn job(wanted: &str, allow: &dyn Fn(&str, bool) -> bool) -> Result<String, String> {
    let fail = |_| "Windows could not use the window in front.".to_string();
    let started = Instant::now();
    let _ = CoInitializeEx(None, COINIT_MULTITHREADED); // COM on for this thread
    let (window, owner, title) = front();
    if window.is_invalid() || owner == std::process::id() {
        return Err("There is no other app's window in front.".to_string()); // Islet never presses its own buttons
    }
    let automation: IUIAutomation = CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER).map_err(fail)?;
    let mut found = find(&automation, window, wanted).map_err(fail)?;
    if found.is_empty() {
        return Err("No button with that name can be seen in the window in front.".to_string());
    }
    if found.len() > 1 {
        return Err(format!("{} things have that name, so nothing was pressed. Ask the user which one.", found.len()));
    }
    let button = found.remove(0);
    let risk = crate::guard::risk(&button.name);
    if risk != Risk::Safe {
        let short: String = title.chars().take(30).collect();
        if !allow(&format!("Press “{}” in {short}?", button.name), risk == Risk::ClickOnly) {
            return Err("The user did not allow it. Nothing was pressed. Do not try again.".to_string());
        }
        // Check again. Clicking Allow may have put Islet itself in front, which is fine.
        let (now, now_owner, _) = front();
        let mut title_now = [0u16; 200];
        let length = GetWindowTextW(window, &mut title_now).max(0) as usize;
        let same_window = (now == window || now_owner == std::process::id()) && String::from_utf16_lossy(&title_now[..length]) == title;
        let again = if same_window { find(&automation, window, &button.name).map_err(fail)? } else { Vec::new() };
        let same_button = again.len() == 1 && automation.CompareElements(&again[0].element, &button.element).map_err(fail)?.as_bool();
        if !same_button {
            return Err("The window or the button changed while waiting, so nothing was pressed.".to_string());
        }
    }
    if started.elapsed() > LIMIT {
        return Err("That took too long, so nothing was pressed.".to_string());
    }
    push(&button.element).map_err(|_| "That button could not be pressed.".to_string())?;
    Ok(format!("Pressed \"{}\".", button.name))
}

// What the engine tool calls. It runs on its own thread, so a hung app cannot freeze the engine.
pub fn press(app: &AppHandle, wanted: &str) -> Result<String, String> {
    let (send, receive) = std::sync::mpsc::channel();
    let (app, wanted) = (app.clone(), wanted.to_string());
    std::thread::spawn(move || {
        let _ = send.send(unsafe { job(&wanted, &|words, danger| crate::guard::ask(&app, words, danger)) });
    });
    receive.recv_timeout(LIMIT).unwrap_or_else(|_| Err("The window in front did not answer in time.".to_string()))
}

// Checks run by "cargo test screenpress".
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn finds_the_meant_name() {
        let names: Vec<String> = ["Send", "Send later", "Cancel"].iter().map(|s| s.to_string()).collect();
        assert_eq!(matching(&names, "send"), vec![0]); // the exact name wins
        assert_eq!(matching(&names, "later"), vec![1]); // else a name containing it
        assert_eq!(matching(&names, "sen"), vec![0, 1]); // two: nothing will be pressed
        assert!(matching(&names, "  ").is_empty());
    }
    // Live check with Calculator in front: cargo test screenpress -- --ignored --nocapture
    #[test]
    #[ignore]
    fn presses_in_calculator() {
        let _ = std::process::Command::new("calc.exe").spawn();
        std::thread::sleep(Duration::from_secs(4));
        println!("refused: {:?}", unsafe { job("Five", &|q, _| { println!("asked: {q}"); false }) });
        println!("allowed: {:?}", unsafe { job("Five", &|_, _| true) });
    }
}
