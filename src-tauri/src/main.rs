// In the finished (release) program, do not open a black console window next to our island. While developing (debug) the console stays, so we can read messages.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

// "Manager" lets us ask the app for its windows by name. "State" hands a command the shared box we keep for it. "Emitter" lets us send a message (an "event") to the pages. "AppHandle" is a pointer to the running app. "WebviewUrl" and "WebviewWindowBuilder" let us build a second window (the settings window) while the app runs.
use tauri::{AppHandle, Emitter, Manager, State, WebviewUrl, WebviewWindowBuilder};
// The pieces of the tray menu: the menu itself, one clickable line in it, and a thin separator line.
use tauri::menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem};
// The builder of the tray icon (the little icon next to the Windows clock).
use tauri::tray::TrayIconBuilder;
// "Mutex" is a lock: only one part of the program (the page's command OR the cursor thread) may touch the shared box at a time, so they never read half-written numbers.
use std::sync::Mutex;
// "Duration" is a length of time, we need it to wait between two cursor checks.
use std::time::Duration;
// GetAsyncKeyState asks Windows "is this key or mouse button held down right now?" and VK_LBUTTON is the left mouse button. The tap watch in the cursor thread uses them (Windows only).
#[cfg(windows)]
use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LBUTTON};

// The volume watcher lives in its own file, volume.rs (Windows only).
mod volume;
// The sound level (peak meter of the speaker) for the wave on the Music tab: the page switches it on and off with the command audio_level_watch.
mod audiolevel;
// The pitch ranges of the sound, for the bars on the Music tab.
mod spectrum;
// The brightness watcher lives in its own file, brightness.rs (Windows only).
mod brightness;
// The Bluetooth watcher lives in its own file, bluetooth.rs (Windows only).
mod bluetooth;
// The backup file of everything the page saves (settings, Home layout, to-dos ...) lives in backup.rs: it restores the data if the window's own storage is ever wiped.
mod backup;
// The battery level of connected Bluetooth devices (headphones, mouse, controller) for the Battery widget lives in btbattery.rs (Windows only).
mod btbattery;
// The shortcut pills open apps, folders and links through shortcuts.rs (Windows only).
mod shortcuts;
// The choosing helpers of the settings window (installed apps, pick a file or folder) live in picker.rs.
mod picker;
// The Wi-Fi watcher lives in its own file, wifi.rs (Windows only).
mod wifi;
// The Caps Lock watcher lives in its own file, lockkeys.rs (Windows only).
mod lockkeys;
// The notification watcher lives in its own file, notifications.rs (Windows only).
mod notifications;
// The app icon finder lives in its own file, icon.rs (Windows only). notifications.rs uses it.
mod icon;
// The Downloads watcher lives in its own file, downloads.rs (Windows only).
mod downloads;
// The installed-games finder lives in its own file, gamescan.rs. Game mode uses its list to know which programs are games.
mod gamescan;
// Game mode lives in its own file, gamemode.rs: it notices when one of the games is in front or closes (Windows only).
mod gamemode;
// The game pill numbers (CPU, RAM, GPU, temperature) live in gamestats.rs: measured once a second, only while a game is in front.
mod gamestats;
// Counting the game's frames per second (an ETW session) lives in gamefps.rs; gamestats.rs starts and stops it.
mod gamefps;
// The Discord voice pill talks to Discord through a local pipe. discordrpc.rs is its first part: the frame codec (bytes <-> messages).
mod discordrpc;
// Discord voice service: OAuth login, voice channel events, mute / deafen / leave (uses discordrpc.rs).
mod discord;
// The music pill's data (what every app is playing: title, artist, album picture, position) lives in media.rs (Windows only).
mod media;
// The lyrics finder (asks LRCLIB and, later, NetEase, Apple and Kugou; saves every answer on disk) lives in lyrics.rs. The page asks it with the command lyrics_get.
mod lyrics;
// The moving covers (a song's looping video) are found in motion.rs. The page asks with the command motion_get.
mod motion;
// Word-by-word lyrics (Apple, NetEase, Kugou): their formats, and the check that a word-timed answer is the same song on the same clock. lyrics.rs uses it.
mod lyrics_words;
// The Shazam widget's fingerprint maker (turns 16 kHz sound into the signature Shazam recognises). Pure maths, see shazam_sig.rs.
mod shazam_sig;
// The Shazam widget's recorder (listens to what the PC plays, Windows only) and its engine (asks Shazam, keeps the history, commands for the page).
mod shazam_capture;
mod shazam;
// The Clipboard tab's engine: watches the Windows clipboard (text, files, pictures) and keeps the list of cards. See clipboard.rs.
mod clipboard;
// The Record tab's helper: lists the recordings folder, opens files, starts OBS. See record.rs.
mod record;
// The Controls tab: reads and flips brightness, volume, Wi-Fi, Bluetooth, night light, focus and the power mode.
mod controls;
// The live picture of the desktop behind the island (for the Glass and Frost themes) lives in glassdxgi.rs (Windows only). The page asks for it at http://glass.localhost/capture.
mod glassdxgi;
// The live wallpaper (task 101): a video window behind the desktop icons lives in wallpaper.rs. The page starts and stops it with the commands wallpaper_start and wallpaper_stop.
mod wallpaper;
// The desktop widgets' windows (deskwidgets.rs).
mod deskwidgets;
// The Islet taskbar (taskbar.rs).
mod taskbar;
// Glass / Frost on the real Windows taskbar (winbar.rs).
mod winbar;
// Islet's own Start menu (startmenu.rs).
mod startmenu;
// Islet's look on the real Windows Start menu (winstart.rs).
mod winstart;
// Small still pictures of videos and photos for the Wallpaper tab (thumbs.rs).
mod thumbs;
// The lock screen picture (task 101 step 5): lockscreen.rs sets a still picture as the Windows lock screen and can put the old one back.
mod lockscreen;
// Is the user on the desktop or inside an app? foreground.rs watches the front window for the "Island visibility" setting (task 106).
mod foreground;
// The engine (task 103): enginekeys.rs keeps the API keys of the AI providers locked with Windows DPAPI. The page can only save a key and ask "is it set?".
mod enginekeys;
// The engine's talk to the AI providers (task 103, E2): engineapi.rs builds the requests in the two formats, sends them and reads the answers.
mod engineapi;
// Reading an answer that arrives in pieces (task 103, E3): enginestream.rs.
mod enginestream;
// The conversation (task 103, E3): engine.rs keeps the history and pushes the answer to the page as events.
mod engine;
// Push to talk (task 103, E4b): ptt.rs watches the Right Ctrl key and tells the page when it is held.
mod ptt;
// Ghost mode: tap Ctrl on the island to click through it.
mod ghost;
// Dictation (task 142): hold a key, talk, the words are written into the app in front.
mod dictation;
// Speech to text (task 103, E4b): enginestt.rs sends the recorded voice to a Whisper service and gives back the words.
mod enginestt;
mod parakeet; // offline speech to text (the Parakeet model on this PC)
// The things the engine can DO (task 103, E5): enginetools.rs is the tool table and runs the tools. fastpath.rs (E7) runs plain commands without asking the model.
mod enginemedia; // YouTube and Spotify search / play
mod searchcards; // result cards
mod enginetools;
// The tools that live in the page (task 139, P1): the bridge between the engine and the island page.
mod enginepage;
// Per-app volume (the Volume Mixer sessions) for the voice engine.
mod appvolume;
// The list of ways back for "undo that".
mod engineundo;
// Window and desktop control (minimize, snap, lock ...) for the voice engine.
mod windowsctl;
mod guard; // the gate: Allow + Stop before Islet presses anything
mod screenpress; // presses a button of the window in front (engine tool screen_press)
#[allow(dead_code)] // wired to the engine when the port is complete
mod skylanguages; // tidies what was said (ported from Opensky)
#[allow(dead_code)] // wired to the engine when the port is complete
mod skyshortcuts; // fixed phrases that press keys (ported from Opensky)
#[allow(dead_code)] // wired to the engine when the port is complete
mod skycommands; // turns words into commands (being ported)
mod skyplan; // the screen tool a model uses and the checks on its plans (ported from Opensky)
mod skyconversation; // spots follow-up questions that need no screen (ported from Opensky)
#[allow(dead_code)] // wired to the engine when the port is complete
mod skynumbers; // "show numbers" and "click 7" (being ported)
#[allow(dead_code)] // wired to the engine when the port is complete
mod skycomplete; // is this already a whole command? (ported from Opensky)
mod skycost; // would a mistake cost something? (ported from Opensky)
mod skyguardclass; // the safety check itself (being ported)
mod skyglide; // Opensky's slower mouse
mod skyguard; // small helpers of the safety check (ported from Opensky)
#[allow(dead_code)] // wired to the engine when the port is complete
mod skypatch; // compares two pictures of the screen (ported from Opensky)
mod skymap; // the list of controls a model may point at (ported from Opensky)
mod screentype; // types into a field of the window in front (engine tool screen_type)
mod screencontrols; // reads the names of the buttons of the window in front (engine tool screen_controls)
mod skyfocus; // which box gets the keys (ported from Opensky)
mod skyhands; // counts clicks and key presses (ported from Opensky)
mod skytakeover; // notices the person taking over (ported from Opensky)
mod skylocalsend; // sends a request to the local model (ported from Opensky)
mod skystatus; // status words and opened-app check (ported from Opensky)
mod skyscreens; // which monitor a screen task looks at
mod skydesk; // the real system calls for the safety check
mod skycontrols; // look-only calls for the safety check (being ported)
mod skyframes; // pictures of the screen for the safety check
mod skyscroll; // did the page really scroll?
mod skypress; // presses a button for the safety check
mod skyreal; // the real calls of the safety check, put together
mod skyi18n; // Opensky's messages in Korean and Chinese (not used yet)
mod skyinput; // sends real clicks and keys
mod skysend; // the one sender: check, send, look
mod skyconnect; // presses one button through the safety check
mod skyloop; // rules of the look, ask, act loop (ported from Opensky)
mod skyview; // whole screen or close-up for the model (ported from Opensky)
mod skyagent; // the look, ask, act loop (ported from Opensky)
mod skyask; // asks the model for its next step, with pictures
mod skyrun; // the loop on the real screen (screen_task)
mod skyoneview; // "One window only": the picture of one window
mod skylearnrun; // "learn workflow": writes down what Islet does
mod skynumbersrun; // "show numbers" and "click 7" on the real screen
mod skyopen; // "open" in a screen task
mod skyanswer; // reads a spoken answer to a question (ported from Opensky)
mod skyworkflows; // saved workflows (ported from Opensky)
#[allow(dead_code)] // not used yet
mod skyreplay; // replays a saved workflow (ported from Opensky)
#[allow(dead_code)] // not used yet
mod skylocalask; // the loop for a model on this PC (ported from Opensky)
#[allow(dead_code)] // not used yet
mod skytranscribe; // speech to text with a local server (ported from Opensky)
#[allow(dead_code)] // not used yet
mod skyclipboard; // the Windows clipboard for pasting (ported from Opensky)
mod skysave; // replaces a file safely (ported from Opensky)
mod skylearning; // learns a workflow from actions (ported from Opensky)
mod skysound; // sound levels and WAV (ported from Opensky)
mod skyvoiced; // is there a voice? (ported from Opensky)
mod skywake; // waits for the wake phrase (ported from Opensky)
mod skyoptions; // checks one setting (ported from Opensky)
mod skygateway; // model server addresses (ported from Opensky)
mod skymodels; // which models a service offers (ported from Opensky)
mod skyspeech; // when somebody starts and stops speaking (ported from Opensky)
mod skybrowser_commands; // the "browser ..." commands (ported from Opensky)
mod skysample; // the exact dots of a close-up (ported from Opensky)
mod skycapture; // may Windows take screen pictures? (ported from Opensky)
mod skypaste; // pasting without losing the clipboard (ported from Opensky)
mod skyapps; // starting installed apps (ported from Opensky)
mod skyfront; // which app is in front (ported from Opensky)
mod skyopenai; // OpenAI's request and reply shapes (ported from Opensky)
mod skyhotkey; // the shortcut that opens it (ported from Opensky)
mod skystream; // reading a model's reply (ported from Opensky)
mod skychat; // the request and failure words of the chat loop (ported from Opensky)
mod skytrouble; // failure words and buttons (ported from Opensky)
mod skyservices; // how each model service differs (ported from Opensky)
mod skydownload; // fetching one pinned file (ported from Opensky)
mod skyproxy; // the system's proxy (ported from Opensky)
mod skyexamples; // drawings for "things you can say" (ported from Opensky)
mod skyproviders; // settings about model services and keys (ported from Opensky)
mod skypointing; // finding one label among read words (ported from Opensky)
mod skypointer; // borrowing the mouse pointer (ported from Opensky)
mod skyai; // the services in the words people see (ported from Opensky)
mod skyrealtime; // model instructions and live-connection words (ported from Opensky)
mod skycerts; // trusting this computer's certificates (ported from Opensky)
mod skymemory; // keeping a program in memory (ported from Opensky)
mod skyquestion; // the words of an approval question (ported from Opensky)
mod skydiag; // "check my computer" (ported from Opensky)
mod skywindowonly; // "one window only" (ported from Opensky)
mod skyvisibility; // when the bar hides and comes back (ported from Opensky)
mod skyshare; // which screen is looked at (ported from Opensky)
mod skyupdates; // which release is newer (ported from Opensky)
mod skygemini_wire; // messages of the live voice connections (ported from Opensky)
mod skygemini_turn; // one Gemini Live conversation without the socket (not used yet)
mod skyrealtime_turn; // the rounds of an OpenAI live conversation (not used yet)
mod skysession; // drives one live voice conversation (not used yet)
mod skybrowser_picture; // the control's picture for the approval card (not used yet)
mod skybrowser_gate; // one browser job at a time, time limit, stop (not used yet)
mod skylisten; // hears the answer to an open question (not used yet)
mod skysocket; // the web socket of the live conversations (not used yet)
mod skyconnector; // fetching Codex for the ChatGPT sign-in (ported from Opensky)
mod skyconnections; // checks a key or an own server (ported from Opensky)
mod skygemini; // rules of a Gemini Live conversation (ported from Opensky)
mod skylogin; // start at login (ported from Opensky)
mod skypresence; // what the tray menu offers (ported from Opensky)
mod skywhisper; // runs a packaged speech server (ported from Opensky)
mod skyminicpm; // the MiniCPM caption model (ported from Opensky)
mod skyondevice; // the private model on this computer (ported from Opensky)
#[allow(dead_code)] // wired to the engine when the port is complete
mod skylocalvision; // the local model's rules (being ported from Opensky)
#[allow(dead_code)] // wired to the engine when the port is complete
mod skylocalservices; // which local server and model may be used (being ported)
#[allow(dead_code)] // wired to the engine when the port is complete
mod skytranscript; // checks on sound clips and transcripts (ported from Opensky)
#[allow(dead_code)] // wired to the engine when the port is complete
mod skyframe_trim; // cuts a window's invisible border (ported from Opensky)
#[allow(dead_code)] // wired to the engine when the port is complete
mod skybrowser; // rules of the private browser (being ported from Opensky)
#[allow(dead_code)] // wired to the engine when the port is complete
mod skybrowser_window; // the private WebView2 window (being ported)
#[allow(dead_code)] // wired to the engine when the port is complete
mod skycodex; // the ChatGPT sign-in through Codex (being ported)
#[allow(dead_code)] // wired to the engine when the port is complete
mod skycodex_server; // starting and talking to Codex (being ported)
#[allow(dead_code)] // wired to the engine when the port is complete
mod skycodex_turn; // one request through Codex (being ported)
#[allow(dead_code)] // wired to the engine when the port is complete
mod skycodex_session; // setting up a Codex thread (being ported)
#[allow(dead_code)] // wired to the engine when the port is complete
mod skyvoicematch; // naming a button by voice (ported from Opensky)
mod fastpath;
// Summarize what the PC is playing.
mod listen;
// PC stats and the speed test.
mod pcstats;
// Network speed right now.
mod netstats;
// The apps that use the processor and graphics card most.
mod topapps;
// WhatsApp (task 147): runs the Node helper and reports how the link is doing.
mod whatsapp;

