// LIVE WALLPAPER (task 101, step b): a second window that plays a video BEHIND the desktop icons. It is made like the settings window, then Windows is told "this window now lives inside the desktop".
// The recipe comes from the step-1 test (C:\Users\Public\wallpaper-test.ps1) and works on this PC (Windows 11 25H2).

// "AppHandle" is a pointer to the running app. "Manager" lets us look a window up by name. "WebviewUrl" and "WebviewWindowBuilder" build a window.
use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindowBuilder};
// HWND = the number Windows uses to name one window. COLORREF = a colour value (only needed because the see-through function asks for one).
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, RECT, WPARAM};
// The Windows window functions we need (find a window, change its styles, move it into the desktop, ask the desktop for its wallpaper layer) and their flag names.
use windows::Win32::UI::WindowsAndMessaging::{
    FindWindowExW, FindWindowW, GetWindowRect, IsWindow, SWP_NOZORDER, GetWindowLongPtrW, SendMessageTimeoutW, SetLayeredWindowAttributes, SetParent, SetWindowLongPtrW, SetWindowPos,
    SystemParametersInfoW, GWL_EXSTYLE, GWL_STYLE, LWA_ALPHA, SMTO_NORMAL, SPIF_SENDCHANGE, SPIF_UPDATEINIFILE, SPI_SETDESKWALLPAPER, SWP_NOACTIVATE, SWP_SHOWWINDOW, WS_CHILD, WS_EX_LAYERED,
};
// "w!" turns a text into the wide text Windows functions want. "PCWSTR" is that text's type (an empty one = "any title").
use windows::core::{w, PCWSTR};
// AtomicBool = a yes / no value that several threads may read and write safely. Once = "do this only the first time" (used to start the lock watcher a single time).
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Once;
// CloseDesktop closes what OpenInputDesktop opened. OpenInputDesktop opens "the desktop that gets the keyboard and mouse right now". DESKTOP_SWITCHDESKTOP is the right we ask for. DESKTOP_CONTROL_FLAGS builds the (empty) flags value.
use windows::Win32::System::StationsAndDesktops::{CloseDesktop, OpenInputDesktop, DESKTOP_CONTROL_FLAGS, DESKTOP_SWITCHDESKTOP};

// Every screen has its own wallpaper window, named "wallpaper-0", "wallpaper-1" ... (the number = the screen's place in Windows' list).
fn label(screen: usize) -> String { format!("wallpaper-{screen}") }

// true while one of the user's games is running (told by gamemode.rs through set_game).
static GAME_ON: AtomicBool = AtomicBool::new(false);
// true while the screen is locked (found by the watcher thread below).
static LOCKED: AtomicBool = AtomicBool::new(false);
// true while an app fills the screen / while any app is in front (told by foreground.rs through set_front).
static FULL_ON: AtomicBool = AtomicBool::new(false);
static APP_ON: AtomicBool = AtomicBool::new(false);
// What should be playing. "all" = the video for every screen; "own" = screens with a choice of their own (an empty text = nothing on that screen).
struct Plan { all: Option<String>, own: std::collections::BTreeMap<usize, String> }
static PLAN: std::sync::Mutex<Plan> = std::sync::Mutex::new(Plan { all: None, own: std::collections::BTreeMap::new() });
// What each screen's window was last told to play. Also the lock that lets only one thread build windows at a time.
static SHOWN: std::sync::Mutex<std::collections::BTreeMap<usize, String>> = std::sync::Mutex::new(std::collections::BTreeMap::new());

// The video wanted on one screen (None = none).
fn wanted(screen: usize) -> Option<String> {
    let plan = PLAN.lock().unwrap();
    plan.own.get(&screen).or(plan.all.as_ref()).filter(|path| !path.is_empty()).cloned()
}

// The number of Windows' main screen in the list.
fn main_screen(app: &AppHandle) -> usize {
    let main = app.primary_monitor().ok().flatten().map(|m| *m.position());
    app.available_monitors().ok().and_then(|all| all.iter().position(|m| Some(*m.position()) == main)).unwrap_or(0)
}

