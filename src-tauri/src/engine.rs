// engine.rs: THE CONVERSATION (task 103, step E3).
// This is the part the page talks to. The page says "ask this" (engine_ask); Rust keeps the conversation history, asks the chosen provider on its OWN THREAD (so the island never freezes) and PUSHES the answer to the page as events, word by word:
//   engine-token  { turn, text }                 a new piece of the answer
//   engine-done   { turn, text, cancelled }      the answer is complete (cancelled = the user pressed stop)
//   engine-error  { turn, message }              something went wrong (no key, no internet, a provider error ...)
// "turn" is a number that counts the questions, so the page can tell answers apart. No polling: Lyra asked the engine for news every 150-350 ms; here the news comes by itself.
// Only one question runs at a time. The history lives only in memory (it is gone when the app closes, on purpose: nothing about your talks is written to disk).

// Build small JSON values for the events.
use serde_json::json;
// Flags and counters that several threads can read and change safely.
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
// A lock around the history.
use std::sync::Mutex;
// AppHandle points at the running app; Emitter sends events to the page.
use tauri::{AppHandle, Emitter};
// Our message type and the streamed call.
use crate::engineapi::Message;
use crate::enginestream::stream_complete;

// The standing rules the model always gets first. Short on purpose: small answers fit the small island.
const SYSTEM_PROMPT: &str = "You are the assistant that lives in a small island (a notch) at the top of the user's Windows screen. Answer in the language the user writes in. Keep answers short: one or two sentences, unless the user asks for more. Plain text only, no markdown.";
// How many messages of history we keep (older ones are dropped so the questions stay cheap and fast).
const MAX_HISTORY: usize = 24;
// The longest question we accept (characters). Stops a runaway paste.
const MAX_QUESTION: usize = 4000;

// The conversation so far (without the standing rules, which are added to every request).
static HISTORY: Mutex<Vec<Message>> = Mutex::new(Vec::new());
// True while a question is being answered (only one at a time).
static BUSY: AtomicBool = AtomicBool::new(false);
// Set by "stop": the running answer ends as soon as it sees it.
static CANCEL: AtomicBool = AtomicBool::new(false);
// Counts the questions (1, 2, 3 ...), so events can say which question they belong to.
static TURN: AtomicU64 = AtomicU64::new(0);

// Takes the history lock even if a thread once crashed while holding it (the data inside is still fine).
fn history() -> std::sync::MutexGuard<'static, Vec<Message>> {
    // "into_inner" = keep going with the data instead of passing the crash on.
    HISTORY.lock().unwrap_or_else(|e| e.into_inner())
}

// Drop the oldest messages when there are too many, and make sure the history starts with something the user said (a tool result with no call before it would be refused by the providers).
fn trim_history(list: &mut Vec<Message>) {
    // Small enough already.
    if list.len() <= MAX_HISTORY {
        return;
    }
    // Remove the oldest ones.
    let excess = list.len() - MAX_HISTORY;
    list.drain(0..excess);
    // Then also remove anything at the front that is not a user message.
    while let Some(first) = list.first() {
        if matches!(first, Message::User(_)) {
            break;
        }
        list.remove(0);
    }
}

// Clears the "busy" flag when a question ends, however it ends (even if the thread crashes).
struct BusyGuard;
impl Drop for BusyGuard {
    // Runs when the guard goes out of scope.
    fn drop(&mut self) {
        // The next question may start.
        BUSY.store(false, Ordering::SeqCst);
    }
}

// The page asks a question. Returns the turn number at once; the answer comes later as events.
#[tauri::command]
pub fn engine_ask(app: AppHandle, text: String, provider: String, model: String) -> Result<u64, String> {
    // Clean the question and refuse nonsense.
    let text = text.trim().to_string();
    if text.is_empty() {
        return Err("Nothing to ask.".to_string());
    }
    if text.chars().count() > MAX_QUESTION {
        return Err("That question is too long.".to_string());
    }
    // Only one question at a time ("swap" sets it to true and tells us what it was before).
    if BUSY.swap(true, Ordering::SeqCst) {
        return Err("Still answering the last question.".to_string());
    }
    // A fresh question: nobody pressed stop yet.
    CANCEL.store(false, Ordering::SeqCst);
    // The number of this question.
    let turn = TURN.fetch_add(1, Ordering::SeqCst) + 1;
    // Put the question into the history.
    {
        let mut list = history();
        list.push(Message::User(text));
        trim_history(&mut list);
    }
    // Answer on a thread of its own.
    std::thread::spawn(move || {
        // Frees the "busy" flag at the end, whatever happens.
        let _guard = BusyGuard;
        // Do the work.
        run_turn(&app, turn, &provider, &model);
    });
    // The page can already show "thinking" for this turn number.
    Ok(turn)
}

// Answer the last question: stream the reply, push the pieces, remember the answer.
fn run_turn(app: &AppHandle, turn: u64, provider: &str, model: &str) {
    // The request = the standing rules + the whole history.
    let mut messages = vec![Message::System(SYSTEM_PROMPT.to_string())];
    messages.extend(history().iter().cloned());
    // Every new piece of text goes to the page at once.
    let mut on_text = |piece: &str| {
        let _ = app.emit("engine-token", json!({ "turn": turn, "text": piece }));
    };
    // Ask and read the answer as it comes.
    match stream_complete(provider, model, &messages, &[], &CANCEL, &mut on_text) {
        // It worked (or the user stopped it and we have the part that came).
        Ok(reply) => {
            // Did the user press stop?
            let cancelled = CANCEL.load(Ordering::SeqCst);
            // Remember the answer so the next question has context. An empty answer is not remembered, and the question that got it is taken back out.
            {
                let mut list = history();
                if reply.text.is_empty() {
                    list.pop();
                } else {
                    list.push(Message::Assistant { text: reply.text.clone(), calls: Vec::new() });
                }
            }
            // Tell the page it is complete.
            let _ = app.emit("engine-done", json!({ "turn": turn, "text": reply.text, "cancelled": cancelled }));
        }
        // It failed: take the question back out of the history (so the next try is clean) and tell the page.
        Err(message) => {
            history().pop();
            let _ = app.emit("engine-error", json!({ "turn": turn, "message": message }));
        }
    }
}

// The page presses stop: the running answer ends as soon as it sees the flag.
#[tauri::command]
pub fn engine_cancel() {
    // Raise the flag.
    CANCEL.store(true, Ordering::SeqCst);
}

// The page starts a fresh conversation: forget the history.
#[tauri::command]
pub fn engine_reset() {
    // Empty the list.
    history().clear();
}

#[cfg(test)]
mod tests {
    // Use everything above.
    use super::*;

    // Too much history is cut at the front, and what is left starts with a user message.
    #[test]
    fn trims_to_a_user_message() {
        // A long history of alternating user / assistant messages.
        let mut list: Vec<Message> = Vec::new();
        for i in 0..40 {
            list.push(Message::User(format!("q{i}")));
            list.push(Message::Assistant { text: format!("a{i}"), calls: Vec::new() });
        }
        // Trim it.
        trim_history(&mut list);
        // Not longer than the limit, and it starts with a user message.
        assert!(list.len() <= MAX_HISTORY);
        assert!(matches!(list.first(), Some(Message::User(_))));
        // The newest message is still there.
        assert!(matches!(list.last(), Some(Message::Assistant { text, .. }) if text == "a39"));
    }

    // A short history is left alone.
    #[test]
    fn short_history_stays() {
        let mut list = vec![Message::User("hi".to_string())];
        trim_history(&mut list);
        assert_eq!(list.len(), 1);
    }
}
