// In the finished (release) program, do not open a black console window next to our island. While developing (debug) the console stays, so we can read messages.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

// "Manager" lets us ask the app for its windows by name. We need it to find the "main" window below.
use tauri::{Manager, PhysicalPosition};

// Every Rust program starts at the function called "main".
fn main() {
    // Make a new Tauri app with the default settings.
    tauri::Builder::default()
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
            // Tell Tauri the setup went fine.
            Ok(())
        })
        // Run it. "generate_context" reads tauri.conf.json (window size, transparent, always on top...) and hands it to Tauri.
        .run(tauri::generate_context!())
        // If the app cannot start, stop and print this message so we can see why.
        .expect("could not start the Lyrrs Notch window");
}