// Every wallpaper window there is.
fn windows_of(app: &AppHandle) -> Vec<tauri::WebviewWindow> {
    app.webview_windows().into_iter().filter(|(name, _)| name.starts_with("wallpaper-")).map(|(_, window)| window).collect()
}
// Makes sure the lock watcher thread is started only once.
static WATCHER: Once = Once::new();

// The two facts as a small piece of script text, for example "{game:true,locked:false}". The wallpaper page reads it and decides what to do with the settings.
fn state_text() -> String {
    // Read both flags and write them as true / false words (JavaScript understands them).
    format!("{{game:{},locked:{},full:{},app:{}}}", GAME_ON.load(Ordering::Relaxed), LOCKED.load(Ordering::Relaxed), FULL_ON.load(Ordering::Relaxed), APP_ON.load(Ordering::Relaxed))
}

// Tell the wallpaper page the newest facts. Does nothing when there is no wallpaper window.
fn push_state(app: &AppHandle) {
    // Every screen's window.
    for window in windows_of(app) {
        // Run a line of script inside the page: call its __setState function (if the page already has it).
        let _ = window.eval(format!("window.__setState && window.__setState({});", state_text()));
    }
}

// The video of the live wallpaper, if one is moving where it can be seen. The desktop widgets' glass asks this.
pub fn moving(app: &AppHandle) -> Option<String> {
    let screen = main_screen(app); // the desktop widgets live on the main screen
    let seen = app.get_webview_window(&label(screen)).is_some() && !GAME_ON.load(Ordering::Relaxed) && !LOCKED.load(Ordering::Relaxed) && !FULL_ON.load(Ordering::Relaxed);
    if seen { wanted(screen) } else { None } // which video it is
}

// gamemode.rs calls this whenever a game starts or closes. "on" = a game is running.
pub fn set_game(app: &AppHandle, on: bool) {
    // Remember it, and only when it really changed tell the page.
    if GAME_ON.swap(on, Ordering::Relaxed) != on {
        push_state(app);
    }
}

// foreground.rs calls this when the front window changes.
pub fn set_front(app: &AppHandle, in_app: bool, full: bool) {
    // Remember both; tell the page only when one really changed.
    let app_changed = APP_ON.swap(in_app, Ordering::Relaxed) != in_app;
    let full_changed = FULL_ON.swap(full, Ordering::Relaxed) != full;
    if app_changed || full_changed {
        push_state(app);
    }
}

// Is the screen locked right now? Windows only lets us open the "input desktop" while the normal desktop is in front; on the lock screen (or the password prompt) opening it fails.
pub(crate) fn screen_is_locked() -> bool {
    // Talking to Windows, which Rust cannot check: "unsafe".
    unsafe {
        // Try to open the desktop that currently gets the keyboard.
        match OpenInputDesktop(DESKTOP_CONTROL_FLAGS(0), false, DESKTOP_SWITCHDESKTOP) {
            // It opened: the normal desktop is in front. Close it again and say "not locked".
            Ok(desktop) => {
                let _ = CloseDesktop(desktop);
                false
            }
            // It was refused: the lock screen is in front.
            Err(_) => true,
        }
    }
}

// Start (once) a small thread that looks every 2 seconds whether the screen got locked or unlocked, and tells the wallpaper page when that changes. Looking costs almost nothing.
fn start_lock_watcher(app: &AppHandle) {
    // A copy of the app pointer for the thread to keep.
    let app = app.clone();
    // Only the first call starts the thread.
    WATCHER.call_once(move || {
        // Run on its own thread so nothing else waits for it.
        std::thread::spawn(move || loop {
            // Look now.
            let locked = screen_is_locked();
            // Only when it changed: remember it and tell the page.
            if LOCKED.swap(locked, Ordering::Relaxed) != locked {
                push_state(&app);
            }
            // Are the wallpaper windows still there, on the right screens and the right size?
            let _ = sync(&app);
            // Wait 2 seconds before the next look.
            std::thread::sleep(std::time::Duration::from_secs(2));
        });
    });
}

// Where a screen sits inside the desktop window (which starts at the top-left corner of all screens together).
fn place_of(monitor: &tauri::Monitor) -> (i32, i32, i32, i32) {
    let mut desktop = RECT::default();
    unsafe {
        if let Ok(progman) = FindWindowW(w!("Progman"), PCWSTR::null()) { let _ = GetWindowRect(progman, &mut desktop); }
    }
    (monitor.position().x - desktop.left, monitor.position().y - desktop.top, monitor.size().width as i32, monitor.size().height as i32)
}

