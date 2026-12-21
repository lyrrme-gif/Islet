// windowsctl.rs: WINDOWS CONTROL BY VOICE (task 139, P12). Small window and desktop moves the voice engine can do: minimize / maximize / restore the window in front, snap it to the left or right half, show the desktop, lock the PC, take a screenshot (the Windows snipping bar), open Task View. Most moves press the same keys a person would (Win + arrow ...), so they behave exactly like Windows does. There is NO "close window" on purpose: it could lose unsaved work and nothing asks first. The page tool windows_control (src/engineTools/windows.ts) calls the command below. Windows only.

// Starting a small program (the lock command).
use std::process::Command;
// Keys: the input record, the key codes, and the function that presses them.
use windows::Win32::UI::Input::KeyboardAndMouse::{
    SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYBD_EVENT_FLAGS, KEYEVENTF_EXTENDEDKEY, KEYEVENTF_KEYUP, VIRTUAL_KEY, KEYEVENTF_UNICODE, VK_RETURN, VK_V, VK_C, VK_CONTROL, VK_D, VK_DOWN, VK_LEFT, VK_LWIN, VK_RIGHT, VK_S, VK_SHIFT, VK_TAB, VK_UP,
};
// The front window, its program number, and showing / hiding a window (minimize ...).
use windows::Win32::UI::WindowsAndMessaging::{GetClassNameW, GetForegroundWindow, GetWindowThreadProcessId, ShowWindow, SW_MAXIMIZE, SW_MINIMIZE, SW_RESTORE};

// One key event: press (up = false) or release (up = true) of a key. Arrow keys need the "extended" flag.
fn key(vk: VIRTUAL_KEY, up: bool) -> INPUT {
    // Arrow keys are "extended" keys.
    let extended = matches!(vk, VK_LEFT | VK_RIGHT | VK_UP | VK_DOWN);
    // The flags: key up, extended, or none.
    let mut flags = KEYBD_EVENT_FLAGS(0);
    if up {
        flags |= KEYEVENTF_KEYUP;
    }
    if extended {
        flags |= KEYEVENTF_EXTENDEDKEY;
    }
    // The finished record.
    INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: vk, wScan: 0, dwFlags: flags, time: 0, dwExtraInfo: 0 } } }
}

// Press the keys in order and release them in the opposite order ("Win + Left": Win down, Left down, Left up, Win up).
pub(crate) fn chord(keys: &[VIRTUAL_KEY]) -> Result<(), String> {
    // Build all the events.
    let mut events: Vec<INPUT> = keys.iter().map(|k| key(*k, false)).collect();
    events.extend(keys.iter().rev().map(|k| key(*k, true)));
    // Talking to Windows: send them in one go. It gives back how many were accepted.
    let sent = unsafe { SendInput(&events, std::mem::size_of::<INPUT>() as i32) };
    if sent as usize == events.len() {
        Ok(())
    } else {
        Err("Windows did not accept the key presses.".to_string())
    }
}

// True when the window in front belongs to the island itself (then "minimize the window" would hide the island, which is not what anyone means).
pub(crate) fn front_is_island() -> bool {
    unsafe {
        // The window in front and the program it belongs to.
        let window = GetForegroundWindow();
        let mut process_id = 0u32;
        GetWindowThreadProcessId(window, Some(&mut process_id));
        // No window at all, or our own program.
        window.0.is_null() || process_id == std::process::id()
    }
}

// Press Ctrl+V in the window in front (dictation).
pub(crate) fn press_paste() -> Result<(), String> {
    chord(&[VK_CONTROL, VK_V])
}

// Type a text letter by letter (used when the clipboard must not be touched). A line break is Shift+Enter, so a chat app does not send the message.
pub(crate) fn type_text(text: &str) -> Result<(), String> {
    for (number, line) in text.replace('\r', "").split('\n').enumerate() {
        if number > 0 {
            chord(&[VK_SHIFT, VK_RETURN])?;
        }
        // Each letter is a press and a release that carry the letter itself.
        let events: Vec<INPUT> = line
            .encode_utf16()
            .flat_map(|unit| {
                [KEYEVENTF_UNICODE, KEYEVENTF_UNICODE | KEYEVENTF_KEYUP].map(|flags| INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: VIRTUAL_KEY(0), wScan: unit, dwFlags: flags, time: 0, dwExtraInfo: 0 } } })
            })
            .collect();
        if !events.is_empty() && unsafe { SendInput(&events, std::mem::size_of::<INPUT>() as i32) } as usize != events.len() {
            return Err("Windows did not accept the typing.".to_string());
        }
    }
    Ok(())
}