// Where the island is inside the window, in CSS pixels (the page's own pixels, before screen scaling). "Copy" lets us take a quick copy of it out of the lock.
#[derive(Clone, Copy)]
struct Rect {
    // Distance from the window's left edge to the island's left edge.
    x: f64,
    // Distance from the window's top edge to the island's top edge.
    y: f64,
    // How wide the island is.
    width: f64,
    // How tall the island is.
    height: f64,
}

// The shared box that holds the newest island rectangle. The page writes it, the cursor thread reads it.
struct IslandRect(Mutex<Rect>);

// The second shared box: where the DOCK is (the bar of tab buttons under the open island). Its width and height are 0 while the dock is hidden, so it takes no clicks then.
struct DockRect(Mutex<Rect>);

// The third shared box: where the SIDE PILLS are (the small pills beside the main pill, see src/sidepills.ts). It is ONE rectangle that holds all of them. Its width and height are 0 while there is no side pill, so it takes no clicks then.
struct SideRect(Mutex<Rect>);

// The fourth shared box: where the two EDGE DOCKS are (the tall pills on the left and right edge of the screen, see src/edgedock.ts). Slot 0 = left, slot 1 = right. A dock that is hidden reports 0 x 0, so it takes no clicks then.
struct EdgeRects(Mutex<[Rect; 2]>);

