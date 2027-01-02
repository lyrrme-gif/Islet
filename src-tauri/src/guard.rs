// guard.rs: THE GATE. Before Islet presses anything in another app, it asks here: is this harmless, or must the user say yes on the island first?
// The idea comes from Opensky (MIT), written new in Rust. Rule: when in doubt, ask. No answer means NO.

use std::sync::atomic::{AtomicIsize, AtomicU64, Ordering}; // a counter every thread can use
use std::sync::mpsc::{channel, RecvTimeoutError, Sender}; // carries the answer from the click to the waiting engine
use std::sync::Mutex; // one thread at a time
use std::time::{Duration, Instant}; // how long we wait
use tauri::{AppHandle, Emitter}; // to tell the page
use windows::Win32::Foundation::HWND; // a window's handle
use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId, SetForegroundWindow}; // which window has the keyboard

// How careful to be with a button.
#[allow(dead_code)] // used from the next step on, when Islet can press buttons
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Risk {
    Safe,      // press at once
    Ask,       // unknown: the user must allow it
    ClickOnly, // pays, deletes, sends or runs something: only a mouse click may allow it, never the voice
}

// Harmless names: the WHOLE name must be one of these.
const SAFE: [&str; 5] = ["play", "pause", "back", "forward", "search"];
// One of these words anywhere in the name makes it click-only (English and French).
const DANGER: [&str; 34] = ["pay", "buy", "purchase", "order", "checkout", "subscribe", "donate", "transfer", "delete", "remove", "erase", "format", "reset", "uninstall", "install", "discard", "send", "publish", "post", "submit", "run", "execute", "confirm", "payer", "acheter", "commander", "supprimer", "effacer", "envoyer", "publier", "confirmer", "installer", "désinstaller", "exécuter"];

// Sort a button by its name.
#[allow(dead_code)] // used from the next step on
pub fn risk(name: &str) -> Risk {
    let lower = name.trim().to_lowercase(); // capitals do not matter
    if lower.split(|c: char| !c.is_alphanumeric()).any(|word| DANGER.contains(&word)) {
        Risk::ClickOnly // a dangerous word
    } else if SAFE.contains(&lower.as_str()) {
        Risk::Safe // exactly a harmless name
    } else {
        Risk::Ask // everything else
    }
}

// The question waiting right now: its number and where the answer goes.
static WAITING: Mutex<Option<(u64, Sender<bool>)>> = Mutex::new(None);
// Numbers the questions, so an old click cannot answer a new question.
static NEXT_ID: AtomicU64 = AtomicU64::new(1);
// Nobody answered for this long = no.
const WAIT: Duration = Duration::from_secs(30);

// Lock the waiting question, even if a thread once crashed while holding it.
fn waiting() -> std::sync::MutexGuard<'static, Option<(u64, Sender<bool>)>> {
    WAITING.lock().unwrap_or_else(|e| e.into_inner())
}

// Show the question on the island and wait. True only when the user clicked Allow. Call it from the engine's thread, never from the window thread.
#[allow(dead_code)] // used from the next step on
pub fn ask(app: &AppHandle, words: &str, danger: bool) -> bool {
    let id = NEXT_ID.fetch_add(1, Ordering::SeqCst); // this question's number
    let (send, receive) = channel(); // the answer's road
    *waiting() = Some((id, send)); // an older question is dropped, which counts as no
    let before = unsafe { GetForegroundWindow() }; // the app that has the keyboard now
    let _ = app.emit("guard-ask", serde_json::json!({ "id": id, "text": words, "danger": danger })); // show the card
    let end = Instant::now() + WAIT; // give up then
    let allowed = loop {
        match receive.recv_timeout(Duration::from_millis(200)) {
            Ok(answer) => break answer, // a click
            Err(RecvTimeoutError::Timeout) if Instant::now() < end && !crate::engine::stopped() => {} // keep waiting
            Err(_) => break false, // too late, stopped, or replaced
        }
    };
    let _ = app.emit("guard-end", serde_json::json!({ "id": id })); // take the card away
    // A click on the card gave Islet the keyboard: give it back, or the safety check sees another window in front and refuses.
    if unsafe { GetForegroundWindow() } != before {
        let _ = unsafe { SetForegroundWindow(before) };
        std::thread::sleep(Duration::from_millis(250)); // let the app take it and redraw
    }
    allowed
}

// Page -> Rust: the user clicked Allow or Stop. Only the island's own window may answer.
#[tauri::command]
pub fn guard_answer(window: tauri::Window, id: u64, allow: bool) {
    if window.label() != "main" { return; } // another window: ignored
    let mut slot = waiting();
    if slot.as_ref().map(|(waiting_id, _)| *waiting_id) == Some(id) { // the question still waiting
        if let Some((_, send)) = slot.take() { let _ = send.send(allow); } // hand over the answer, once
    }
}

// The last window in front that was not one of Islet's (for the Chat tab: typing there takes the keyboard away from it).
static LAST_APP: AtomicIsize = AtomicIsize::new(0);

// The last app in front that was not Islet, if one was seen.
pub fn last_app() -> Option<HWND> {
    let window = LAST_APP.load(Ordering::SeqCst);
    (window != 0).then(|| HWND(window as _))
}

// main.rs calls this once: look a few times a second which other app is in front.
pub fn watch_front() {
    std::thread::spawn(|| loop {
        let window = unsafe { GetForegroundWindow() }; // in front now
        let mut owner = 0u32;
        unsafe { GetWindowThreadProcessId(window, Some(&mut owner)) }; // whose it is
        // The taskbar and the tray's overflow are only passed through: never "your last app".
        if crate::skycontrols::in_front().is_some() && owner != std::process::id() {
            LAST_APP.store(window.0 as isize, Ordering::SeqCst); // remember it
        }
        std::thread::sleep(Duration::from_millis(300));
    });
}

// Page -> Rust: give that app the keyboard back.
#[tauri::command]
pub fn focus_last_app() {
    let window = LAST_APP.load(Ordering::SeqCst);
    if window != 0 {
        let _ = unsafe { SetForegroundWindow(HWND(window as _)) };
    }
}

// Checks run by "cargo test guard".
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sorts_buttons() {
        assert_eq!(risk("Play"), Risk::Safe); // harmless
        assert_eq!(risk("Play and pay"), Risk::ClickOnly); // one bad word wins
        assert_eq!(risk("Delete all"), Risk::ClickOnly);
        assert_eq!(risk("Envoyer"), Risk::ClickOnly); // French
        assert_eq!(risk("Next"), Risk::Ask); // unknown: ask
        assert_eq!(risk("Display"), Risk::Ask); // "play" inside a word is not Play
    }
}