// Put the (already created) window INTO the desktop, directly under the icons. Returns a short error text when a step fails.
fn attach_behind_icons(window: &tauri::WebviewWindow, monitor: &tauri::Monitor) -> Result<(), String> {
    // The raw Windows handle of our wallpaper window.
    let tauri_hwnd = window.hwnd().map_err(|e| format!("no window handle: {e}"))?;
    // Tauri uses another version of the windows library, so copy the handle's number into our own handle type (same trick as keep_window_layered in main.rs).
    let hwnd = HWND(tauri_hwnd.0 as _);
    unsafe {
        // "Progman" is the desktop window. If it is missing, the desktop is not running (nothing we can do).
        let progman = FindWindowW(w!("Progman"), PCWSTR::null()).map_err(|e| format!("Progman not found: {e}"))?;
        // The message 0x052C asks the desktop to make its wallpaper layer (the same message the test script sent). We do not need the answer, so the result is ignored.
        let _ = SendMessageTimeoutW(progman, 0x052C, WPARAM(0xD), LPARAM(1), SMTO_NORMAL, 1000, None);
        // The window that holds the desktop icons (SHELLDLL_DefView). We sit directly under it.
        let icons = FindWindowExW(Some(progman), None, w!("SHELLDLL_DefView"), PCWSTR::null()).map_err(|e| format!("icon layer not inside Progman: {e}"))?;
        // Change the window's style: no title bar or border, a CHILD window (lives inside another window). NOT visible yet: a visible window would flash on top of the screen before it is inside the desktop (SWP_SHOWWINDOW below shows it).
        SetWindowLongPtrW(hwnd, GWL_STYLE, WS_CHILD.0 as isize);
        // Read the extra styles, then add "layered" (REQUIRED on this PC: without it nothing is drawn). Tauri may have changed the extra styles, so we add to them instead of replacing them.
        let ex_style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
        SetWindowLongPtrW(hwnd, GWL_EXSTYLE, ex_style | WS_EX_LAYERED.0 as isize);
        // Fully solid (255 of 255): the video is not see-through. Best effort, so a failure is ignored.
        let _ = SetLayeredWindowAttributes(hwnd, COLORREF(0), 255, LWA_ALPHA);
        // Make the desktop the window's parent: from now on it lives inside the desktop.
        SetParent(hwnd, Some(progman)).map_err(|e| format!("SetParent failed: {e}"))?;
        // Place it directly UNDER the icon layer, on its own screen, as big as that screen (real dots, because our app counts in real dots), and show it without taking the keyboard focus.
        let (x, y, width, height) = place_of(monitor);
        SetWindowPos(hwnd, Some(icons), x, y, width, height, SWP_NOACTIVATE | SWP_SHOWWINDOW).map_err(|e| format!("SetWindowPos failed: {e}"))?;
    }
    // Everything worked.
    Ok(())
}