// The fifth shared box: where the WhatsApp PHOTO PANEL under the island is (src/popups/whatsappPhoto.ts). 0 x 0 while there is none.
struct PanelRect(Mutex<Rect>);

// The page reports the photo panel like the dock.
#[tauri::command]
fn set_panel_rect(rect: State<'_, PanelRect>, x: f64, y: f64, width: f64, height: f64) {
    *rect.0.lock().unwrap() = Rect { x, y, width, height };
}

// A "command" is a Rust function the page can call by name. The page calls this one every time the island moves or changes size.
#[tauri::command]
fn set_island_rect(rect: State<'_, IslandRect>, x: f64, y: f64, width: f64, height: f64) {
    // Lock the box (wait if the cursor thread is reading it right now), and replace the old rectangle with the new one.
    *rect.0.lock().unwrap() = Rect { x, y, width, height };
}

// A command like the one above, for the dock. The page calls it when the dock appears, disappears or moves (it reports 0 x 0 when the dock is hidden).
#[tauri::command]
fn set_dock_rect(rect: State<'_, DockRect>, x: f64, y: f64, width: f64, height: f64) {
    // Replace the old dock rectangle with the new one.
    *rect.0.lock().unwrap() = Rect { x, y, width, height };
}

// A command like the one above, for the side pills. The page calls it when a side pill appears, disappears or moves (it reports 0 x 0 when there is none).
#[tauri::command]
fn set_side_rect(rect: State<'_, SideRect>, x: f64, y: f64, width: f64, height: f64) {
    // Replace the old side rectangle with the new one.
    *rect.0.lock().unwrap() = Rect { x, y, width, height };
}

// A command like the ones above, for one edge dock. slot 0 = the left dock, slot 1 = the right dock. The page calls it when that dock appears, disappears or moves (0 x 0 = hidden).
#[tauri::command]
fn set_edge_rect(rects: State<'_, EdgeRects>, slot: usize, x: f64, y: f64, width: f64, height: f64) {
    // Only slot 0 and 1 exist; anything else is ignored.
    if slot < 2 {
        rects.0.lock().unwrap()[slot] = Rect { x, y, width, height };
    }
}

// Open the settings window, or bring it to the front if it is already open.
fn open_settings(app: &AppHandle) {
    // If a window called "settings" already exists, do not make a second one.
    if let Some(existing) = app.get_webview_window("settings") {
        // Show it (in case it was hidden), restore it (in case it was minimised) and give it the keyboard focus. "let _ =" means: we do not care if one of these fails.
        let _ = existing.show();
        let _ = existing.unminimize();
        let _ = existing.set_focus();
        // Done, nothing more to build.
        return;
    }
    // No settings window yet: build one. It loads settings.html (our second page), has no title bar, and is NOT always on top or see-through, so it behaves like any normal Windows window.
    let _ = WebviewWindowBuilder::new(app, "settings", WebviewUrl::App("settings.html".into()))
        // The text in the window's title bar.
        .title("Islet settings")
        // No Windows title bar (so no minimize / maximize): the page draws its own close button.
        .decorations(false)
        // Double-clicking the drag strip must not maximize it either.
        .maximizable(false)
        // The size when it opens, in CSS pixels: wide enough for a sidebar on the left and a page on the right.
        .inner_size(1100.0, 760.0)
        // The smallest size the user can drag it to.
        .min_inner_size(760.0, 520.0)
        // Open in the middle of the screen.
        .center()
        // Create it for real.
        .build();
}

