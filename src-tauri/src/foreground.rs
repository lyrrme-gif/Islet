// foreground.rs: tells the page whether the user is on the DESKTOP (nothing in front but the desktop or the taskbar) or INSIDE AN APP (a normal window is in front). The "Island visibility" setting uses it (task 106).
// How: a small thread looks at the front window about 20 times a second and sends the message "foreground-desktop" (true / false) only when the answer changes.

// Tauri's "Emitter" lets us send a message to the pages.
use tauri::{AppHandle, Emitter, Manager};
// A true / false box that two threads can share safely, and the order they must be read in.
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};
// How long to wait between two looks.
use std::time::Duration;
// GetForegroundWindow = which window is in front; GetClassNameW = the window's "kind" (the desktop and the taskbar have well known kinds); GetWindowThreadProcessId = which program owns the window.
use windows::Win32::UI::WindowsAndMessaging::{GetClassNameW, GetForegroundWindow, GetShellWindow, GetWindowLongW, GetWindowRect, GetWindowThreadProcessId, IsIconic, IsWindowVisible, GWL_STYLE, WS_CAPTION};
// The window's place (a rectangle) and the facts about the screen it is on.
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, MonitorFromWindow, HMONITOR, MONITORINFO, MONITOR_DEFAULTTONEAREST};

// The newest answer: true = the desktop is in front. It starts true (nothing is in front yet), so the island is shown until we know better.
static ON_DESKTOP: AtomicBool = AtomicBool::new(true);

// The newest answer about full screen: true = the front app covers the whole main screen (task 111).
static FULLSCREEN: AtomicBool = AtomicBool::new(false);

// The last app window seen in front (its window number; 0 = none yet). Needed to notice that it was minimized.
static LAST_APP: AtomicIsize = AtomicIsize::new(0);

// Is this window out of sight: minimized or not shown at all?
unsafe fn out_of_sight(hwnd: HWND) -> bool {
    IsIconic(hwnd).as_bool() || !IsWindowVisible(hwnd).as_bool()
}

// What to answer when the front window tells nothing (none, one of ours, a switcher): if the last app was minimized or closed, the user is on the desktop; otherwise None = keep the old answer.
unsafe fn when_unsure() -> Option<(bool, bool)> {
    let last = LAST_APP.load(Ordering::Relaxed);
    (last != 0 && out_of_sight(HWND(last as *mut _))).then_some((true, false))
}
// Is this window in full screen: no title bar and covering the whole screen the island is on ("island" = that screen; None = not known yet, then the main screen counts)? A maximized window keeps its title bar style, so it does not count.
unsafe fn covers_screen(hwnd: HWND, island: Option<HMONITOR>) -> bool {
    // A window with a title bar is a normal or maximized window.
    if GetWindowLongW(hwnd, GWL_STYLE) as u32 & WS_CAPTION.0 == WS_CAPTION.0 {
        return false;
    }
    // Where the window is.
    let mut window = RECT::default();
    if GetWindowRect(hwnd, &mut window).is_err() {
        return false;
    }
    // How big its screen is (the box must say its own size first).
    let mut info = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
    // The screen this window is on.
    let monitor = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
    if !GetMonitorInfoW(monitor, &mut info).as_bool() {
        return false;
    }
    // The whole screen, taskbar included.
    let screen = info.rcMonitor;
    // It must be the island's screen (when we do not know it yet: bit 1 of the flags = the main screen); then all four edges must be covered.
    let right_screen = match island {
        Some(m) => m == monitor,
        None => info.dwFlags & 1 == 1,
    };
    right_screen && window.left <= screen.left && window.top <= screen.top && window.right >= screen.right && window.bottom >= screen.bottom
}

// The "kinds" of window that mean "the user is on the desktop": the desktop itself (Progman and WorkerW), the main taskbar and the taskbars of other screens.
fn is_desktop_class(class: &str) -> bool {
    // True when the kind is one of the four known ones.
    matches!(class, "Progman" | "WorkerW" | "Shell_TrayWnd" | "Shell_SecondaryTrayWnd")
}

