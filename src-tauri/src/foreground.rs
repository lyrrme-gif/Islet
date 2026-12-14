// foreground.rs: tells the page whether the user is on the DESKTOP (nothing in front but the desktop or the taskbar) or INSIDE AN APP (a normal window is in front). The "Island visibility" setting uses it (task 106).
// How: a small thread looks at the front window about 20 times a second and sends the message "foreground-desktop" (true / false) only when the answer changes.

// Tauri's "Emitter" lets us send a message to the pages.
use tauri::{AppHandle, Emitter};
// A true / false box that two threads can share safely, and the order they must be read in.
use std::sync::atomic::{AtomicBool, Ordering};
// How long to wait between two looks.
use std::time::Duration;
// GetForegroundWindow = which window is in front; GetClassNameW = the window's "kind" (the desktop and the taskbar have well known kinds); GetWindowThreadProcessId = which program owns the window.
use windows::Win32::UI::WindowsAndMessaging::{GetClassNameW, GetForegroundWindow, GetWindowThreadProcessId};

// The newest answer: true = the desktop is in front. It starts true (nothing is in front yet), so the island is shown until we know better.
static ON_DESKTOP: AtomicBool = AtomicBool::new(true);

// The "kinds" of window that mean "the user is on the desktop": the desktop itself (Progman and WorkerW), the main taskbar and the taskbars of other screens.
fn is_desktop_class(class: &str) -> bool {
    // True when the kind is one of the four known ones.
    matches!(class, "Progman" | "WorkerW" | "Shell_TrayWnd" | "Shell_SecondaryTrayWnd")
}

// Look at the front window once. Returns Some(true) = desktop, Some(false) = an app, None = cannot tell or it is one of OUR windows (then the old answer stays).
fn look() -> Option<bool> {
    unsafe {
        // The window that is in front right now.
        let hwnd = GetForegroundWindow();
        // No window in front at all (it happens for a moment while windows switch): cannot tell.
        if hwnd.0.is_null() {
            return None;
        }
        // Which program owns it? The number is written into "pid".
        let mut pid: u32 = 0;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        // One of our own windows (the island window after a click, the settings window): keep the old answer, so clicking the island never counts as "left the app".
        if pid == std::process::id() {
            return None;
        }
        // A box for the window's kind (up to 255 letters).
        let mut buffer = [0u16; 256];
        // Ask Windows for the kind; it returns how many letters it wrote (0 = failed).
        let length = GetClassNameW(hwnd, &mut buffer);
        // Failed: cannot tell.
        if length <= 0 {
            return None;
        }
        // Turn the letters into normal text and check it against the desktop kinds.
        Some(is_desktop_class(&String::from_utf16_lossy(&buffer[..length as usize])))
    }
}

// The page calls this once at the start, to learn the answer without waiting for the first message.
#[tauri::command]
pub fn foreground_desktop() -> bool {
    // Read the newest answer.
    ON_DESKTOP.load(Ordering::Relaxed)
}

// TEMPORARY (task 109): the page sends one line about the touch-hide; it is added to %TEMP%\lyrrs-touch.log. Remove when the late hide is fixed.
#[tauri::command]
pub fn touch_log(line: String) {
    // Needed to write text into a file.
    use std::io::Write;
    // The log file in the Temp folder (outside the project, so the dev server does not rebuild because of it).
    let path = std::env::temp_dir().join("lyrrs-touch.log");
    // Open it for adding at the end (make it if it is not there).
    if let Ok(mut file) = std::fs::OpenOptions::new().create(true).append(true).open(path) {
        // Write the line. A failure is ignored.
        let _ = writeln!(file, "{line}");
    }
}

// Start the watching thread. main.rs calls this once.
pub fn start(app: AppHandle) {
    // A thread of its own, so waiting never freezes the island.
    std::thread::spawn(move || {
        // A new answer must be seen twice in a row before we believe it (windows flicker for a moment while you switch between them).
        let mut pending: Option<bool> = None;
        // Repeat forever.
        loop {
            // About 20 looks per second: still very cheap, and an answer (two looks) takes about 0.1 s, so touch-hide is not late right after switching into an app (task 108).
            std::thread::sleep(Duration::from_millis(50));
            // Look. Nothing useful: try again next time.
            let Some(now) = look() else { pending = None; continue };
            // Same as the answer we already told the page: nothing to do.
            if now == ON_DESKTOP.load(Ordering::Relaxed) {
                pending = None;
                continue;
            }
            // A different answer, seen for the first time: wait for one more look to be sure.
            if pending != Some(now) {
                pending = Some(now);
                continue;
            }
            // Seen twice: it is real. Remember it and tell the page.
            pending = None;
            ON_DESKTOP.store(now, Ordering::Relaxed);
            let _ = app.emit("foreground-desktop", now);
        }
    });
}