// Every Rust program starts at the function called "main".
// Put the "layered" style back on the window with a see-through value of 254 (of 255), so browsers (Brave, Chrome) do not treat our full-screen window as a solid cover and stop drawing their video (task 89). Best effort: if anything fails the island works as before.
fn keep_window_layered(window: &tauri::WebviewWindow) {
    // The raw Windows handle of the window (nothing to do when we cannot get it).
    let Ok(tauri_hwnd) = window.hwnd() else { return };
    // Tauri uses another version of the windows library, so copy the handle's number into our own handle type.
    let hwnd = windows::Win32::Foundation::HWND(tauri_hwnd.0 as _);
    unsafe {
        // The window's current extra styles.
        let style = windows::Win32::UI::WindowsAndMessaging::GetWindowLongPtrW(hwnd, windows::Win32::UI::WindowsAndMessaging::GWL_EXSTYLE);
        // Add the layered style (without touching the click-through bit, which tao manages).
        windows::Win32::UI::WindowsAndMessaging::SetWindowLongPtrW(hwnd, windows::Win32::UI::WindowsAndMessaging::GWL_EXSTYLE, style | windows::Win32::UI::WindowsAndMessaging::WS_EX_LAYERED.0 as isize);
        // 254 of 255 = one step see-through: not noticeable, but "not solid" for the browser.
        let _ = windows::Win32::UI::WindowsAndMessaging::SetLayeredWindowAttributes(hwnd, windows::Win32::Foundation::COLORREF(0), 254, windows::Win32::UI::WindowsAndMessaging::LWA_ALPHA);
    }
}

// The opposite of keep_window_layered: set the window's see-through value back to 255 (fully solid, so Windows' window manager does NOT have to blend the whole full-screen window with the desktop on every picture). Called when the window goes back to letting clicks fall through, where the browsers are already fine (the window is then marked click-through, which Chromium does not treat as a solid cover). Without this the 254 stayed forever and kept the graphics card busy (found by testing old versions, 2026-12-13). Best effort: if anything fails nothing changes.
fn settle_window_alpha(window: &tauri::WebviewWindow) {
    // The raw Windows handle of the window (nothing to do when we cannot get it).
    let Ok(tauri_hwnd) = window.hwnd() else { return };
    // Tauri uses another version of the windows library, so copy the handle's number into our own handle type.
    let hwnd = windows::Win32::Foundation::HWND(tauri_hwnd.0 as _);
    unsafe {
        // 255 of 255 = not see-through at all: no extra blending for the window manager. (The layered style itself is left alone, tao manages it.)
        let _ = windows::Win32::UI::WindowsAndMessaging::SetLayeredWindowAttributes(hwnd, windows::Win32::Foundation::COLORREF(0), 255, windows::Win32::UI::WindowsAndMessaging::LWA_ALPHA);
    }
}

// "Follow the cursor": true while the island jumps to whatever screen the cursor is on.
static FOLLOW: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
// Makes sure the following thread is started only once.
static FOLLOWER: std::sync::Once = std::sync::Once::new();

// One screen, as the settings window gets it.
#[derive(serde::Serialize)]
struct ScreenInfo {
    main: bool,  // is it Windows' main screen?
    width: u32,  // real dots across
    height: u32, // real dots down
}

// The settings window asks which screens exist, so it only offers real ones.
#[tauri::command]
fn screen_list(window: tauri::WebviewWindow) -> Result<Vec<ScreenInfo>, String> {
    let main = window.primary_monitor().map_err(|e| e.to_string())?.map(|m| *m.position()); // where the main screen starts
    let screens = window.available_monitors().map_err(|e| e.to_string())?; // every screen, in Windows' order
    Ok(screens.iter().map(|m| ScreenInfo { main: Some(*m.position()) == main, width: m.size().width, height: m.size().height }).collect())
}

// True while a file is being dragged out of the Clipboard tab (clipboard.rs sets it, the mouse loop below reads it).
pub static DRAG_OUT: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

// Move the island's window so it covers one screen.
fn cover_screen(window: &tauri::WebviewWindow, monitor: &tauri::Monitor) -> Result<(), String> {
    // The screen's top-left corner and size in real dots.
    let position = *monitor.position();
    let size = *monitor.size();
    // Twice: when the new screen has another display scale, Windows may change the window size once while it moves, so the second round puts it right.
    for _ in 0..2 {
        // Top-left corner onto the screen's top-left corner.
        window.set_position(position).map_err(|e| e.to_string())?;
        // 1 dot shorter than the screen: a window that covers the screen exactly is treated as "full screen" by Windows and the graphics driver, which can hide everything else, cursor included.
        window.set_size(tauri::PhysicalSize::new(size.width, size.height - 1)).map_err(|e| e.to_string())?;
    }
    Ok(())
}

// Five times a second, while following is on: is the cursor on another screen than the island? Then move there.
fn follow_cursor(window: tauri::WebviewWindow) {
    loop {
        std::thread::sleep(std::time::Duration::from_millis(200));
        if !FOLLOW.load(std::sync::atomic::Ordering::Relaxed) { continue } // switched off
        // Not while the left button is held: something may be being dragged.
        if unsafe { windows::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState(1) } < 0 { continue }
        let (Ok(cursor), Ok(screens), Ok(Some(now))) = (window.cursor_position(), window.available_monitors(), window.current_monitor()) else { continue };
        // The screen the cursor is inside of.
        let under = screens.iter().find(|m| {
            let (p, s) = (m.position(), m.size());
            cursor.x >= p.x as f64 && cursor.x < (p.x + s.width as i32) as f64 && cursor.y >= p.y as f64 && cursor.y < (p.y + s.height as i32) as f64
        });
        if let Some(screen) = under.filter(|m| m.position() != now.position()) { let _ = cover_screen(&window, screen); }
    }
}

// Put the island on a chosen screen (task 125). index -1 = follow the cursor, 0 = the main screen, 1 and up = the Nth screen in the order Windows lists them; a number with no screen falls back to the main screen.
#[tauri::command]
fn set_island_screen(window: tauri::WebviewWindow, index: i32) -> Result<(), String> {
    FOLLOW.store(index < 0, std::sync::atomic::Ordering::Relaxed); // following or not
    if index < 0 {
        FOLLOWER.call_once(move || { std::thread::spawn(move || follow_cursor(window)); }); // the thread does the moving
        return Ok(());
    }
    // Every screen, in Windows' order.
    let screens = window.available_monitors().map_err(|e| e.to_string())?;
    // The wanted screen: only when a number of 1 or more was asked and that screen exists.
    let wanted = if index >= 1 { screens.get((index - 1) as usize).cloned() } else { None };
    // Otherwise the main screen.
    let monitor = match wanted {
        Some(m) => m,
        None => window.primary_monitor().map_err(|e| e.to_string())?.ok_or("no main screen found")?,
    };
    cover_screen(&window, &monitor)
}

