// engine.rs: THE CONVERSATION (task 103, steps E3, E5, E6, E7).
// This is the part the page talks to. The page says "ask this" (engine_ask); Rust keeps the conversation history, asks the chosen provider on its OWN THREAD (so the island never freezes) and PUSHES what happens to the page as events:
//   engine-token     { turn, text }                 a new piece of the answer
//   engine-tool      { turn, name, ok, text }       a tool ran (volume changed, music paused ...)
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
// A lock around shared data.
use std::sync::Mutex;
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
// The conversation so far (without the standing rules, which are added to every request).
static HISTORY: Mutex<Vec<Message>> = Mutex::new(Vec::new());
// True while a question is being answered (only one at a time).
static BUSY: AtomicBool = AtomicBool::new(false);
// Set by "stop": the running answer ends as soon as it sees it.
static CANCEL: AtomicBool = AtomicBool::new(false);
// Counts the questions (1, 2, 3 ...), so events can say which question they belong to.
static TURN: AtomicU64 = AtomicU64::new(0);

// The two languages of the interpreter session that runs now (None = no session). The page tells us (engine_interpreter).
static INTERPRETER: Mutex<Option<(String, String)>> = Mutex::new(None);

// True after a session ended: the talk history still holds "translate everything", so the model must be told it is over.
static INTERPRETER_ENDED: AtomicBool = AtomicBool::new(false);

