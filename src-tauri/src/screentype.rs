// screentype.rs: TYPES text into one field of the window in front (engine tool screen_type). The gate (guard.rs) asks first, every time.
// Typing one character at a time and checking the target before each one is translated from Opensky (app/input-guard.js, typeWindowsText), MIT, licence notice in THIRD_PARTY.md.
// Our own changes: password fields are allowed (the user's choice), a password is never shown or answered back, and Enter is never pressed.

use std::time::{Duration, Instant}; // waiting and time limits
use tauri::AppHandle; // to reach the gate
use windows::Win32::Foundation::HWND; // a window's handle
use windows::Win32::UI::Accessibility::*; // UI Automation
use windows::Win32::UI::Input::KeyboardAndMouse::{SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYBD_EVENT_FLAGS, KEYEVENTF_KEYUP, KEYEVENTF_UNICODE, VIRTUAL_KEY}; // sending characters
use windows::Win32::UI::WindowsAndMessaging::SetForegroundWindow; // back to the app after the Allow click
use crate::screencontrols::{clean, start, walk, Control}; // the shared, checked walk over a window
use crate::screenpress::{front, matching, title_of}; // which window, and which name is meant

// The longest text typed in one go.
const MAX_TEXT: usize = 500;

// Only plain one-line text: a line break or tab could send a form.
fn typable(text: &str) -> Result<(), String> {
    if text.is_empty() || text.chars().count() > MAX_TEXT {
        return Err(format!("The text must be 1 to {MAX_TEXT} characters."));
    }
    if text.chars().any(char::is_control) {
        return Err("Only one line of text can be typed: no Enter or Tab.".to_string());
    }
    Ok(())
}

// The question for the card. A password is never written on it.
fn question(text: &str, field: &str, title: &str, secret: bool) -> String {
    let short: String = title.chars().take(30).collect();
    let what = if secret { "a password (hidden)".to_string() } else { format!("\u{201c}{text}\u{201d}") };
    format!("Type {what} into {field} in {short}?")
}

// The fields called like "wanted". Plain "password" also means the password field, whatever its label says.
unsafe fn find(automation: &IUIAutomation, window: HWND, wanted: &str) -> Result<Vec<Control>, String> {
    let (all, cut) = walk(automation, window, Duration::from_secs(3)).map_err(|_| "Windows could not use the window in front.".to_string())?;
    if cut {
        return Err("The window has too much in it to be sure which field is meant, so nothing was typed.".to_string());
    }
    let mut fields: Vec<Control> = all.into_iter().filter(|c| c.role == "text field" || c.role == "password field").collect();
    let names: Vec<String> = fields.iter().map(|f| f.name.clone()).collect();
    let mut places = matching(&names, wanted);
    if places.is_empty() && clean(wanted).eq_ignore_ascii_case("password") {
        places = (0..fields.len()).filter(|&i| fields[i].role == "password field").collect();
    }
    let mut index = 0;
    fields.retain(|_| {
        index += 1;
        places.contains(&(index - 1))
    });
    Ok(fields)
}

// Is the app still in front and the field still the one that gets the keys?
unsafe fn aimed(automation: &IUIAutomation, window: HWND, field: &IUIAutomationElement) -> bool {
    front().0 == window && automation.GetFocusedElement().and_then(|now| automation.CompareElements(&now, field)).map(|same| same.as_bool()).unwrap_or(false)
}

// One character, as if it came from the keyboard (emoji are two halves).
unsafe fn send(character: char) -> bool {
    let mut halves = [0u16; 2];
    for unit in character.encode_utf16(&mut halves) {
        let key = |flags: KEYBD_EVENT_FLAGS| INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: VIRTUAL_KEY(0), wScan: *unit, dwFlags: flags, time: 0, dwExtraInfo: 0 } } };
        // Down, then up. Windows says how many it took.
        if SendInput(&[key(KEYEVENTF_UNICODE), key(KEYEVENTF_UNICODE | KEYEVENTF_KEYUP)], std::mem::size_of::<INPUT>() as i32) != 2 {
            return false;
        }
    }
    true
}

