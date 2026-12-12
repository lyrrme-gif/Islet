// shortcuts.rs: opens the thing a SHORTCUT PILL points at (an app, a folder, a file or a web link).
// The page (src/shortcuts.ts) decides what a pill does. Shazam, Record and the tabs are done in the page itself; only "open this path or link" needs Windows, so it comes here.

// Lets us set Windows-only options on a program we start (here: no black console window).
use std::os::windows::process::CommandExt;

// The Windows flag "start without showing a console window".
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

// Open an app, folder, file or link the same way double-clicking it (or typing it in the Run box) would. Gives back "Opened." or an error sentence.
#[tauri::command]
pub fn shortcut_open(target: String) -> Result<String, String> {
    // Remove spaces and quote marks around the text (people paste paths with quotes).
    let target = target.trim().trim_matches('"').to_string();
    // Nothing to open.
    if target.is_empty() {
        return Err("This shortcut has nothing to open.".to_string());
    }
    // "cmd /C start" is how Windows opens anything: programs, folders, documents and web addresses. The empty "" is the window title that "start" expects before a path that may contain spaces.
    std::process::Command::new("cmd")
        .args(["/C", "start", "", &target])
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
        .map(|_| "Opened.".to_string())
        .map_err(|e| e.to_string())
}