// Press Ctrl+C in the window in front (used by the selected_text tool to copy the user's selection).
pub(crate) fn press_copy() -> Result<(), String> {
    // Nothing to copy from when the island itself is in front.
    if front_is_island() {
        return Err("There is no app window in front to copy from.".to_string());
    }
    // Ctrl + C, exactly like a person's hands.
    chord(&[VK_CONTROL, VK_C])
}

// True when the window in front is a terminal: Ctrl+C there can STOP a running program instead of copying, so the engine never sends it.
pub(crate) fn front_is_terminal() -> bool {
    unsafe {
        // The window in front and its class name (the kind of window it is).
        let window = GetForegroundWindow();
        let mut name = [0u16; 128];
        let length = GetClassNameW(window, &mut name) as usize;
        let class = String::from_utf16_lossy(&name[..length.min(name.len())]);
        // The classic console, Windows Terminal and the older console host.
        matches!(class.as_str(), "ConsoleWindowClass" | "CASCADIA_HOSTING_WINDOW_CLASS" | "PseudoConsoleWindow")
    }
}
// Do one action. Gives back a short sentence for the model, or a reason why it could not.
pub fn run(action: &str) -> Result<String, String> {
    match action {
        // These three act on the window in front.
        "minimize" | "maximize" | "restore" => {
            if front_is_island() {
                return Err("There is no app window in front to change.".to_string());
            }
            // The mode Windows should use.
            let mode = match action {
                "minimize" => SW_MINIMIZE,
                "maximize" => SW_MAXIMIZE,
                _ => SW_RESTORE,
            };
            // Talking to Windows.
            unsafe {
                let _ = ShowWindow(GetForegroundWindow(), mode);
            }
            Ok(format!("The window is {}.", match action { "minimize" => "minimized", "maximize" => "maximized", _ => "restored" }))
        }
        // Snap the window in front to half the screen (Win + arrow).
        "snap_left" | "snap_right" => {
            if front_is_island() {
                return Err("There is no app window in front to snap.".to_string());
            }
            chord(&[VK_LWIN, if action == "snap_left" { VK_LEFT } else { VK_RIGHT }])?;
            Ok(format!("Snapped the window to the {}.", if action == "snap_left" { "left" } else { "right" }))
        }
        // Show the desktop (Win + D); the same keys bring the windows back.
        "show_desktop" => {
            chord(&[VK_LWIN, VK_D])?;
            Ok("Showing the desktop.".to_string())
        }
        // Lock the PC: the same call as Win + L.
        "lock" => {
            Command::new("rundll32.exe").args(["user32.dll,LockWorkStation"]).spawn().map_err(|e| e.to_string())?;
            Ok("Locking the PC.".to_string())
        }
        // The snipping bar (Win + Shift + S).
        "screenshot" => {
            chord(&[VK_LWIN, VK_SHIFT, VK_S])?;
            Ok("The screenshot bar is open: drag over what to capture.".to_string())
        }
        // Task View: all windows side by side (Win + Tab).
        "task_view" => {
            chord(&[VK_LWIN, VK_TAB])?;
            Ok("Task view is open.".to_string())
        }
        // Anything else is not a known action.
        other => Err(format!("I do not know the window action \"{other}\".")),
    }
}

// The command the page calls. A plain command, so Tauri runs it on its own thread.
#[tauri::command]
pub fn windows_control(action: String) -> Result<String, String> {
    run(action.trim())
}

#[cfg(test)]
mod tests {
    use super::*;

    // An unknown action is refused politely, without touching the PC.
    #[test]
    fn unknown_action_is_refused() {
        assert!(run("close_everything").is_err());
        assert!(run("").is_err());
    }
}