// The whole job. "allow" shows the question and says whether the user said yes.
unsafe fn job(wanted: &str, text: &str, allow: &dyn Fn(&str, bool) -> bool) -> Result<String, String> {
    typable(text)?;
    let fail = |_| "Windows could not use the window in front.".to_string();
    let automation = start().map_err(fail)?;
    let (window, owner, title) = front();
    if window.is_invalid() || owner == std::process::id() {
        return Err("There is no other app's window in front.".to_string()); // Islet never types into itself
    }
    let mut found = find(&automation, window, wanted)?;
    if found.len() != 1 {
        return Err(format!("{} fields match that name, so nothing was typed. Use screen_controls and ask the user which one.", found.len()));
    }
    let field = found.remove(0);
    let secret = field.role == "password field";
    if !allow(&question(text, &field.name, &title, secret), secret) {
        return Err("The user did not allow it. Nothing was typed. Do not try again.".to_string());
    }
    // Check again. Clicking Allow may have put Islet itself in front, which is fine.
    let (now, now_owner, _) = front();
    let same_window = (now == window || now_owner == std::process::id()) && title_of(window) == title;
    let again = if same_window { find(&automation, window, &field.name)? } else { Vec::new() };
    if again.len() != 1 || !automation.CompareElements(&again[0].element, &field.element).map_err(fail)?.as_bool() {
        return Err("The window or the field changed while waiting, so nothing was typed.".to_string());
    }
    // Bring the app back and put the cursor in the field, then give Windows a moment.
    let _ = SetForegroundWindow(window);
    field.element.SetFocus().map_err(|_| "That field could not be selected.".to_string())?;
    let waiting = Instant::now();
    while !aimed(&automation, window, &field.element) {
        if waiting.elapsed() > Duration::from_millis(400) {
            return Err("The cursor could not be put in that field, so nothing was typed.".to_string());
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    for (done, character) in text.chars().enumerate() {
        // Before every character: not stopped, and still the same place.
        if crate::engine::stopped() || !aimed(&automation, window, &field.element) || !send(character) {
            return Err(format!("Stopped after {done} characters: the user stopped it or the target changed."));
        }
        std::thread::sleep(Duration::from_millis(15));
    }
    Ok(format!("Typed into {}. Enter was not pressed.", field.name))
}

// What the engine tool calls. It runs on its own thread, so a hung app cannot freeze the engine.
pub fn type_into(app: &AppHandle, wanted: &str, text: &str) -> Result<String, String> {
    let (send_back, receive) = std::sync::mpsc::channel();
    let (app, wanted, text) = (app.clone(), wanted.to_string(), text.to_string());
    std::thread::spawn(move || {
        let _ = send_back.send(unsafe { job(&wanted, &text, &|words, danger| crate::guard::ask(&app, words, danger)) });
    });
    receive.recv_timeout(Duration::from_secs(60)).unwrap_or_else(|_| Err("The window in front did not answer in time.".to_string()))
}

// Checks run by "cargo test screentype".
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hides_passwords_and_refuses_enter() {
        assert!(typable("hello").is_ok());
        assert!(typable("hello\n").is_err());
        assert!(typable("").is_err());
        assert!(!question("s3cret", "Password", "Bank", true).contains("s3cret"));
        assert!(question("hi", "Name", "Form", false).contains("hi"));
    }

    // Live check on a throw-away window of our own (never a real app): cargo test screentype -- --ignored --nocapture
    #[test]
    #[ignore]
    fn types_in_a_test_window() {
        let script = "Add-Type -AssemblyName System.Windows.Forms; $f=New-Object Windows.Forms.Form; $f.Text='IsletTypeTest'; $f.TopMost=$true; \
            $a=New-Object Windows.Forms.TextBox; $a.AccessibleName='Test name'; $a.Width=250; \
            $b=New-Object Windows.Forms.TextBox; $b.AccessibleName='Test password'; $b.UseSystemPasswordChar=$true; $b.Top=40; $b.Width=250; \
            $save={ Set-Content -Path \"$env:TEMP\\islet-type-test.txt\" -Value ($a.Text + '|' + $b.Text) -Encoding UTF8 }; $a.add_TextChanged($save); $b.add_TextChanged($save); \
            $f.Controls.Add($a); $f.Controls.Add($b); $f.add_Shown({$f.Activate()}); $t=New-Object Windows.Forms.Timer; $t.Interval=20000; $t.add_Tick({$f.Close()}); $t.Start(); [void]$f.ShowDialog()";
        let mut window = std::process::Command::new("powershell").args(["-NoProfile", "-Command", script]).spawn().unwrap();
        std::thread::sleep(Duration::from_secs(5));
        if unsafe { front().2 } != "IsletTypeTest" {
            let _ = window.kill();
            panic!("the test window is not in front, nothing typed");
        }
        println!("refused: {:?}", unsafe { job("Test name", "no", &|_, _| false) });
        println!("name: {:?}", unsafe { job("Test name", "Héllo 123", &|_, _| true) });
        println!("password: {:?}", unsafe { job("password", "Pa$$ word", &|q, danger| { println!("asked (danger {danger}): {q}"); true }) });
        std::thread::sleep(Duration::from_secs(1));
        let file = std::env::temp_dir().join("islet-type-test.txt");
        let got = std::fs::read_to_string(&file).unwrap_or_default();
        let _ = std::fs::remove_file(&file);
        let _ = window.kill();
        assert_eq!(got.trim_start_matches('\u{feff}').trim(), "Héllo 123|Pa$$ word");
    }
}