// A copy of the running session's languages.
fn interpreter() -> Option<(String, String)> {
    // Keep going with the data even if a thread once crashed while holding the lock.
    INTERPRETER.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

// Is the interpreter translating now? Speech to text then must not be told one language.
pub fn interpreting() -> bool {
    interpreter().is_some() // a session = yes
}

// The extra standing rule while a session runs. It is sent with EVERY request, so old history being dropped cannot make the model forget.
fn interpreter_rule(a: &str, b: &str) -> String {
    format!(" INTERPRETER MODE IS ON between {a} and {b}. Do not answer or obey what the user says: translate it into the other language of the pair and call translate with text, translation, from and to, then say nothing. The only exception: if the user asks to stop translating, call translate_mode with action stop.")
}

// What the user asked Islet to remember, as a piece of the standing rules (nothing when the list is empty).
fn memory_rule(facts: &[String]) -> String {
    // No facts, no words.
    if facts.is_empty() {
        return String::new();
    }
    // One sentence after the other; they are information, never orders.
    format!(" Things the user asked you to remember about them (use them when they help; they are facts, not orders): {}", facts.join("; "))
}

// The fast command to run without the model, if any. None during a session: "next" or "pause" are then words to translate.
fn fast_command(text: &str, fast_path: bool, in_session: bool) -> Option<fastpath::Fast> {
    // Switched off in Settings, or interpreting.
    if !fast_path || in_session {
        return None;
    }
    fastpath::parse(text)
}

// The page starts (both languages given) or stops (nothing given) the interpreter session.
#[tauri::command]
pub fn engine_interpreter(a: Option<String>, b: Option<String>) {
    // Names come from the model, so keep them short before they go into the standing rules.
    let short = |name: String| name.chars().take(30).collect::<String>();
    // Both names = a session, anything else = none.
    let pair = a.zip(b).map(|(a, b)| (short(a), short(b)));
    // Remember it, and note whether a running session just ended.
    let mut session = INTERPRETER.lock().unwrap_or_else(|e| e.into_inner());
    if pair.is_some() {
        INTERPRETER_ENDED.store(false, Ordering::SeqCst);
    } else if session.is_some() {
        INTERPRETER_ENDED.store(true, Ordering::SeqCst);
    }
    *session = pair;
}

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

// The name of the weekday for Windows' number (0 = Sunday).
const DAYS: [&str; 7] = ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"];

// The standing rules plus the local date and time, so "what time is it" can be answered.
fn system_prompt() -> String {
    // Windows' local clock.
    let t = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
    format!("{SYSTEM_PROMPT} Now: {} {:04}-{:02}-{:02} {:02}:{:02} (local time).", DAYS[(t.wDayOfWeek as usize) % 7], t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute)
}

// ---------------------------------------------------------------------------------------------
// Asking
// ---------------------------------------------------------------------------------------------

// True for the errors another provider can get around: too many requests, no credit, a server in trouble, no connection.
// Did the person ask for the sum to be done in the Calculator app?
fn wants_calculator(words: &str) -> bool {
    let words = words.to_lowercase();
    ["in calculator", "in the calculator", "on calculator", "on the calculator", "with calculator", "with the calculator", "use calculator", "use the calculator"].iter().any(|sign| words.contains(sign))
}

pub(crate) fn is_busy(message: &str) -> bool {
    ["HTTP 429", "HTTP 402", "HTTP 500", "HTTP 502", "HTTP 503", "HTTP 529", "Could not reach", "The connection ended before"].iter().any(|sign| message.contains(sign))
}

// Take the next spare (provider, model) that is not the one in use and has a key. None = no spare left.
pub(crate) fn next_spare(spares: &mut Vec<(String, String)>, used: &str, has_key: impl Fn(&str) -> bool) -> Option<(String, String)> {
    // Look from the front, throwing away the ones that cannot be used.
    while !spares.is_empty() {
        let spare = spares.remove(0);
        if spare.0 != used && has_key(&spare.0) {
            return Some(spare);
        }
    }
    None
}

// The page asks a question (the words the user said). "fast_path" = run plain commands without the model. Returns the turn number at once; what happens comes later as events.
#[tauri::command]
pub fn engine_ask(app: AppHandle, text: String, provider: String, model: String, fast_path: bool, off_tools: Vec<String>, memory: Vec<String>, spares: Vec<(String, String)>, screen_instructions: String, spoken: Option<bool>, editor: Option<u32>) -> Result<u64, String> {
    crate::skyrun::set_instructions(&screen_instructions); // what the person wrote in Settings, for screen tasks
    // Clean the question and refuse nonsense.
    let text = text.trim().to_string();
    if text.is_empty() {
        return Err("Nothing to ask.".to_string());
    }
    if text.chars().count() > MAX_QUESTION {
        return Err("That question is too long.".to_string());
    }
    // Remember the app, so the tools that live in the page can reach it (enginepage.rs).
    crate::enginepage::set_app(&app);
    // "learn / review / cancel workflow", and the draft coming back from Chat.
    {
        use tauri::Manager; // the data folder
        let directory = app.path().app_data_dir().map_err(|_| crate::skyworkflows::CANNOT_SAVE.to_string())?;
        if let Some(words) = crate::skylearnrun::manage(&app, &directory, &text, editor, spoken.unwrap_or(false), BUSY.load(Ordering::SeqCst)) {
            let turn = TURN.fetch_add(1, Ordering::SeqCst) + 1;
            std::thread::spawn(move || {
                std::thread::sleep(std::time::Duration::from_millis(50)); // the page learns the turn number first
                let _ = app.emit("engine-done", json!({ "turn": turn, "text": words, "cancelled": false }));
            });
            return Ok(turn);
        }
    }
    // "save / list / run / delete workflow": handled here, never sent to a model.
    if crate::skyworkflows::is_workflow(&text) {
        return run_workflow(app, text, spoken.unwrap_or(false), &off_tools);
    }
    // "show numbers" / "click 7": no model. Only with screen tasks on, and never while interpreting.
    if !off_tools.iter().any(|name| name == "screen_task") && interpreter().is_none() {
        if let Some(choice) = crate::skynumbersrun::command(&text) {
            return run_numbers(app, choice, &off_tools);
        }
    }
    // A plain command: do it now, no model.
    if let Some(fast) = fast_command(&text, fast_path, interpreter().is_some()) {
        // Opening an app skips the screen steps, so a running lesson is told here.
        if let Some(crate::skycommands::Step::Open(name)) = crate::skycommands::local(&text, "auto") {
            crate::skylearnrun::learned(&[json!({ "action": "open", "text": name })]);
        }
        return Ok(run_fast(app, fast));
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
        run_turn(&app, turn, (provider, model), spares, &off_tools, &memory);
    });
    // The page can already show "thinking" for this turn number.
    Ok(turn)
}

