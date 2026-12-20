// engine.rs: THE CONVERSATION (task 103, steps E3, E5, E6, E7).
// This is the part the page talks to. The page says "ask this" (engine_ask); Rust keeps the conversation history, asks the chosen provider on its OWN THREAD (so the island never freezes) and PUSHES what happens to the page as events:
//   engine-token     { turn, text }                 a new piece of the answer
//   engine-tool      { turn, name, ok, text }       a tool ran (volume changed, music paused ...)
//   engine-approval  { turn, question }             a tool needs a spoken yes ("Turn Wi-Fi off?")
//   engine-always    { tool }                       the user said "always": the page saves it in the settings
//   engine-done      { turn, text, cancelled }      the turn is finished (text may be empty: the action was the answer)
//   engine-error     { turn, message }              something went wrong (no key, no internet, a provider error ...)
// "turn" is a number that counts the questions, so the page can tell answers apart. No polling.
// A turn is a small LOOP (the same safety limits as Lyra: 4 rounds, 12 tool calls): the model answers with text and / or tool calls; we run the tools and give the results back; it answers again, until it only talks.
// Plain commands ("pause", "volume 40") never reach the model: the fast path (fastpath.rs) runs them at once.
// Only one question runs at a time. The history lives only in memory (it is gone when the app closes, on purpose: nothing about your talks is written to disk).

// Build small JSON values for the events.
use serde_json::json;
// Flags and counters that several threads can read and change safely.
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
// A lock around shared data, and a one-way pipe between two threads (the spoken yes / no travels through it).
use std::sync::{mpsc, Mutex};
// Lengths of time.
use std::time::Duration;
// AppHandle points at the running app; Emitter sends events to the page.
use tauri::{AppHandle, Emitter};
// Our message types and the streamed call.
use crate::engineapi::{Message, ToolCall};
use crate::enginestream::stream_complete;
// The tools, and the fast path.
use crate::enginetools::{self, Outcome, Permission};
use crate::fastpath;

// The standing rules the model always gets first (the current time is added to the end of it every round). Short on purpose: the answers are shown as subtitles.
const SYSTEM_PROMPT: &str = "You are Islet, a voice assistant that lives in a small island (a notch) at the top of the user's Windows screen. The user talks to you by voice: what you receive is a speech-to-text transcript and may contain small mistakes, so read it generously. When the user wants something done, call the matching tool and then say NOTHING about it: the user already sees or hears the result. Reply with text only when the user asked a question, or when a tool failed and they need to know why. Any text you write is shown as a subtitle at the bottom of the screen, so keep it to one short sentence, in the language the user speaks, plain text, no markdown, no lists. If you cannot do something with your tools, say so in one short sentence.";
// How many messages of history we keep (older ones are dropped so the questions stay cheap and fast).
const MAX_HISTORY: usize = 24;
// The longest question we accept (characters). Stops a runaway paste.
const MAX_QUESTION: usize = 4000;
// The loop limits of one turn: rounds with the model and tool calls in total.
const MAX_ROUNDS: usize = 4;
const MAX_CALLS: usize = 12;
// How long we wait for a spoken yes / no (seconds). No answer = no.
const APPROVAL_SECONDS: u64 = 25;

// The conversation so far (without the standing rules, which are added to every request).
static HISTORY: Mutex<Vec<Message>> = Mutex::new(Vec::new());
// True while a question is being answered (only one at a time).
static BUSY: AtomicBool = AtomicBool::new(false);
// Set by "stop": the running answer ends as soon as it sees it.
static CANCEL: AtomicBool = AtomicBool::new(false);
// Counts the questions (1, 2, 3 ...), so events can say which question they belong to.
static TURN: AtomicU64 = AtomicU64::new(0);

// What the user said to a "may I?" question.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Decision {
    // Yes, this once.
    Allow,
    // No.
    Deny,
    // Yes, and never ask again for this tool.
    Always,
}

// A question that waits for a spoken answer: where to send the answer, which turn asked and the question itself (to show it again if the answer was not understood).
struct Pending {
    // The pipe to the engine thread that is waiting.
    tx: mpsc::Sender<Decision>,
    // The turn that asked.
    turn: u64,
    // The question text.
    question: String,
}
// The one question that may be waiting (None = nobody is waiting).
static PENDING: Mutex<Option<Pending>> = Mutex::new(None);

