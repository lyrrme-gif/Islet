// In the finished (release) program, do not open a black console window next to our island. While developing (debug) the console stays, so we can read messages.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

// "Manager" lets us ask the app for its windows by name. "PhysicalPosition" is a point in real screen dots. "State" hands a command the shared box we keep for it.
use tauri::{Manager, PhysicalPosition, State};
// "Mutex" is a lock: only one part of the program (the page's command OR the cursor thread) may touch the shared box at a time, so they never read half-written numbers.
use std::sync::Mutex;
// "Duration" is a length of time, we need it to wait between two cursor checks.
use std::time::Duration;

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

// A "command" is a Rust function the page can call by name. The page calls this one every time the island moves or changes size.
#[tauri::command]
fn set_island_rect(rect: State<'_, IslandRect>, x: f64, y: f64, width: f64, height: f64) {
    // Lock the box (wait if the cursor thread is reading it right now), and replace the old rectangle with the new one.
    *rect.0.lock().unwrap() = Rect { x, y, width, height };
}

// Every Rust program starts at the function called "main".
fn main() {
    // Make a new Tauri app with the default settings.
    tauri::Builder::default()
        // Create the shared box BEFORE anything runs. It starts with an empty rectangle (0 x 0), so until the page reports the island, every click passes through.
        .manage(IslandRect(Mutex::new(Rect { x: 0.0, y: 0.0, width: 0.0, height: 0.0 })))
        // Tell Tauri which commands the page is allowed to call.
        .invoke_handler(tauri::generate_handler![set_island_rect])
        // "setup" runs ONE time, right when the app starts and the window exists.
        .setup(|app| {
            // Find our window (the one called "main" in tauri.conf.json).
            let window = app.get_webview_window("main").expect("window main not found");
            // Find the screen the window is on. "if let" means: only do the next lines if a screen was found.
            if let Some(monitor) = window.current_monitor()? {
                // How many screen dots wide the whole screen is (physical = real dots, no scaling).
                let screen_width = monitor.size().width as i32;
                // The screen's own top-left corner (matters on a second screen, whose start is not 0).
                let screen_left = monitor.position().x;
                // The top edge of the screen.
                let screen_top = monitor.position().y;
                // How many screen dots wide our window is.
                let window_width = window.outer_size()?.width as i32;
                // Left edge = screen start + half of the free space, so the window sits in the middle. Top = the very top of the screen.
                let x = screen_left + (screen_width - window_width) / 2;
                // Move the window there.
                window.set_position(PhysicalPosition::new(x, screen_top))?;
            }

            // CLICK-THROUGH: a copy of the app's handle, so the thread below can reach the shared rectangle.
            let handle = app.handle().clone();
            // A second copy of the window for the thread (a window can be copied cheaply, it is only a pointer to the real one).
            let click_window = window.clone();
            // Start a background thread: a second worker that runs next to the window, so waiting in it never freezes the island.
            std::thread::spawn(move || {
                // The last answer we gave the window ("ignore clicks" or "take clicks"). None = we have not told it anything yet.
                let mut ignoring: Option<bool> = None;
                // Repeat forever, as long as the app lives.
                loop {
                    // Wait a little (about 60 checks per second) so we do not burn the processor.
                    std::thread::sleep(Duration::from_millis(16));
                    // Take a copy of the newest island rectangle out of the lock.
                    let rect = *handle.state::<IslandRect>().0.lock().unwrap();
                    // Ask where the mouse cursor is on the whole screen (real dots). If we cannot find out, skip this round.
                    let Ok(cursor) = click_window.cursor_position() else { continue };
                    // Ask where the page area starts on the screen (real dots). If we cannot find out, skip this round.
                    let Ok(origin) = click_window.inner_position() else { continue };
                    // Ask how much Windows scales the screen (1.0 = 100 percent, 1.5 = 150 percent). The page counts in CSS pixels, the cursor in real dots, so we must convert. If it fails, use 1.0.
                    let scale = click_window.scale_factor().unwrap_or(1.0);
                    // The cursor position inside the page, in CSS pixels: (screen dot - where the page starts) / scale.
                    let cursor_x = (cursor.x - origin.x as f64) / scale;
                    // Same for the vertical position.
                    let cursor_y = (cursor.y - origin.y as f64) / scale;
                    // Is the cursor inside the island rectangle? All four sides must agree.
                    let inside = cursor_x >= rect.x && cursor_x <= rect.x + rect.width && cursor_y >= rect.y && cursor_y <= rect.y + rect.height;
                    // We want clicks to pass through when the cursor is NOT on the island.
                    let want_ignore = !inside;
                    // Only talk to the window when the answer changed (so we do not repeat the same order 60 times a second).
                    if ignoring != Some(want_ignore) {
                        // Tell the window: true = clicks fall through to the apps below, false = the window takes clicks again.
                        if click_window.set_ignore_cursor_events(want_ignore).is_ok() {
                            // Remember what we told it.
                            ignoring = Some(want_ignore);
                        }
                    }
                }
            });

            // Tell Tauri the setup went fine.
            Ok(())
        })
        // Run it. "generate_context" reads tauri.conf.json (window size, transparent, always on top...) and hands it to Tauri.
        .run(tauri::generate_context!())
        // If the app cannot start, stop and print this message so we can see why.
        .expect("could not start the Lyrrs Notch window");
}