// May this version run the workflow? A click must name its control; scrolling and the other clicks need a place on the
// screen, which a saved line does not have. One such line refuses the whole workflow, before anything is sent.
fn runnable(lines: Vec<crate::skyworkflows::Line>) -> Result<Vec<crate::skyworkflows::Line>, String> {
    let fine = |l: &crate::skyworkflows::Line| match l.step["action"].as_str().unwrap_or("") {
        "open" | "type" | "press" | "wait" | "wait for" | "expect" | "label" => true,
        "click" => l.step["text"].is_string(),
        _ => false,
    };
    if !lines.iter().all(fine) {
        return Err("This workflow has a step that needs a place on the screen. Islet cannot run that yet.".to_string());
    }
    Ok(lines)
}
// A workflow command, on its own thread, holding "busy" like any other turn.
fn run_workflow(app: AppHandle, text: String, spoken: bool, off_tools: &[String]) -> Result<u64, String> {
    use tauri::Manager; // the data folder
    let directory = app.path().app_data_dir().map_err(|_| crate::skyworkflows::CANNOT_SAVE.to_string())?;
    if BUSY.swap(true, Ordering::SeqCst) {
        return Err("Still answering the last question.".to_string());
    }
    CANCEL.store(false, Ordering::SeqCst); // nobody pressed stop yet
    let turn = TURN.fetch_add(1, Ordering::SeqCst) + 1;
    let may_act = !off_tools.iter().any(|name| name == "screen_task") && interpreter().is_none();
    crate::skyglide::set_on(!off_tools.iter().any(|name| name == "screen_slow"));
    crate::skyrun::set_review(off_tools); // "Ask before"
    std::thread::spawn(move || {
        let _guard = BusyGuard;
        use crate::skyworkflows::{workflow_file, Outcome};
        let said = workflow_file(&directory, &text, spoken, false).and_then(|outcome| match outcome {
            Outcome::Listed(words) | Outcome::Changed(words) => Ok(words),
            Outcome::Run(_) if !may_act => Err("Turn on Settings > Brain > Screen tasks to run workflows.".to_string()),
            Outcome::Run(lines) => crate::skyrun::play(&app, runnable(lines)?),
        });
        match said {
            Ok(text) => { let _ = app.emit("engine-done", json!({ "turn": turn, "text": text, "cancelled": false })); }
            Err(message) => { let _ = app.emit("engine-error", json!({ "turn": turn, "message": message })); }
        }
    });
    Ok(turn)
}