// Takes the history lock even if a thread once crashed while holding it (the data inside is still fine).
fn history() -> std::sync::MutexGuard<'static, Vec<Message>> {
    // "into_inner" = keep going with the data instead of passing the crash on.
    HISTORY.lock().unwrap_or_else(|e| e.into_inner())
}

// Same for the waiting question.
fn pending() -> std::sync::MutexGuard<'static, Option<Pending>> {
    PENDING.lock().unwrap_or_else(|e| e.into_inner())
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

// The name of the weekday for Windows' number (0 = Sunday).
const DAYS: [&str; 7] = ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"];

// The standing rules plus the local date and time, so "what time is it" can be answered.
fn system_prompt() -> String {
    // Windows' local clock.
    let t = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
    format!("{SYSTEM_PROMPT} Now: {} {:04}-{:02}-{:02} {:02}:{:02} (local time).", DAYS[(t.wDayOfWeek as usize) % 7], t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute)
}

// ---------------------------------------------------------------------------------------------
// The spoken yes / no
// ---------------------------------------------------------------------------------------------

// Read a spoken answer to "may I?". None = it was neither yes nor no (we ask again). English, French and a little Arabic.
fn parse_decision(text: &str) -> Option<Decision> {
    // Clean words.
    let words = fastpath::normalize(text);
    // The same words in one text, to find two-word phrases.
    let joined = words.join(" ");
    // Words that mean "every time".
    let always = ["always", "toujours", "دائما"];
    // Words that mean no.
    let no = ["no", "nope", "nah", "deny", "cancel", "stop", "never", "non", "pas", "annule", "annuler", "refuse", "لا"];
    // Words that mean yes.
    let yes = ["yes", "yeah", "yep", "yup", "ok", "okay", "sure", "allow", "confirm", "oui", "ouais", "accord", "نعم", "ايه", "اه"];
    // Does any word match a list?
    let any = |list: &[&str]| words.iter().any(|w| list.contains(&w.as_str()));
    // "always" wins (it also means yes), unless there is a no ("no, not always").
    if any(&no) {
        return Some(Decision::Deny);
    }
    if any(&always) {
        return Some(Decision::Always);
    }
    if any(&yes) || joined.contains("go ahead") || joined.contains("do it") || joined.contains("vas y") || joined.contains("fais le") {
        return Some(Decision::Allow);
    }
    None
}

// A spoken answer arrives while a question waits: hand it over. Gives back the waiting turn's number when the text was used (or the question was shown again), None when nobody is waiting.
fn answer_pending(app: &AppHandle, text: &str) -> Option<u64> {
    // Look at the waiting question.
    let guard = pending();
    let waiting = guard.as_ref()?;
    // Yes / no: send it through the pipe (the engine thread wakes up and goes on).
    if let Some(decision) = parse_decision(text) {
        let _ = waiting.tx.send(decision);
    } else {
        // Not understood: show the question again so the user knows it is still open.
        let _ = app.emit("engine-approval", json!({ "turn": waiting.turn, "question": waiting.question }));
    }
    Some(waiting.turn)
}

// Ask the user "may I?" out loud (as a subtitle) and wait for the spoken answer.
fn ask_approval(app: &AppHandle, turn: u64, call: &ToolCall) -> Option<Decision> {
    // The question, and the pipe for the answer.
    let question = enginetools::question(&call.name, &call.args);
    let (tx, rx) = mpsc::channel();
    // Now answers may arrive.
    *pending() = Some(Pending { tx, turn, question: question.clone() });
    // Tell the page to show it.
    let _ = app.emit("engine-approval", json!({ "turn": turn, "question": question }));
    // Wait for the answer (or the time limit).
    let answer = rx.recv_timeout(Duration::from_secs(APPROVAL_SECONDS)).ok();
    // Nobody waits any more.
    *pending() = None;
    answer
}

// ---------------------------------------------------------------------------------------------
// Asking
// ---------------------------------------------------------------------------------------------