// Look at the front window once. Returns Some((desktop, full screen)), None = cannot tell or it is one of OUR windows (then the old answer stays). An app on ANOTHER screen than the island counts as "desktop" (nothing in front of the island's screen), task 125.
fn look(app: &AppHandle) -> Option<(bool, bool)> {
    unsafe {
        // The window that is in front right now.
        let hwnd = GetForegroundWindow();
        // No window in front at all (it happens for a moment while windows switch): cannot tell.
        if hwnd.0.is_null() {
            return when_unsure();
        }
        // Which program owns it? The number is written into "pid".
        let mut pid: u32 = 0;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        // One of our own windows (the island window after a click, the settings window): keep the old answer, so clicking the island never counts as "left the app".
        if pid == std::process::id() {
            return when_unsure();
        }
        // A minimized or hidden window can stay "in front" after a click on its taskbar button: nothing of it is on screen, so this is the desktop.
        if out_of_sight(hwnd) {
            return Some((true, false));
        }
        // A box for the window's kind (up to 255 letters).
        let mut buffer = [0u16; 256];
        // Ask Windows for the kind; it returns how many letters it wrote (0 = failed).
        let length = GetClassNameW(hwnd, &mut buffer);
        // Failed: cannot tell.
        if length <= 0 {
            return None;
        }
        // Alt+Tab, Task view, Start, Search and Quick settings cover the screen for a moment: keep the old answer (task 112).
        let name = String::from_utf16_lossy(&buffer[..length as usize]);
        if matches!(name.as_str(), "XamlExplorerHostIslandWindow" | "MultitaskingViewFrame" | "ForegroundStaging" | "TaskSwitcherWnd" | "Windows.UI.Core.CoreWindow" | "ControlCenterWindow") {
            return when_unsure();
        }
        // Turn the letters into normal text and check it against the desktop kinds.
        let desktop = is_desktop_class(&String::from_utf16_lossy(&buffer[..length as usize]));
        // The desktop's own menus and fly-outs (right-click menu) are windows of the desktop's program with no title bar: they are part of the desktop, not an app. File Explorer windows have a title bar, so they still count as apps.
        let mut shell_pid: u32 = 0;
        GetWindowThreadProcessId(GetShellWindow(), Some(&mut shell_pid));
        let shell_popup = pid == shell_pid && name != "CabinetWClass" && GetWindowLongW(hwnd, GWL_STYLE) as u32 & WS_CAPTION.0 != WS_CAPTION.0;
        let desktop = desktop || shell_popup;
        // The screen the island is on right now (read every look, so moving the island to another screen is noticed). None = the island window is not ready yet.
        let island = app.get_webview_window("main").and_then(|w| w.hwnd().ok()).map(|h| MonitorFromWindow(HWND(h.0), MONITOR_DEFAULTTONEAREST)); // tauri uses another version of the windows library, so its window handle is copied into ours (same pointer inside)
        // The front app sits on ANOTHER screen: for the island it is as if only the desktop was there.
        let elsewhere = !desktop && island.is_some_and(|m| MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST) != m);
        // Remember the app, to notice later that it was minimized.
        if !desktop {
            LAST_APP.store(hwnd.0 as isize, Ordering::Relaxed);
        }
        // The desktop covers the screen too, but it is not a full screen app.
        Some((desktop || elsewhere, !desktop && !elsewhere && covers_screen(hwnd, island)))
    }
}

// The page calls this once at the start, to learn the answer without waiting for the first message.
#[tauri::command]
pub fn foreground_desktop() -> bool {
    // Read the newest answer.
    ON_DESKTOP.load(Ordering::Relaxed)
}

// TEMPORARY (task 109): the page sends one line about the touch-hide; it is added to %TEMP%\islet-touch.log. Remove when the late hide is fixed.
#[tauri::command]
pub fn touch_log(line: String) {
    // Needed to write text into a file.
    use std::io::Write;
    // The log file in the Temp folder (outside the project, so the dev server does not rebuild because of it).
    let path = std::env::temp_dir().join("islet-touch.log");
    // Open it for adding at the end (make it if it is not there).
    if let Ok(mut file) = std::fs::OpenOptions::new().create(true).append(true).open(path) {
        // Write the line. A failure is ignored.
        let _ = writeln!(file, "{line}");
    }
}

// The page calls this once at the start, to learn if an app is in full screen.
#[tauri::command]
pub fn foreground_fullscreen() -> bool {
    // Read the newest answer.
    FULLSCREEN.load(Ordering::Relaxed)
}

// Make the island window fit its screen again when the size no longer matches (1 dot shorter than the screen, like main.rs). Does nothing when it already fits.
fn fit_island(app: &AppHandle) {
    // The island window, the screen it is on and its size now (any of them unknown = try again later).
    let Some(window) = app.get_webview_window("main") else { return };
    let Ok(Some(screen)) = window.current_monitor() else { return };
    let Ok(now) = window.inner_size() else { return };
    // The size it should have.
    let wanted = tauri::PhysicalSize::new(screen.size().width, screen.size().height - 1);
    // Different: move to the screen's corner and take the right size.
    if now != wanted {
        let _ = window.set_position(*screen.position());
        let _ = window.set_size(wanted);
    }
}

// Start the watching thread. main.rs calls this once.
pub fn start(app: AppHandle) {
    // A thread of its own, so waiting never freezes the island.
    std::thread::spawn(move || {
        // A new answer must be seen twice in a row before we believe it (windows flicker for a moment while you switch between them).
        let mut pending: Option<(bool, bool)> = None;
        // Counts the looks, for the screen size check below.
        let mut looks: u32 = 0;
        // Repeat forever.
        loop {
            // Every 40th look (about 2 seconds): did the screen's size change (resolution, scale, unplugged screen)?
            looks = looks.wrapping_add(1);
            if looks % 40 == 0 {
                fit_island(&app);
            }
            // About 20 looks per second: still very cheap, and an answer (two looks) takes about 0.1 s, so touch-hide is not late right after switching into an app (task 108).
            std::thread::sleep(Duration::from_millis(50));
            // Look. Nothing useful: try again next time.
            let Some(now) = look(&app) else { pending = None; continue };
            // Same as the answer we already told the page: nothing to do.
            if now == (ON_DESKTOP.load(Ordering::Relaxed), FULLSCREEN.load(Ordering::Relaxed)) {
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
            ON_DESKTOP.store(now.0, Ordering::Relaxed);
            FULLSCREEN.store(now.1, Ordering::Relaxed);
            let _ = app.emit("foreground-desktop", now.0);
            // The live wallpaper may pause for a focused or full screen app.
            crate::wallpaper::set_front(&app, !now.0, now.1);
            // Full screen started or ended (the page ignores a repeat).
            let _ = app.emit("foreground-fullscreen", now.1);
        }
    });
}
