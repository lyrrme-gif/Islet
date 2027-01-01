// Start at login, ported from app/login.js (MIT). Windows only: one "Run" entry in the
// registry with --login. Not used by the engine yet: nothing is written until set is called.
// Left out: the Linux autostart file and the Mac login item.

use winreg::enums::HKEY_CURRENT_USER; // this person's part of the registry
use winreg::RegKey; // one registry folder

pub const LOGIN_FLAG: &str = "--login"; // tells the program Windows started it
const NAME: &str = "Islet"; // our entry's name
const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run"; // what starts at login
const APPROVED: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run"; // Task Manager's switch

/// Did Windows start us at login?
pub fn launched_at_login(args: &[String]) -> bool {
    args.iter().any(|a| a == LOGIN_FLAG)
}

/// The line Windows runs.
pub fn command(program: &str) -> Result<String, &'static str> {
    // A quote or a control character would break the line apart.
    if program.is_empty() || program.chars().any(|c| c.is_control() || c == '"') {
        return Err("Unsupported character in the login path.");
    }
    Ok(format!("\"{program}\" {LOGIN_FLAG}"))
}

/// Task Manager marks a switched-off entry with an odd first byte.
pub fn switched_off(mark: &[u8]) -> bool {
    mark.first().is_some_and(|b| b & 1 == 1)
}

/// Will the program start at login?
pub fn enabled(program: &str) -> bool {
    let user = RegKey::predef(HKEY_CURRENT_USER);
    let line: Option<String> = user.open_subkey(RUN).and_then(|k| k.get_value(NAME)).ok();
    let mark = user.open_subkey(APPROVED).and_then(|k| k.get_raw_value(NAME)).ok();
    command(program).ok() == line && !mark.is_some_and(|v| switched_off(&v.bytes))
}

/// Turn it on or off, and check that it took.
pub fn set(program: &str, on: bool) -> Result<(), String> {
    let failed = || format!("Islet could not {} start at login.", if on { "enable" } else { "disable" });
    let user = RegKey::predef(HKEY_CURRENT_USER);
    let (run, _) = user.create_subkey(RUN).map_err(|_| failed())?;
    if on {
        run.set_value(NAME, &command(program)?).map_err(|_| failed())?;
        // The person asked for it here, so an older "off" mark goes.
        if let Ok(key) = user.open_subkey_with_flags(APPROVED, winreg::enums::KEY_SET_VALUE) {
            let _ = key.delete_value(NAME);
        }
    } else if let Err(error) = run.delete_value(NAME) {
        if error.kind() != std::io::ErrorKind::NotFound {
            return Err(failed());
        }
    }
    (enabled(program) == on).then_some(()).ok_or_else(failed)
}

// The page calls this when Settings > Brain > Opensky > "Open at login" changes.
#[tauri::command]
pub fn login_set(on: bool) -> Result<(), String> {
    // A development build cannot run on its own, so it never touches the registry.
    if cfg!(debug_assertions) {
        return Err("Only the built app can start with Windows.".to_string());
    }
    let program = std::env::current_exe().map_err(|_| "Islet could not find its own file.".to_string())?; // what Windows will run
    set(&program.to_string_lossy(), on) // write or remove the entry
}

#[cfg(test)] // only built for tests; the registry is never touched
mod tests {
    use super::*; // the code above

    #[test]
    fn writes_a_safe_line() {
        assert_eq!(command(r"C:\A B\islet.exe").unwrap(), "\"C:\\A B\\islet.exe\" --login");
        assert!(command("a\"b").is_err());
        assert!(launched_at_login(&["islet.exe".into(), "--login".into()]));
        assert!(switched_off(&[3, 0]) && !switched_off(&[2, 0]) && !switched_off(&[]));
    }
}