// Make the windows match the plan: build the missing ones, change videos, move or resize them, close the ones no longer wanted.
// Also run every 2 seconds, which brings them back after an Explorer restart or a screen being plugged in or out.
fn sync(app: &AppHandle) -> Result<(), String> {
    let mut shown = SHOWN.lock().unwrap(); // one thread at a time
    let monitors = app.available_monitors().map_err(|e| e.to_string())?;
    let main = main_screen(app);
    // Windows of screens that are gone.
    for window in windows_of(app) {
        if window.label()["wallpaper-".len()..].parse::<usize>().map_or(true, |i| i >= monitors.len()) { let _ = window.destroy(); }
    }
    let mut problem = Ok(());
    for (screen, monitor) in monitors.iter().enumerate() {
        let window = app.get_webview_window(&label(screen));
        let Some(path) = wanted(screen) else {
            if let Some(window) = window { let _ = window.destroy(); } // nothing wanted here
            shown.remove(&screen);
            continue;
        };
        // serde_json adds the quotes and escapes backslashes.
        let file = serde_json::to_string(&path).map_err(|e| e.to_string())?;
        if let Some(window) = window {
            let Ok(tauri_hwnd) = window.hwnd() else { continue };
            let hwnd = HWND(tauri_hwnd.0 as _);
            unsafe {
                // Windows destroyed it behind Tauri's back: throw the leftover away, the next look builds a new one.
                if !IsWindow(Some(hwnd)).as_bool() { let _ = window.destroy(); continue }
                // Not where its screen is: move and resize (same place in the stack, no focus).
                let mut now = RECT::default();
                let (x, y, width, height) = place_of(monitor);
                let at = monitor.position();
                if GetWindowRect(hwnd, &mut now).is_ok() && (now.left, now.top, now.right - now.left, now.bottom - now.top) != (at.x, at.y, width, height) {
                    let _ = SetWindowPos(hwnd, None, x, y, width, height, SWP_NOACTIVATE | SWP_NOZORDER);
                }
            }
            // Another video: keep the window and only swap the video inside it.
            if shown.get(&screen) != Some(&path) {
                if window.eval(format!("window.__WALLPAPER_PATH__ = {file}; window.__setPath && window.__setPath({file});")).is_ok() { shown.insert(screen, path); }
            }
            continue;
        }
        // The page needs the file, the facts right now, and whether it is the main screen (only that one has sound).
        let script = format!("window.__WALLPAPER_PATH__ = {file}; window.__WALLPAPER_STATE__ = {}; window.__WALLPAPER_MAIN__ = {};", state_text(), screen == main);
        start_lock_watcher(app);
        // No title bar, shadow or taskbar entry, never takes the focus, hidden until it sits inside the desktop.
        let built = WebviewWindowBuilder::new(app, label(screen), WebviewUrl::App("wallpaper.html".into()))
            .initialization_script(&script).decorations(false).shadow(false).skip_taskbar(true).resizable(false).focused(false).visible(false)
            .build().map_err(|e| format!("window not created: {e}"))
            .and_then(|window| attach_behind_icons(&window, monitor).inspect_err(|_| { let _ = window.destroy(); })); // failed: leave nothing on top of the screen
        match built { Ok(()) => { shown.insert(screen, path); } Err(message) => problem = Err(message) }
    }
    problem
}

// Start (or change) the live wallpaper. screen = None: the same video on every screen; Some(n): only on that one.
pub fn start(app: &AppHandle, path: &str, screen: Option<usize>) -> Result<(), String> {
    {
        let mut plan = PLAN.lock().unwrap();
        match screen {
            Some(screen) => { plan.own.insert(screen, path.to_string()); }
            None => { plan.all = Some(path.to_string()); plan.own.clear(); }
        }
    }
    sync(app)
}

// Stop it (the normal desktop picture shows again), everywhere or on one screen.
pub fn stop(app: &AppHandle, screen: Option<usize>) {
    {
        let mut plan = PLAN.lock().unwrap();
        match screen {
            Some(screen) => { plan.own.insert(screen, String::new()); }
            None => { plan.all = None; plan.own.clear(); }
        }
    }
    let _ = sync(app);
}

// The page calls this to start the live wallpaper. "async" matters: windows must not be built inside a plain command on Windows (the app would freeze), async commands are safe.
#[tauri::command]
pub async fn wallpaper_start(app: AppHandle, path: String, screen: Option<usize>) -> Result<(), String> {
    // Hand over to start() above.
    start(&app, &path, screen)
}

// The page calls this to stop the live wallpaper.
#[tauri::command]
pub async fn wallpaper_stop(app: AppHandle, screen: Option<usize>) {
    // Hand over to stop() above.
    stop(&app, screen);
}

// Used once at start: put the whole saved choice in place in ONE go. Starting "all screens" first and stopping one screen after it made an unused video flash up.
#[tauri::command]
pub async fn wallpaper_restore(app: AppHandle, all: String, own: std::collections::BTreeMap<usize, String>) -> Result<(), String> {
    {
        let mut plan = PLAN.lock().unwrap(); // change the plan first
        plan.all = Some(all).filter(|path| !path.is_empty()); // the video for every screen (empty = none)
        plan.own = own; // the screens with their own choice ("" = nothing there)
    }
    sync(&app) // then build only the windows that are really wanted
}

