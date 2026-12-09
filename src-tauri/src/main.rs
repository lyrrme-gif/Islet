// In the finished (release) program, do not open a black console window next to our island. While developing (debug) the console stays, so we can read messages.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

// Every Rust program starts at the function called "main".
fn main() {
    // Make a new Tauri app with the default settings.
    tauri::Builder::default()
        // Run it. "generate_context" reads tauri.conf.json (window size, transparent, always on top...) and hands it to Tauri.
        .run(tauri::generate_context!())
        // If the app cannot start, stop and print this message so we can see why.
        .expect("could not start the Lyrrs Notch window");
}