// The page asks a question (the words the user said). "always_allow" = the tools the user allowed for good (names separated by |), "fast_path" = run plain commands without the model. Returns the turn number at once; what happens comes later as events.
#[tauri::command]
pub fn engine_ask(app: AppHandle, text: String, provider: String, model: String, always_allow: String, fast_path: bool) -> Result<u64, String> {
    // Clean the question and refuse nonsense.
    let text = text.trim().to_string();
    if text.is_empty() {
        return Err("Nothing to ask.".to_string());
    }
    if text.chars().count() > MAX_QUESTION {
        return Err("That question is too long.".to_string());
    }
    // A question is waiting for a yes / no: these words are the answer, not a new question.
    if let Some(turn) = answer_pending(&app, &text) {
        return Ok(turn);
    }
    // A plain command: do it now, no model.
    if fast_path {
        if let Some(fast) = fastpath::parse(&text) {
            return Ok(run_fast(app, fast));
        }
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
    // The tools the user allowed for good.
    let always: Vec<String> = always_allow.split('|').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect();
    // Answer on a thread of its own.
    std::thread::spawn(move || {
        // Frees the "busy" flag at the end, whatever happens.
        let _guard = BusyGuard;
        // Do the work.
        run_turn(&app, turn, &provider, &model, &always);
    });
    // The page can already show "thinking" for this turn number.
    Ok(turn)
}

// Run a fast command on a thread of its own (the Windows calls can wait a little). The action itself is the answer: on success the turn ends with no words; on failure the reason is shown.
fn run_fast(app: AppHandle, fast: fastpath::Fast) -> u64 {
    // Its own turn number.
    let turn = TURN.fetch_add(1, Ordering::SeqCst) + 1;
    std::thread::spawn(move || {
        // The tool and its arguments.
        let (name, args) = fastpath::to_call(&fast);
        let outcome = enginetools::run(name, &args);
        // Tell the page what happened.
        if outcome.ok {
            let _ = app.emit("engine-done", json!({ "turn": turn, "text": "", "cancelled": false }));
        } else {
            let _ = app.emit("engine-error", json!({ "turn": turn, "message": outcome.text }));
        }
    });
    turn
}

// What to remember and say when a turn ends: the model's own words, or "Done." in the history after tools ran with no words (some providers refuse an empty answer). None = nothing happened at all.
fn final_message(text: &str, used_tools: bool) -> Option<String> {
    if !text.trim().is_empty() {
        Some(text.to_string())
    } else if used_tools {
        Some("Done.".to_string())
    } else {
        None
    }
}

// End a turn: remember the answer, tell the page. "base" = the history length right after the question was added.
fn finish(app: &AppHandle, turn: u64, text: String, cancelled: bool, used_tools: bool, base: usize) {
    // What goes into the history.
    match final_message(&text, used_tools) {
        // Words (or "Done." after tools): remember them so the next question has context.
        Some(kept) => history().push(Message::Assistant { text: kept, calls: Vec::new() }),
        // Nothing at all: take the question back out, so the next try is clean.
        None => history().truncate(base.saturating_sub(1)),
    }
    // Tell the page the turn is over.
    let _ = app.emit("engine-done", json!({ "turn": turn, "text": text, "cancelled": cancelled }));
}

// Run one tool call the model asked for, checking its permission first.
fn execute(app: &AppHandle, turn: u64, call: &ToolCall, always: &[String]) -> Outcome {
    // The tool's permission (None = the model made the tool up).
    let Some(permission) = enginetools::permission(&call.name) else {
        return Outcome { ok: false, text: format!("There is no tool called {}.", call.name) };
    };
    let outcome = match permission {
        // Never.
        Permission::Blocked => Outcome { ok: false, text: "That action is not allowed.".to_string() },
        // At once.
        Permission::Safe => enginetools::run(&call.name, &call.args),
        // Needs a yes (unless the user said "always" before).
        Permission::Confirm => {
            let allowed = always.contains(&call.name);
            match if allowed { Some(Decision::Allow) } else { ask_approval(app, turn, call) } {
                Some(Decision::Allow) => enginetools::run(&call.name, &call.args),
                Some(Decision::Always) => {
                    // The page saves the choice in the settings.
                    let _ = app.emit("engine-always", json!({ "tool": call.name }));
                    enginetools::run(&call.name, &call.args)
                }
                Some(Decision::Deny) => Outcome { ok: false, text: "The user said no, so nothing was done.".to_string() },
                None => Outcome { ok: false, text: "The user did not answer, so nothing was done.".to_string() },
            }
        }
    };
    // Tell the page (it may show something later).
    let _ = app.emit("engine-tool", json!({ "turn": turn, "name": call.name, "ok": outcome.ok, "text": outcome.text }));
    outcome
}

// Answer the last question: the loop of model answers and tool runs. Pushes the pieces, remembers the answer.
fn run_turn(app: &AppHandle, turn: u64, provider: &str, model: &str, always: &[String]) {
    // The history length now (the question is the last message): used to undo a failed turn.
    let base = history().len();
    // The tools the model may use.
    let tools = enginetools::specs();
    // How many tool calls ran so far, and whether any ran.
    let mut calls_used = 0usize;
    let mut used_tools = false;
    // Up to MAX_ROUNDS times: ask the model, run what it wants.
    for _round in 0..MAX_ROUNDS {
        // The request = the standing rules (with the time) + the whole history.
        let mut messages = vec![Message::System(system_prompt())];
        messages.extend(history().iter().cloned());
        // Every new piece of text goes to the page at once.
        let mut on_text = |piece: &str| {
            let _ = app.emit("engine-token", json!({ "turn": turn, "text": piece }));
        };
        // Ask and read the answer as it comes.
        let reply = match stream_complete(provider, model, &messages, &tools, &CANCEL, &mut on_text) {
            Ok(reply) => reply,
            // It failed: undo this whole turn (question, tool messages) and tell the page.
            Err(message) => {
                history().truncate(base.saturating_sub(1));
                let _ = app.emit("engine-error", json!({ "turn": turn, "message": message }));
                return;
            }
        };
        // Did the user press stop?
        let cancelled = CANCEL.load(Ordering::SeqCst);
        // Only words (or stopped): the turn ends here.
        if reply.calls.is_empty() || cancelled {
            finish(app, turn, reply.text, cancelled, used_tools, base);
            return;
        }
        // The model wants tools: remember its message with the calls, then run each call and remember each result (every call needs a result, or the providers refuse the next request).
        history().push(Message::Assistant { text: reply.text.clone(), calls: reply.calls.clone() });
        used_tools = true;
        for call in &reply.calls {
            // Over the limit: do not run, but still answer the call.
            let outcome = if calls_used >= MAX_CALLS {
                Outcome { ok: false, text: "Too many actions in one request.".to_string() }
            } else {
                calls_used += 1;
                execute(app, turn, call, always)
            };
            history().push(Message::ToolResult { id: call.id.clone(), text: outcome.text });
        }
    }
    // The model kept asking for tools: stop, and say so.
    finish(app, turn, "That took too many steps, so I stopped.".to_string(), false, true, base);
}

// The page presses stop: the running answer ends as soon as it sees the flag. While a yes / no question waits, the stop is ignored (the user is about to answer it, and pressing the talk key must not cancel the turn).
#[tauri::command]
pub fn engine_cancel() {
    // A question is waiting: ignore.
    if pending().is_some() {
        return;
    }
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

    // Spoken yes / no answers, in three languages, with the usual speech-to-text punctuation.
    #[test]
    fn reads_yes_and_no() {
        assert_eq!(parse_decision("Yes."), Some(Decision::Allow));
        assert_eq!(parse_decision("yeah, go ahead"), Some(Decision::Allow));
        assert_eq!(parse_decision("Oui, vas-y"), Some(Decision::Allow));
        assert_eq!(parse_decision("No."), Some(Decision::Deny));
        assert_eq!(parse_decision("non merci"), Some(Decision::Deny));
        assert_eq!(parse_decision("Cancel"), Some(Decision::Deny));
        assert_eq!(parse_decision("always"), Some(Decision::Always));
        assert_eq!(parse_decision("yes, always"), Some(Decision::Always));
        // "no" beats "always".
        assert_eq!(parse_decision("no, not always"), Some(Decision::Deny));
        // Neither.
        assert_eq!(parse_decision("what was the question"), None);
        assert_eq!(parse_decision(""), None);
    }

    // After tools with no words the history gets "Done."; with nothing at all it gets nothing.
    #[test]
    fn final_message_rules() {
        assert_eq!(final_message("It is 14:05.", true), Some("It is 14:05.".to_string()));
        assert_eq!(final_message("  ", true), Some("Done.".to_string()));
        assert_eq!(final_message("", false), None);
    }

    // The system prompt carries the date and time.
    #[test]
    fn prompt_has_the_time() {
        let prompt = system_prompt();
        assert!(prompt.contains("Now: "));
        assert!(prompt.ends_with("(local time)."));
    }
}