fn main() {
    // Started as the taskbar's safety net (taskbar.rs): wait, give the Windows taskbar back, stop.
    let args: Vec<String> = std::env::args().collect();
    if args.get(1).is_some_and(|a| a == "--restore-taskbar") {
        if let Some(pid) = args.get(2).and_then(|p| p.parse().ok()) { taskbar::restore_after(pid); }
        return;
    }
    // Make a new Tauri app with the default settings.
    tauri::Builder::default()
        // Create the shared box BEFORE anything runs. It starts with an empty rectangle (0 x 0), so until the page reports the island, every click passes through.
        .manage(IslandRect(Mutex::new(Rect { x: 0.0, y: 0.0, width: 0.0, height: 0.0 })))
        // The dock box starts empty too (0 x 0), so the dock takes no clicks until the page reports it.
        .manage(DockRect(Mutex::new(Rect { x: 0.0, y: 0.0, width: 0.0, height: 0.0 })))
        // The side pills box starts empty too (0 x 0), so there is no click area until the page reports a side pill.
        .manage(SideRect(Mutex::new(Rect { x: 0.0, y: 0.0, width: 0.0, height: 0.0 })))
        // Both edge docks start hidden (0 x 0), so they take no clicks until the page reports them.
        .manage(EdgeRects(Mutex::new([Rect { x: 0.0, y: 0.0, width: 0.0, height: 0.0 }; 2])))
        // The photo panel's box, empty at the start.
        .manage(PanelRect(Mutex::new(Rect { x: 0.0, y: 0.0, width: 0.0, height: 0.0 })))
        // Tell Tauri which commands the page is allowed to call.
        // set_island_rect: the island page reports where the island is. gamescan::scan_games: the settings page asks for the list of installed games. gamemode::set_games: the page hands game mode the list of games to react to.
        .invoke_handler(tauri::generate_handler![set_island_rect, set_dock_rect, set_side_rect, set_edge_rect, set_panel_rect, gamescan::scan_games, gamemode::set_games, discord::discord_start, discord::discord_command, audiolevel::audio_level_watch, media::media_snapshot, media::media_control, lyrics::lyrics_get, motion::motion_get, shazam::shazam_listen, shazam::shazam_history, shazam::shazam_clear, shazam::shazam_open, clipboard::clipboard_snapshot, clipboard::clipboard_action, clipboard::clipboard_clear, clipboard::clipboard_add_files, clipboard::clipboard_drag_out, clipboard::clipboard_set_keep, clipboard::clipboard_read_text, clipboard::clipboard_write_text, record::record_list, record::record_action, record::record_open_folder, record::record_launch_obs, controls::controls_get, controls::controls_set, btbattery::bluetooth_batteries, backup::backup_load, backup::backup_save, shortcuts::shortcut_open, shortcuts::shortcut_icon, shortcuts::media_app_icon, shortcuts::media_site, shortcuts::site_icon, picker::list_apps, picker::pick_path, glassdxgi::glass_set_enabled, glassdxgi::glass_set_region, glassdxgi::glass_status, wallpaper::wallpaper_start, wallpaper::wallpaper_stop, wallpaper::wallpaper_restore, wallpaper::wallpaper_list, thumbs::wallpaper_thumb, wallpaper::wallpaper_set_picture, lockscreen::lockscreen_set, lockscreen::lockscreen_restore, lockscreen::lockscreen_has_original, lockscreen::lockscreen_watch_unlock, lockscreen::lockscreen_set_art, foreground::foreground_desktop, foreground::foreground_fullscreen, enginekeys::engine_key_add, enginekeys::engine_key_remove, enginekeys::engine_key_status, engineapi::engine_test, engineapi::engine_models, engine::engine_ask, engine::engine_cancel, guard::guard_answer, guard::focus_last_app, engine::engine_reset, engine::engine_interpreter, searchcards::search_cards, enginepage::engine_page_result, appvolume::app_volume_control, windowsctl::windows_control, ptt::ptt_set_enabled, dictation::dictation_set_key, dictation::dictation_write, enginestt::engine_transcribe, skylogin::login_set, listen::listen_record, listen::listen_stop, listen::listen_summarize, pcstats::pc_stats, pcstats::pc_numbers, pcstats::speed_part, pcstats::speed_stop, netstats::net_bytes, topapps::top_apps, set_island_screen, screen_list, ghost::ghost_set_enabled, winbar::winbar_look, winstart::winstart_look, startmenu::start_look, startmenu::start_power, startmenu::start_picture, startmenu::start_user, startmenu::start_icon, startmenu::start_seed, deskwidgets::desktop_widget, deskwidgets::desk_picture, deskwidgets::desk_wall, deskwidgets::desk_edit_done, deskwidgets::desk_sink, deskwidgets::desk_covered, deskwidgets::desk_hold, deskwidgets::desk_others, taskbar::taskbar_show, taskbar::taskbar_windows, taskbar::taskbar_activate, taskbar::taskbar_start, taskbar::taskbar_quick, taskbar::taskbar_peek, taskbar::taskbar_close, taskbar::taskbar_panel, taskbar::taskbar_tray, taskbar::taskbar_tray_do, taskbar::taskbar_pins, taskbar::taskbar_settings, whatsapp::whatsapp_set_enabled, whatsapp::whatsapp_status, whatsapp::whatsapp_logout, whatsapp::whatsapp_send, whatsapp::whatsapp_send_file, whatsapp::whatsapp_send_voice])
        // The address http://glass.localhost/capture answers with the newest desktop picture (raw bytes), so the page can read it fast without going through JSON.
        .register_uri_scheme_protocol("glass", |_ctx, _request| glassdxgi::capture_response())
        // "setup" runs ONE time, right when the app starts and the window exists.
        .setup(|app| {
            guard::watch_front(); // remembers the app you were in, for the Chat tab
            // Find our window (the one called "main" in tauri.conf.json).
            let window = app.get_webview_window("main").expect("window main not found");
            // Find the screen the window is on. "if let" means: only do the next lines if a screen was found.
            if let Some(monitor) = window.current_monitor()? {
                // The screen's own top-left corner in real dots (matters on a second screen, whose start is not 0). The star copies the value out of the reference.
                let screen_position = *monitor.position();
                // The whole screen's size in real dots (width and height together).
                let screen_size = *monitor.size();
                // Make the window exactly as big as the whole screen, so the island can grow later and we never have to change the window size again.
                // 1 dot shorter than the screen, for the same reason as in set_island_screen above.
                window.set_size(tauri::PhysicalSize::new(screen_size.width, screen_size.height - 1))?;
                // Put the window's top-left corner on the screen's top-left corner, so it covers everything.
                window.set_position(screen_position)?;
            }

            // FOREGROUND (task 106): start watching whether the desktop or an app is in front. The page gets the message "foreground-desktop" (true / false) when it changes.
            foreground::start(app.handle().clone());

            // GLASS: start the capture thread. It sleeps (costs nothing) until the page switches a glass theme on.
            glassdxgi::start(app.handle().clone());

            // VOLUME: start watching the speaker volume. From now on the page gets the message "volume-changed" whenever the volume or mute changes.
            volume::start(app.handle().clone());

            // AUDIO LEVEL: start the (sleeping) reader of the speaker's peak meter. It only works while the Music tab asks for it.
            audiolevel::start(app.handle().clone());

            // BRIGHTNESS: start watching the screen brightness. From now on the page gets the message "brightness-changed" whenever it changes.
            brightness::start(app.handle().clone());

            // BLUETOOTH: start watching paired Bluetooth devices. From now on the page gets the message "bluetooth-changed" (name + connected / disconnected) whenever one connects or disconnects.
            bluetooth::start(app.handle().clone());
            // WI-FI: start watching the Wi-Fi. The page gets the message "wifi-state" (connected + network name) whenever it connects or is lost.
            wifi::start(app.handle().clone());
            // Start the media watcher (what every app is playing) on its own thread.
            media::start(app.handle().clone());

            // LOCK KEYS: start watching Caps Lock. From now on the page gets the message "lockkey-changed" (on or off) whenever it is pressed. No other key is looked at.
            lockkeys::start(app.handle().clone());

            // PUSH TO TALK: start watching the Right Ctrl key (task 103, E4b). It stays asleep until the page switches the setting on; the page then gets the message ptt-state (down: true / false).
            ptt::start(app.handle().clone());
            // DICTATION: watch the dictation key (asleep until the page chooses one).
            dictation::start(app.handle().clone());

            // NOTIFICATIONS: start watching the Windows notification database. From now on the page gets the message "notification-arrived" (app, title, text, kind) whenever any app shows a toast. Toasts that were already there are never replayed.
            notifications::start(app.handle().clone());

            // DOWNLOADS: start watching the Downloads folder. From now on the page gets the message "download-changed" (start, progress, done, canceled, stalled) while a browser saves a file. Nothing is scanned: Windows tells us when the folder changes.
            downloads::start(app.handle().clone());

            // GAME MODE: start watching which window is in front. From now on the page gets the message "game-changed" (on, in front, game) when one of the games starts, goes behind, comes back or closes. Nothing is checked on a timer: Windows tells us.
            gamemode::start(app.handle().clone());

            // GAME STATS: start the sleeping measuring thread. It wakes only while a game is running AND in front, then sends "game-stats" once a second.
            gamestats::start(app.handle().clone());

            // CLIPBOARD: start the clipboard watcher. From now on the page gets the message "clipboard-items" (the whole list of cards) whenever something is copied or a card changes. It looks at Windows' change counter only, so it costs almost nothing.
            clipboard::start(app.handle().clone());

            // CLICK-THROUGH: a copy of the app's handle, so the thread below can reach the shared rectangle.
            let handle = app.handle().clone();
            // A second copy of the window for the thread (a window can be copied cheaply, it is only a pointer to the real one).
            let click_window = window.clone();
            // Start a background thread: a second worker that runs next to the window, so waiting in it never freezes the island.
            std::thread::spawn(move || {
                // The last answer we gave the window ("ignore clicks" or "take clicks"). None = we have not told it anything yet.
                let mut ignoring: Option<bool> = None;
                // Was one of our windows (the island or settings) in front in the last round?
                let mut ours_front = false;
                // The last thing we told the page about the top edge: true = the cursor touches the middle of the top edge of the screen. We only send a message when this changes.
                let mut edge_touching = false;
                // The last cursor position we sent for the glass swell (so we only send when it moved).
                let mut last_glass_cursor = (f64::MIN, f64::MIN);
                // TAP WATCH: was the left mouse button down in the last round?
                let mut was_down = false;
                // TAP WATCH: did the current press start "blind" (on the island while the window still ignored clicks)?
                let mut press_blind = false;
                // TAP WATCH for the side pills: the same idea, but a blind press on a side pill must NOT open the island, so it has its own flag and its own message (side-tap).
                let mut press_blind_side = false;
                // DRAG HOLD: true from a press that began on the island (or dock, or a side pill) until the button is let go. While it is true the window keeps taking clicks even when the cursor leaves the island, so a widget dragged out of the island keeps getting mouse moves and the release.
                let mut drag_hold = false;
                // TAP WATCH: when the window last started taking clicks (so a press right after it counts as blind).
                let mut last_taking = std::time::Instant::now();
                // Where the page starts, how Windows scales it and how wide it is. Asking the window for these wakes the app's main thread, so we remember the answers instead of asking every round.
                let mut place: Option<(tauri::PhysicalPosition<i32>, f64, f64)> = None;
                // When we last asked for them.
                let mut place_asked = std::time::Instant::now();
                // GHOST MODE: what it remembers between rounds, and what we told the page last.
                let mut ghost = ghost::Ghost::default();
                let mut was_ghost = false;
                // Repeat forever, as long as the app lives.
                loop {
                    // Wait a little (about 120 checks per second, the window stops ignoring clicks sooner when the cursor lands on the island) so we do not burn the processor.
                    std::thread::sleep(Duration::from_millis(8));
                    // Take a copy of the newest island rectangle out of the lock.
                    let rect = *handle.state::<IslandRect>().0.lock().unwrap();
                    // Take a copy of the newest dock rectangle too.
                    let dock = *handle.state::<DockRect>().0.lock().unwrap();
                    // And the newest side pills rectangle.
                    let side = *handle.state::<SideRect>().0.lock().unwrap();
                    // And the photo panel under the island.
                    let panel = *handle.state::<PanelRect>().0.lock().unwrap();
                    // And the two edge docks (left and right of the screen).
                    let edges = *handle.state::<EdgeRects>().0.lock().unwrap();
                    // Ask Windows directly where the mouse cursor is on the whole screen (real dots). This does not wake the app's main thread. If we cannot find out, skip this round.
                    let mut point = windows::Win32::Foundation::POINT::default();
                    if unsafe { windows::Win32::UI::WindowsAndMessaging::GetCursorPos(&mut point) }.is_err() { continue }
                    let cursor = tauri::PhysicalPosition::new(point.x as f64, point.y as f64);
                    // Ask the window for its place again only when we have none yet or the answer is older than 0.2 seconds (the island moved to another screen, or the scale changed).
                    if place.is_none() || place_asked.elapsed() >= Duration::from_millis(200) {
                        // Where the page area starts on the screen (real dots). If we cannot find out, skip this round.
                        let Ok(origin) = click_window.inner_position() else { continue };
                        // How much Windows scales the screen (1.0 = 100 percent). The page counts in CSS pixels, the cursor in real dots. If it fails, use 1.0.
                        let scale = click_window.scale_factor().unwrap_or(1.0);
                        // How wide the page area is, in real dots.
                        let width = click_window.inner_size().map(|size| size.width as f64).unwrap_or(0.0);
                        // Remember the three answers and when we got them.
                        place = Some((origin, scale, width));
                        place_asked = std::time::Instant::now();
                    }
                    // Take the remembered answers (there always are some here).
                    let Some((origin, scale, real_width)) = place else { continue };
                    // The cursor position inside the page, in CSS pixels: (screen dot - where the page starts) / scale.
                    let cursor_x = (cursor.x - origin.x as f64) / scale;
                    // Same for the vertical position.
                    let cursor_y = (cursor.y - origin.y as f64) / scale;
                    // GHOST MODE: is the island see-through right now? (ghost.rs watches the Ctrl tap.) The island, dock, side pills and photo panel count as "on it".
                    let parts = [(rect.x, rect.y, rect.width, rect.height), (dock.x, dock.y, dock.width, dock.height), (side.x, side.y, side.width, side.height), (panel.x, panel.y, panel.width, panel.height)];
                    let is_ghost = ghost.update((cursor_x, cursor_y), ghost::Spot::around(&parts));
                    // Tell the page only when it changes.
                    if is_ghost != was_ghost {
                        was_ghost = is_ghost;
                        let _ = handle.emit("ghost", is_ghost);
                    }
                    // GLASS: while a glass theme is on, tell the page where the cursor is (window CSS pixels), so the glass can swell toward it. Only sent when the cursor moved. Also sent in the black theme (task 50), for the black water edge in src/glass/blackSwell.ts.
                    // While the island is a ghost nothing is sent: the page keeps the shape it had (no hover buttons folding away, no water moving).
                    if !is_ghost && last_glass_cursor != (cursor_x, cursor_y) {
                        last_glass_cursor = (cursor_x, cursor_y);
                        let _ = handle.emit("cursor-pos", (cursor_x, cursor_y));
                    }
                    // How wide the page area is in CSS pixels (real dots divided by the scale). We need it to find the middle of the top edge.
                    let page_width = real_width / scale;
                    // (Once touching, the cursor may drift down to 16 pixels without losing the touch, because the hidden island grows a little to meet it.)
                    // Is the cursor touching the top edge? It must be in the top 3 pixels and within 160 pixels left or right of the middle, so tabs and window buttons in the corners never count.
                    let reach = if edge_touching { 16.0 } else { 3.0 };
                    let touching = !is_ghost && (0.0..=reach).contains(&cursor_y) && (cursor_x - page_width / 2.0).abs() <= 160.0;
                    // Only tell the page when the answer changed (so we do not send the same message 60 times a second).
                    if touching != edge_touching {
                        // Remember the new answer.
                        edge_touching = touching;
                        // Send the message "edge-touch" with true or false to the pages. The island page times how long the cursor rests there.
                        let _ = handle.emit("edge-touch", touching);
                    }
                    // Is the cursor inside the island rectangle? All four sides must agree.
                    let on_island = !is_ghost && cursor_x >= rect.x && cursor_x <= rect.x + rect.width && cursor_y >= rect.y && cursor_y <= rect.y + rect.height;
                    // Is the cursor inside the dock rectangle? (A hidden dock is 0 x 0, so the cursor is never inside it then.)
                    let on_dock = !is_ghost && dock.width > 0.0 && cursor_x >= dock.x && cursor_x <= dock.x + dock.width && cursor_y >= dock.y && cursor_y <= dock.y + dock.height;
                    // Is the cursor inside the side pills rectangle? (No side pill is 0 x 0, so the cursor is never inside it then.)
                    let on_side = !is_ghost && side.width > 0.0 && cursor_x >= side.x && cursor_x <= side.x + side.width && cursor_y >= side.y && cursor_y <= side.y + side.height;
                    // Is the cursor inside one of the edge docks? (A hidden dock is 0 x 0, so never.)
                    let on_edge = edges.iter().any(|e| e.width > 0.0 && cursor_x >= e.x && cursor_x <= e.x + e.width && cursor_y >= e.y && cursor_y <= e.y + e.height);
                    // Is the cursor on the photo panel?
                    let on_panel = !is_ghost && panel.width > 0.0 && cursor_x >= panel.x && cursor_x <= panel.x + panel.width && cursor_y >= panel.y && cursor_y <= panel.y + panel.height;
                    // The window must take clicks on the island OR on the dock.
                    let inside = on_island || on_dock;
                    // A file is being dragged out of the Clipboard tab: the hold ends, or no other window could receive it.
                    if DRAG_OUT.load(std::sync::atomic::Ordering::SeqCst) {
                        drag_hold = false;
                    }
                    // We want clicks to pass through when the cursor is on NOTHING of ours (island, dock, side pills).
                    let want_ignore = DRAG_OUT.load(std::sync::atomic::Ordering::SeqCst) || !(inside || on_side || on_edge || on_panel || drag_hold);
                    // TAP WATCH: is the left mouse button held down right now? (GetAsyncKeyState asks Windows directly, so it works even while our window lets clicks fall through. The top bit means "down".)
                    let down = unsafe { GetAsyncKeyState(i32::from(VK_LBUTTON.0)) } as u16 & 0x8000 != 0;
                    // The button was just pressed (it was up in the last round, it is down now).
                    if down && !was_down {
                        // The press is "blind" when it lands on the island but the window was (or had only just stopped) ignoring clicks, so the page may never receive it.
                        press_blind = inside && (ignoring != Some(false) || last_taking.elapsed() < Duration::from_millis(60));
                        // The same test for a press on a side pill.
                        press_blind_side = on_side && !inside && (ignoring != Some(false) || last_taking.elapsed() < Duration::from_millis(60));
                        // A press that began on our own parts holds the window open until the button is released (a drag may leave the island).
                        drag_hold = inside || on_side || on_edge || on_panel;
                    }
                    // The button was just released (it was down in the last round, it is up now).
                    if !down && was_down {
                        // A blind press that ends on the island: tell the page, which opens a closed island if its own click did not arrive.
                        if press_blind && inside {
                            let _ = handle.emit("island-tap", ());
                        }
                        // A blind press that ends on a side pill: tell the page where, so it can switch to that pill if its own click did not arrive.
                        if press_blind_side && on_side {
                            let _ = handle.emit("side-tap", (cursor_x, cursor_y));
                        }
                        // This press is finished.
                        press_blind = false;
                        press_blind_side = false;
                        // The button is up: the window may let clicks fall through again when the cursor is off the island.
                        drag_hold = false;
                    }
                    // Remember the button state for the next round.
                    was_down = down;
                    // Only talk to the window when the answer changed (so we do not repeat the same order 60 times a second).
                    let clicks_changed = ignoring != Some(want_ignore);
                    if clicks_changed {
                        // Tell the window: true = clicks fall through to the apps below, false = the window takes clicks again.
                        if click_window.set_ignore_cursor_events(want_ignore).is_ok() {
                            // Remember what we told it.
                            ignoring = Some(want_ignore);
                            // The moment the window started taking clicks again (the tap watch uses it).
                            if !want_ignore {
                                last_taking = std::time::Instant::now();
                            }
                        }
                    }
                    // Is one of our windows in front? Ask Windows who owns the front window. This counts the island too: it takes the focus when clicked.
                    let front_now = unsafe {
                        let front = windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow();
                        let mut owner: u32 = 0;
                        windows::Win32::UI::WindowsAndMessaging::GetWindowThreadProcessId(front, Some(&mut owner));
                        owner == std::process::id()
                    };
                    // Set the see-through value again when clicks start / stop (just above) or one of our windows comes to / leaves the front.
                    if clicks_changed || front_now != ours_front {
                        ours_front = front_now;
                        // 254 while the window takes clicks (task 89: browsers freeze their video behind a solid cover) and while one of our windows is in front (a solid full-screen window of the app in front can hide everything behind it, cursor included). Otherwise 255, which costs no graphics power.
                        if !want_ignore || ours_front {
                            keep_window_layered(&click_window);
                        } else {
                            settle_window_alpha(&click_window);
                        }
                    }
                }
            });

            // TRAY ICON: build the menu lines first. Each line gets an id (to know which one was clicked), the text shown, "true" = it can be clicked, and no keyboard shortcut.
            let settings_item = MenuItem::with_id(app, "settings", "Settings", true, None::<&str>)?;
            // The line that opens the desktop widget gallery.
            let widgets_item = MenuItem::with_id(app, "widgets", "Desktop widgets", true, None::<&str>)?;
            // The tick that lets the desktop widgets be moved, resized and removed.
            let edit_item = CheckMenuItem::with_id(app, "edit-widgets", "Edit desktop widgets", true, false, None::<&str>)?;
            let edit_tick = edit_item.clone(); // read inside the menu handler
            app.manage(edit_item.clone()); // the Done button unticks it
            // "Widget layouts": put a saved desktop setup up, or save the desktop as one (src/desktop/layouts.ts).
            let layout_lines = [("load-chill", "Chill"), ("load-focus", "Focus"), ("load-mine", "My layout"), ("save-chill", "Save desktop as Chill"), ("save-focus", "Save desktop as Focus"), ("save-mine", "Save desktop as My layout")]
                .map(|(id, text)| MenuItem::with_id(app, format!("layout-{id}"), text, true, None::<&str>));
            let [chill, focus, mine, keep_chill, keep_focus, keep_mine] = layout_lines;
            let layouts_menu = tauri::menu::Submenu::with_items(app, "Widget layouts", true, &[&chill?, &focus?, &mine?, &PredefinedMenuItem::separator(app)?, &keep_chill?, &keep_focus?, &keep_mine?])?;
            // The line that switches the island to the attached look (flat on the top edge).
            let attached_item = MenuItem::with_id(app, "look-attached", "Attached look", true, None::<&str>)?;
            // The line that switches the island to the floating look (a small gap below the top edge).
            let floating_item = MenuItem::with_id(app, "look-floating", "Floating look", true, None::<&str>)?;
            // A thin separator line between the look lines and the theme lines.
            let separator = PredefinedMenuItem::separator(app)?;
            // The line that switches to the default theme (plain black island).
            let theme_default_item = MenuItem::with_id(app, "theme-default", "Black theme", true, None::<&str>)?;
            // The line that switches to the glass theme (the desktop behind the island bent like a lens).
            let theme_glass_item = MenuItem::with_id(app, "theme-glass", "Glass theme", true, None::<&str>)?;
            // The line that switches to the frost theme (black top, blurred glass bottom).
            let theme_frost_item = MenuItem::with_id(app, "theme-frost", "Frost theme", true, None::<&str>)?;
            // A second separator line between the theme lines and Quit.
            let separator_two = PredefinedMenuItem::separator(app)?;
            // The line that closes the whole app.
            let quit_item = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
            // Put the lines together into one menu, in the order they should appear.
            let menu = Menu::with_items(app, &[&settings_item, &widgets_item, &edit_item, &layouts_menu, &attached_item, &floating_item, &separator, &theme_default_item, &theme_glass_item, &theme_frost_item, &separator_two, &quit_item])?;
            // Build the tray icon (the little icon next to the Windows clock).
            TrayIconBuilder::new()
                // Use the same icon as the window (from the icons folder in tauri.conf.json).
                .icon(app.default_window_icon().expect("no app icon found").clone())
                // The text shown when the mouse rests on the icon.
                .tooltip("Islet")
                // Show our menu when the icon is clicked.
                .menu(&menu)
                // Run this code whenever a menu line is clicked. "event.id" tells which line it was.
                .on_menu_event(move |app, event| match event.id.as_ref() {
                    // "Settings": open (or bring forward) the settings window.
                    "settings" => open_settings(app),
                    // "Desktop widgets": open the gallery.
                    "widgets" => { let app = app.clone(); tauri::async_runtime::spawn(async move { let _ = deskwidgets::desktop_widget(app, "gallery".into(), true).await; }); }
                    // "Attached look": send the message "look-changed" with the word "attached" to the pages. The island page will listen to it in a later step.
                    "edit-widgets" => { let _ = app.emit("desk-edit", edit_tick.is_checked().unwrap_or(false)); }
                    // (look lines)
                    id if id.starts_with("layout-") => { let _ = app.emit("desk-layout", id); }
                    "look-attached" => { let _ = app.emit("look-changed", "attached"); }
                    // "Floating look": same message with the word "floating".
                    "look-floating" => { let _ = app.emit("look-changed", "floating"); }
                    // The three theme lines: send the message "theme-changed" with the theme's word (default, glass or frost). The island page saves it as the "theme" setting.
                    "theme-default" => { let _ = app.emit("theme-changed", "default"); }
                    "theme-glass" => { let _ = app.emit("theme-changed", "glass"); }
                    "theme-frost" => { let _ = app.emit("theme-changed", "frost"); }
                    // "Quit": close the whole app.
                    "quit" => { taskbar::give_back(app.get_webview_window("desk-taskbar").as_ref()); app.exit(0) } // the Windows taskbar comes back first
                    // Any other id: do nothing.
                    _ => {}
                })
                // Create the tray icon for real. "?" stops the setup with an error if it fails.
                .build(app)?;

            // Tell Tauri the setup went fine.
            Ok(())
        })
        // Run it. "generate_context" reads tauri.conf.json (window size, transparent, always on top...) and hands it to Tauri.
        .run(tauri::generate_context!())
        // If the app cannot start, stop and print this message so we can see why.
        .expect("could not start the Islet window");
}
