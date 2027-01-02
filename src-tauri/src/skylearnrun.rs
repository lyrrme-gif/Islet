// skylearnrun.rs: connects "learn workflow" (skylearning.rs) to the engine. One lesson at a time: the actions Islet
// carries out are written down, then shown as a draft in the Chat box.

use std::path::Path; // the data folder
use std::sync::{LazyLock, Mutex}; // one shared lesson
use std::time::Instant; // the clock
use serde_json::{json, Value}; // steps and events
use tauri::{AppHandle, Emitter}; // telling the page

use crate::skylearning::{learning_command, Learner, Said}; // the rules

static LEARNER: Mutex<Option<Learner>> = Mutex::new(None); // made at first use
static STARTED: LazyLock<Instant> = LazyLock::new(Instant::now);

fn with<T>(work: impl FnOnce(&mut Learner, u64) -> T) -> T {
    let mut held = LEARNER.lock().unwrap_or_else(|e| e.into_inner());
    let now = STARTED.elapsed().as_millis() as u64;
    work(held.get_or_insert_with(Learner::default), now)
}

// Steps that were carried out. Nothing happens unless a lesson is running.
pub fn learned(steps: &[Value]) {
    with(|learner, now| learner.learned(steps, now));
}

// One request, before anything else sees it. None = not about learning. Some = the words to answer with.
pub fn manage(app: &AppHandle, directory: &Path, text: &str, editor: Option<u32>, spoken: bool, busy: bool) -> Option<String> {
    if spoken && learning_command(text).is_some() {
        return Some("Type learning commands in Chat.".to_string()); // a misheard word must not change a lesson
    }
    let said = with(|learner, now| {
        let _ = learner.tick(busy, now); // forget an old lesson first
        learner.manage(directory, text, editor, busy, now)
    });
    // The Chat box holds the draft while it is open.
    let draft = |text: &str, editor: Option<u32>| { let _ = app.emit("workflow-draft", json!({ "text": text, "editor": editor })); };
    match said {
        Said::NotMine => None,
        Said::Ignored => Some("A workflow draft is open in Chat. Press Escape there to discard it.".to_string()),
        Said::Draft(command, number, reply) => {
            draft(&command, Some(number));
            Some(reply)
        }
        Said::Done(words) => {
            draft("", None); // closed
            Some(words)
        }
        Said::Note(words) => {
            draft("", None);
            Some(words)
        }
        Said::Reply(words) => {
            if editor.is_some() {
                draft(text, editor); // saving failed: the draft goes back into the box
            }
            Some(words)
        }
    }
}
