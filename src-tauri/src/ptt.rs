// ptt.rs: PUSH TO TALK (task 103, step E4b). The user HOLDS the RIGHT CTRL key to talk to Islet. This file only watches that one key and tells the page when it goes down and when it comes up (event "ptt-state" with { down: true / false }). The page (src/voice.ts) does the recording.
// It asks Windows "is Right Ctrl held right now?" about 40 times a second. It never reads any other key, never keeps anything and never sends anything anywhere. When the setting is off, it sleeps and does not even ask.

// A true / false flag that several threads can share safely.
use std::sync::atomic::{AtomicBool, Ordering};
// Lengths of time (the pause between two looks).
use std::time::Duration;
// AppHandle points at the running app; Emitter sends events to the page.
use tauri::{AppHandle, Emitter};
// GetAsyncKeyState = "is this key held down right now?"; VK_RCONTROL = the code of the RIGHT Ctrl key (the left one is a different key and is ignored).
use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_RCONTROL};

// True while push to talk is switched on (Settings > Engine > Voice). The page tells us through ptt_set_enabled.
static ENABLED: AtomicBool = AtomicBool::new(false);

// Is Right Ctrl held down at this very moment? (The top bit of the answer is set while the key is down.)
fn right_ctrl_down() -> bool {
    // Ask Windows. "unsafe" is needed because this is a call into Windows itself; it only reads the key state.
    let state = unsafe { GetAsyncKeyState(VK_RCONTROL.0 as i32) };
    // Bit 15 (0x8000) = down. The cast to u16 makes the test simple.
    (state as u16) & 0x8000 != 0
}

// Start the watcher on its own thread. Called once from main.rs.
pub fn start(app: AppHandle) {
    // A background thread, so the window never waits for it.
    std::thread::spawn(move || {
        // What we told the page last (so we only speak when something changes).
        let mut last = false;
        // Forever.
        loop {
            // Switched off: sleep longer, and make sure the page is not left thinking the key is down.
            if !ENABLED.load(Ordering::SeqCst) {
                // The key was "down" when the feature was switched off: say it came up.
                if last {
                    last = false;
                    let _ = app.emit("ptt-state", serde_json::json!({ "down": false }));
                }
                // Check the switch again in a moment.
                std::thread::sleep(Duration::from_millis(300));
                continue;
            }
            // Look at the key.
            let down = right_ctrl_down();
            // Only a change is news.
            if down != last {
                last = down;
                let _ = app.emit("ptt-state", serde_json::json!({ "down": down }));
            }
            // About 40 looks a second: quick enough to feel instant, light enough to cost nothing.
            std::thread::sleep(Duration::from_millis(25));
        }
    });
}

// The page switches push to talk on or off (the setting "voiceMode").
#[tauri::command]
pub fn ptt_set_enabled(on: bool) {
    // Store the switch; the watcher thread reads it.
    ENABLED.store(on, Ordering::SeqCst);
}