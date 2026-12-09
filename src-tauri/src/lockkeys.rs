// lockkeys.rs: tells the page when Caps Lock, Num Lock or Scroll Lock is pressed, and whether its light is now on or off. It is EVENT DRIVEN: Windows tells us about every key press through a "keyboard hook", and we react only to these three keys. Every other key is ignored on the spot: we never keep it, never log it, never send it anywhere. Windows only.

// "AtomicBool" is a true / false value that several threads can read and write safely without a lock. "Ordering" says how strictly they must agree on the order (SeqCst = the strictest, simplest).
use std::sync::atomic::{AtomicBool, Ordering};
// "OnceLock" is a box that is filled ONE time and can then be read from anywhere (the hook function below cannot receive our app pointer as an argument, so it reads it from here).
use std::sync::OnceLock;
// "Duration" is a length of time, we need it to wait a moment before reading the lock state.
use std::time::Duration;
// "AppHandle" is a pointer to the running app, "Emitter" lets us send a message (an "event") to the pages.
use tauri::{AppHandle, Emitter};
// The basic Windows types the hook function uses: "HINSTANCE" (which program), "LPARAM" and "WPARAM" (the two extra values every Windows message carries), "LRESULT" (the answer a hook gives back).
use windows::Win32::Foundation::{HINSTANCE, LPARAM, LRESULT, WPARAM};
// GetModuleHandleW: asks Windows "which program am I?". The hook needs this.
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
// GetKeyState: asks "is this lock key switched on?". The key codes of the three lock keys. VIRTUAL_KEY is the type of a key code.
use windows::Win32::UI::Input::KeyboardAndMouse::{GetKeyState, VIRTUAL_KEY, VK_CAPITAL, VK_NUMLOCK, VK_SCROLL};
// The keyboard hook pieces: SetWindowsHookExW (install the hook), CallNextHookEx (pass the key on to the next listener), GetMessageW + MSG (the waiting loop a hook thread needs), KBDLLHOOKSTRUCT (what Windows tells us about a key), and the names of the key messages.
use windows::Win32::UI::WindowsAndMessaging::{CallNextHookEx, GetMessageW, SetWindowsHookExW, KBDLLHOOKSTRUCT, MSG, WH_KEYBOARD_LL, WM_KEYDOWN, WM_KEYUP, WM_SYSKEYDOWN, WM_SYSKEYUP};

// The three keys we care about: the name we send to the page, and the key code. The position in this list is the "index" used below.
const KEYS: [(&str, VIRTUAL_KEY); 3] = [("caps", VK_CAPITAL), ("num", VK_NUMLOCK), ("scroll", VK_SCROLL)];

// One true / false per key: is the key physically held down right now? While you hold a key, Windows repeats "key down" many times; we want only the first one.
static HELD: [AtomicBool; 3] = [AtomicBool::new(false), AtomicBool::new(false), AtomicBool::new(false)];

// The app pointer, filled once in start(). The hook function reads it to send messages to the page.
static APP: OnceLock<AppHandle> = OnceLock::new();

// What we send to the page when a lock key is pressed. "Serialize" lets Tauri turn it into JSON for the page.
#[derive(Clone, serde::Serialize)]
struct LockKeyChanged {
    // Which key: "caps", "num" or "scroll".
    key: &'static str,
    // true = the light is on now, false = it is off now.
    on: bool,
    // When it happened, in milliseconds since 1970. The page drops events that are too old.
    at: u64,
}