// One video of the library, as the page gets it.
#[derive(serde::Serialize)]
pub struct WallFile {
    // The file name without the folder (shown under the thumbnail).
    name: String,
    // The full path (handed back to wallpaper_start when the user picks it).
    path: String,
    // The size in bytes.
    size: u64,
}

// The page asks for the files inside a folder (not the folders inside it). kind "video" = endings the page's video player can play (mp4, m4v, webm, mov); kind "picture" = endings Windows accepts as a wallpaper (jpg, jpeg, png, bmp). An empty folder with kind "picture" means the Pictures\Wallpapers folder of this user (or Pictures when that one does not exist). The newest file comes first. "async" = it does not freeze the page while it reads.
#[tauri::command]
pub async fn wallpaper_list(folder: String, kind: String) -> Result<Vec<WallFile>, String> {
    // Is the page asking for pictures (otherwise: videos)?
    let pictures = kind == "picture";
    // The folder to read: the one the page gave, or (pictures only) the default one when none was given.
    let folder = if folder.trim().is_empty() && pictures {
        // The user's own Pictures folder (USERPROFILE is a Windows variable, for example C:\Users\name).
        let base = std::path::Path::new(&std::env::var("USERPROFILE").unwrap_or_default()).join("Pictures");
        // Prefer its "Wallpapers" folder when that exists.
        let wallpapers = base.join("Wallpapers");
        let chosen = if wallpapers.is_dir() { wallpapers } else { base };
        chosen.to_string_lossy().into_owned()
    } else {
        folder
    };
    // Read the folder; a folder that does not exist or cannot be read becomes a clear text for the page.
    let entries = std::fs::read_dir(&folder).map_err(|e| format!("Cannot read the folder: {e}"))?;
    // The answer, together with each file's last-change time (only used for sorting).
    let mut files: Vec<(std::time::SystemTime, WallFile)> = Vec::new();
    // Every entry in the folder ("flatten" drops the unreadable ones).
    for entry in entries.flatten() {
        // Where it is.
        let path = entry.path();
        // The ending in small letters ("MP4" and "mp4" are the same). A file without an ending is skipped.
        let Some(ending) = path.extension().map(|e| e.to_string_lossy().to_lowercase()) else { continue };
        // The endings that belong to the asked kind.
        let wanted: &[&str] = if pictures { &["jpg", "jpeg", "png", "bmp"] } else { &["mp4", "m4v", "webm", "mov"] };
        // Anything else is skipped.
        if !wanted.contains(&ending.as_str()) {
            continue;
        }
        // Its details (a file we cannot read the details of is skipped, and so are folders that are called like a video).
        let Ok(meta) = entry.metadata() else { continue };
        if !meta.is_file() {
            continue;
        }
        // Remember it with its last-change time.
        files.push((
            meta.modified().unwrap_or(std::time::UNIX_EPOCH),
            WallFile { name: entry.file_name().to_string_lossy().into_owned(), path: path.to_string_lossy().into_owned(), size: meta.len() },
        ));
    }
    // Newest first.
    files.sort_by(|a, b| b.0.cmp(&a.0));
    // Give the page only the file details.
    Ok(files.into_iter().map(|(_, file)| file).collect())
}

// The page asks to set a PICTURE as the normal Windows wallpaper (the way Lyra does it). The live video wallpaper is stopped first, because it would hide the picture.
#[tauri::command]
pub fn wallpaper_set_picture(app: AppHandle, path: String) -> Result<(), String> {
    // Only a file that really exists (the page only offers files from the list, but a file may have been deleted since).
    if !std::path::Path::new(&path).is_file() {
        return Err("That picture is gone.".to_string());
    }
    // Close the live wallpaper windows, if there are any.
    stop(&app, None);
    // Windows wants the path as wide text that ends with a zero.
    let mut wide: Vec<u16> = path.encode_utf16().collect();
    wide.push(0);
    // Ask Windows to set the desktop wallpaper: SPI_SETDESKWALLPAPER, with the path. UPDATEINIFILE = remember it for the next start, SENDCHANGE = tell all programs now.
    unsafe {
        SystemParametersInfoW(SPI_SETDESKWALLPAPER, 0, Some(wide.as_mut_ptr() as *mut _), SPIF_UPDATEINIFILE | SPIF_SENDCHANGE).map_err(|e| format!("Windows refused the picture: {e}"))
    }
}