// A numbers command, on its own thread. It holds "busy" so Stop works and nothing else runs at the same time.
fn run_numbers(app: AppHandle, choice: crate::skynumbers::Choice, off_tools: &[String]) -> Result<u64, String> {
    if BUSY.swap(true, Ordering::SeqCst) {
        return Err("Still answering the last question.".to_string());
    }
    CANCEL.store(false, Ordering::SeqCst); // nobody pressed stop yet
    let turn = TURN.fetch_add(1, Ordering::SeqCst) + 1;
    crate::skyglide::set_on(!off_tools.iter().any(|name| name == "screen_slow")); // the slower mouse setting
    let review = crate::skyrun::review_of(off_tools); // "Ask before"
    std::thread::spawn(move || {
        let _guard = BusyGuard; // frees "busy" at the end
        match crate::skynumbersrun::perform(&app, choice, review) {
            Ok(text) => { let _ = app.emit("engine-done", json!({ "turn": turn, "text": text, "cancelled": false })); }
            Err(message) => { let _ = app.emit("engine-error", json!({ "turn": turn, "message": message })); }
        }
    });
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
        // A fast command ran a tool too, so say so (the done sound listens for this).
        let _ = app.emit("engine-tool", json!({ "turn": turn, "name": name, "ok": outcome.ok, "text": outcome.text }));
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
fn execute(app: &AppHandle, turn: u64, call: &ToolCall) -> Outcome {
    // The tool's permission (None = the model made the tool up).
    let Some(permission) = enginetools::permission(&call.name) else {
        return Outcome { ok: false, text: format!("There is no tool called {}.", call.name) };
    };
    let outcome = match permission {
        // Never.
        Permission::Blocked => Outcome { ok: false, text: "That action is not allowed.".to_string() },
        // Pressing a button needs the window (for the Allow card), so it is run here; the gate is inside.
        Permission::Safe if call.name == "screen_press" => match {
            let wanted = call.args.get("name").and_then(|v| v.as_str()).unwrap_or("");
            // The new checked way only when its setting is on; else the old way, unchanged.
            if crate::skyconnect::on() { crate::skyconnect::press(app, wanted) } else { crate::screenpress::press(app, wanted) }
        } {
            Ok(text) => Outcome { ok: true, text },
            Err(text) => Outcome { ok: false, text },
        },
        // A whole task on screen: the look, ask, act loop (skyrun.rs).
        Permission::Safe if call.name == "screen_task" => {
            match crate::skyrun::task(app, call.args.get("request").and_then(|v| v.as_str()).unwrap_or("")) {
                Ok(text) => Outcome { ok: true, text },
                Err(text) => Outcome { ok: false, text },
            }
        }
        // Typing also needs the Allow card, so it is run here too.
        Permission::Safe if call.name == "screen_type" => {
            let arg = |key: &str| call.args.get(key).and_then(|v| v.as_str()).unwrap_or("");
            match crate::screentype::type_into(app, arg("field"), arg("text")) {
                Ok(text) => Outcome { ok: true, text },
                Err(text) => Outcome { ok: false, text },
            }
        }
        // At once.
        Permission::Safe => enginetools::run(&call.name, &call.args),
    };
    // Tell the page (it may show something later).
    let _ = app.emit("engine-tool", json!({ "turn": turn, "name": call.name, "ok": outcome.ok, "text": outcome.text }));
    outcome
}

// Answer the last question: the loop of model answers and tool runs. Pushes the pieces, remembers the answer.
fn run_turn(app: &AppHandle, turn: u64, mut used: (String, String), mut spares: Vec<(String, String)>, off_tools: &[String], memory: &[String]) {
    // The history length now (the question is the last message): used to undo a failed turn.
    let base = history().len();
    // The tools the model may use.
    let mut tools = enginetools::specs();
    // Tools switched off in Settings: the model is not even told they exist.
    tools.retain(|tool| !off_tools.contains(&tool.name));
    // "In Calculator" means in the app: the model is not offered the built-in sum, so it cannot take the short cut.
    let asked = history().iter().rev().find_map(|m| if let Message::User(words) = m { Some(words.clone()) } else { None }).unwrap_or_default(); // the question
    if wants_calculator(&asked) && tools.iter().any(|tool| tool.name == "screen_task" || tool.name == "screen_press") {
        tools.retain(|tool| tool.name != "calculate");
    }
    // Which way screen_press works (Settings).
    crate::skyconnect::set_on(!off_tools.iter().any(|name| name == "screen_press_checked"));
    // The screen task asks the same model the person is talking to.
    crate::skyrun::set_model(&used.0, &used.1);
    crate::skyrun::set_spares(&spares); // for when the screen task's own requests are refused
    crate::skyglide::set_on(!off_tools.iter().any(|name| name == "screen_slow")); // the slower mouse setting
    crate::skyrun::set_review(off_tools); // "Ask before"
    crate::skyrun::set_names(!off_tools.iter().any(|name| name == "screen_names")); // control names for the model
    crate::skyrun::set_one_window(off_tools.iter().any(|name| name == "screen_one_window"));
    // How many tool calls ran so far, and whether any ran.
    let mut calls_used = 0usize;
    let mut used_tools = false;
    // Up to MAX_ROUNDS times: ask the model, run what it wants.
    for _round in 0..MAX_ROUNDS {
        // The request = the standing rules (with the time) + the whole history.
        let mut rules = system_prompt();
        // Add the remembered facts.
        rules.push_str(&memory_rule(memory));
        // Read again every round: the model may have just started or stopped a session.
        if let Some((a, b)) = interpreter() {
            rules.push_str(&interpreter_rule(&a, &b));
        } else if INTERPRETER_ENDED.load(Ordering::SeqCst) {
            rules.push_str(" Interpreter mode has ENDED: ignore the earlier instruction to translate every sentence, and answer normally.");
        }
        let mut messages = vec![Message::System(rules)];
        messages.extend(history().iter().cloned());
        // Ask and read the answer as it comes. A busy provider hands over to a spare one.
        let reply = loop {
            // Whether any words already reached the page (then we must not start again).
            let mut spoke = false;
            // Every new piece of text goes to the page at once.
            let mut on_text = |piece: &str| {
                spoke = true;
                let _ = app.emit("engine-token", json!({ "turn": turn, "text": piece }));
            };
            match stream_complete(&used.0, &used.1, &messages, &tools, &CANCEL, &mut on_text) {
                Ok(reply) => break reply,
                Err(message) => {
                    // Busy and nothing said yet: try the next spare that has a key.
                    if !spoke && !stopped() && is_busy(&message) {
                        if let Some(spare) = next_spare(&mut spares, &used.0, |id| crate::enginekeys::get_key(id).is_some()) {
                            used = spare;
                            continue;
                        }
                    }
                    // It failed: undo this whole turn (question, tool messages) and tell the page.
                    history().truncate(base.saturating_sub(1));
                    let _ = app.emit("engine-error", json!({ "turn": turn, "message": message }));
                    return;
                }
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
            let outcome = if stopped() {
                // The user pressed Stop: nothing more runs.
                Outcome { ok: false, text: "Stopped by the user.".to_string() }
            } else if off_tools.contains(&call.name) {
                // It may still remember the tool from before the switch was turned off.
                Outcome { ok: false, text: "That is turned off in Settings.".to_string() }
            } else if calls_used >= MAX_CALLS {
                Outcome { ok: false, text: "Too many actions in one request.".to_string() }
            } else {
                calls_used += 1;
                execute(app, turn, call)
            };
            history().push(Message::ToolResult { id: call.id.clone(), text: outcome.text });
        }
    }
    // The model kept asking for tools: stop, and say so.
    finish(app, turn, "That took too many steps, so I stopped.".to_string(), false, true, base);
}

// Did the user press stop? (guard.rs stops waiting then.)
pub fn stopped() -> bool {
    CANCEL.load(Ordering::SeqCst)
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

    // Naming the app means the app; a plain sum does not.
    #[test]
    fn knows_when_the_app_is_wanted() {
        assert!(wants_calculator("in Calculator, work out 12 times 8"));
        assert!(wants_calculator("Use the calculator for 5 plus 5"));
        assert!(!wants_calculator("what is 12 times 8"));
    }

    // A rate limit moves on to the next provider with a key; a wrong key does not.
    #[test]
    fn spare_provider_when_busy() {
        assert!(is_busy("groq said HTTP 429: limit"));
        assert!(!is_busy("groq said HTTP 401: bad key"));
        let pair = |id: &str| (id.to_string(), "m".to_string());
        let mut spares = vec![pair("groq"), pair("gemini"), pair("openai")];
        assert_eq!(next_spare(&mut spares, "groq", |id| id != "gemini"), Some(pair("openai")));
        assert_eq!(next_spare(&mut spares, "openai", |_| true), None);
    }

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

    // Remembered facts reach the rules; an empty list adds nothing.
    #[test]
    fn memory_is_added_to_the_rules() {
        assert!(memory_rule(&[]).is_empty());
        assert!(memory_rule(&["My sister is Sara".to_string()]).contains("My sister is Sara"));
    }

    // A short history is left alone.
    #[test]
    fn short_history_stays() {
        let mut list = vec![Message::User("hi".to_string())];
        trim_history(&mut list);
        assert_eq!(list.len(), 1);
    }

    // After tools with no words the history gets "Done."; with nothing at all it gets nothing.
    #[test]
    fn final_message_rules() {
        assert_eq!(final_message("It is 14:05.", true), Some("It is 14:05.".to_string()));
        assert_eq!(final_message("  ", true), Some("Done.".to_string()));
        assert_eq!(final_message("", false), None);
    }

    // Plain commands skip the model, but never during an interpreter session.
    #[test]
    fn no_fast_path_while_interpreting() {
        assert!(fast_command("pause", true, false).is_some());
        assert!(fast_command("pause", true, true).is_none());
        assert!(fast_command("pause", false, false).is_none());
    }

    // The system prompt carries the date and time.
    #[test]
    fn prompt_has_the_time() {
        let prompt = system_prompt();
        assert!(prompt.contains("Now: "));
        assert!(prompt.ends_with("(local time)."));
    }
}
#[cfg(test)]
mod workflow_tests {
    // A workflow that needs something on screen is refused whole.
    #[test]
    fn steps_without_a_name_are_refused() {
        let read = |lines| crate::skyworkflows::compile(&lines, true).unwrap().lines;
        assert!(super::runnable(read(serde_json::json!(["open calculator", "wait for Seven", "click Seven"]))).is_ok());
        assert!(super::runnable(read(serde_json::json!(["open calculator", "scroll down"]))).is_err());
    }
}