// Tell the page about one key press (index = position of the key in KEYS). It runs on its own tiny thread, so the keyboard hook can return at once (a slow hook would make typing feel laggy for the whole PC).
fn announce(index: usize) {
    // A tiny background thread: a second worker that waits a moment and then reports.
    std::thread::spawn(move || {
        // Wait 30 ms. When the hook sees the key press, Windows has not switched the lock yet; a moment later it has.
        std::thread::sleep(Duration::from_millis(30));
        // The name and the key code of this key.
        let (name, code) = KEYS[index];
        // Ask Windows for the key's state. The lowest bit says whether the lock is switched on (1) or off (0).
        let on = unsafe { GetKeyState(i32::from(code.0)) } & 1 != 0;
        // The current time in milliseconds since 1970 (0 if the clock is somehow before 1970).
        let at = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|time| time.as_millis() as u64).unwrap_or(0);
        // If the app pointer exists (it always does after start), send the message "lockkey-changed" to the pages.
        if let Some(handle) = APP.get() {
            // "let _ =" means: we do not care if sending fails.
            let _ = handle.emit("lockkey-changed", LockKeyChanged { key: name, on, at });
        }
    });
}

// The hook function. Windows calls it for EVERY key press on the whole PC, before the key reaches the program you are typing in. It must be very quick and must always pass the key on.
unsafe extern "system" fn hook(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    // A "code" below 0 means: Windows asks us not to touch this one. Otherwise it is a real key message.
    if code >= 0 {
        // Windows hands us a pointer to the key's details; read it.
        let info = &*(lparam.0 as *const KBDLLHOOKSTRUCT);
        // Which of our three keys is it? Find its position in KEYS. Any other key gives None and is ignored right here.
        let found = KEYS.iter().position(|(_, key)| u32::from(key.0) == info.vkCode);
        // Only continue for one of our three keys.
        if let Some(index) = found {
            // The kind of key message: pressed down, or let go (the "SYS" versions are the same, sent while Alt is held).
            let message = wparam.0 as u32;
            // The key goes down.
            if message == WM_KEYDOWN || message == WM_SYSKEYDOWN {
                // Mark it as held. "swap" gives back the old value: if it was NOT held before, this is the first press (not a repeat), so report it.
                if !HELD[index].swap(true, Ordering::SeqCst) {
                    // Tell the page (on its own thread, so we return quickly).
                    announce(index);
                }
            // The key comes back up.
            } else if message == WM_KEYUP || message == WM_SYSKEYUP {
                // Mark it as not held, so the next press counts again.
                HELD[index].store(false, Ordering::SeqCst);
            }
        }
    }
    // Always pass the key on to the next listener. We never swallow a key, so typing works exactly as before.
    CallNextHookEx(None, code, wparam, lparam)
}

// Install the hook and wait forever. It only returns (with an error) if Windows refuses the hook.
fn run() -> windows::core::Result<()> {
    // Everything here talks to Windows, which Rust cannot check, so it is "unsafe".
    unsafe {
        // Ask Windows which program we are (None = this program).
        let module = GetModuleHandleW(None)?;
        // Install the keyboard hook: "WH_KEYBOARD_LL" = hear every key on the whole PC, our function "hook" is what Windows calls, 0 = for all threads. The variable starts with "_" because we only keep the hook alive and never use it.
        let _hook = SetWindowsHookExW(WH_KEYBOARD_LL, Some(hook), Some(HINSTANCE(module.0)), 0)?;
        // A box to receive the messages Windows sends this thread.
        let mut message = MSG::default();
        // Wait here forever. A keyboard hook only works while its thread waits for messages like this (Windows runs our function inside this wait). The loop ends only if Windows says the program is closing.
        while GetMessageW(&mut message, None, 0, 0).as_bool() {}
    }
    // Reached only when the program closes.
    Ok(())
}

// Start watching the lock keys. main.rs calls this once at start. It runs on its own thread, so the island never waits for it.
pub fn start(handle: AppHandle) {
    // Store the app pointer where the hook function can find it. If it is already set (start called twice), keep the first one.
    let _ = APP.set(handle);
    // A background thread: a second worker that runs next to the window.
    std::thread::spawn(|| {
        // Install the hook and wait. If Windows refuses, write the reason in the console and give up: the island just never shows a lock key pop-up.
        if let Err(error) = run() {
            // The message appears in the console while developing.
            eprintln!("lock key watch stopped: {error}");
        }
    });
}
