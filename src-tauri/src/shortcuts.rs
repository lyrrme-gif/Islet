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

// The real icon of an app or file as a PNG data URL, for the edge dock buttons (None = Windows has no icon for it, for example a folder or a web link: the page then shows a letter). Same lookup as the notification icons (icon.rs).
#[tauri::command]
pub fn shortcut_icon(target: String) -> Option<String> {
    // The shell's icon lookup needs COM started on this thread.
    crate::icon::init_com();
    // Remove quote marks and spaces around the path first.
    crate::icon::icon_data_url(target.trim().trim_matches('"'))
}
// The icon of the app that plays the music (its Windows app id), for the corner of the cover on the Music tab (None = Windows has no icon for it).
#[tauri::command]
pub fn media_app_icon(app: String) -> Option<String> {
    // The shell's icon lookup needs COM started on this thread.
    crate::icon::init_com();
    // Same lookup as the notification icons (icon.rs).
    // Some players (Spotify from its website) are named by their file name only, so ask the running program where its file is.
    let path = if app.to_lowercase().ends_with(".exe") { running_path(&app) } else { None };
    // The full path when we found one, else the name as Windows gave it.
    crate::icon::icon_data_url_large(path.as_deref().unwrap_or(&app))
}

// The full file path of a running program, found by its file name (None = it is not running or Windows will not say).
fn running_path(program: &str) -> Option<String> {
    // The tools that open a running program and ask for its file.
    use windows::Win32::System::Threading::{OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION};
    // The program's number.
    let pid = crate::winstart::process(program)?;
    // Room for the path, and how much of it is free.
    let mut text = [0u16; 1024];
    let mut length = text.len() as u32;
    // These calls talk to Windows directly.
    unsafe {
        // Open it with the smallest right that allows the question.
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        // Ask for its file path.
        let asked = QueryFullProcessImageNameW(handle, PROCESS_NAME_WIN32, windows::core::PWSTR(text.as_mut_ptr()), &mut length);
        // Close it again.
        let _ = windows::Win32::Foundation::CloseHandle(handle);
        // Give up if Windows said no.
        asked.ok()?;
    }
    // The letters it wrote.
    Some(String::from_utf16_lossy(&text[..length as usize]))
}
