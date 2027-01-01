// "Learn workflow": turns actions you did into lines that can be saved,
// ported from Opensky's app/workflow-learning.js (MIT). Not used by the engine yet.
// Typed text and control names are never stored: they become inputs like {{text}}.

use crate::skycommands::{local, Step}; // local command reading
use crate::skylanguages::{without_command_prefix, without_trailing_punctuation}; // word tidying
use crate::skyplan::MAX_STEPS; // lines in one workflow
use regex::Regex; // text patterns
use serde_json::{json, Value}; // steps and the save text

/// What a learning command asks for.
#[derive(Debug, PartialEq)]
pub enum Learning {
    Cancel, // stop learning
    Review, // show what was learned
    Learn(String), // start learning under this name
    Invalid, // starts like one but is wrong
}

// The only key phrases that may be written down. A single key can be part of
// something private, so text is never rebuilt from keys.
const PHRASES: [&str; 24] = [
    "find on page", "new tab", "next tab", "previous tab", "last tab", "address bar",
    "go back", "go forward", "zoom in", "zoom out", "reset zoom", "page up",
    "page down", "select all", "scroll to the top", "scroll to the bottom", "press tab", "press shift+tab",
    "press enter", "press escape", "press up", "press down", "press left", "press right",
];

/// Is it a learning command? Only a typed one may change what is learned.
pub fn learning_command(text: &str) -> Option<Learning> {
    let line = without_command_prefix(text.trim()); // drop polite words
    let matches = |pattern: &str, value: &str| Regex::new(pattern).unwrap().is_match(value);
    if !matches(r"(?i)^(learn|review|cancel)\s+workflows?\b", &line) {
        return None; // about something else
    }
    let command = without_trailing_punctuation(&line); // no end marks
    let command = Regex::new(r"(?i)\s*,\s*please$").unwrap().replace(&command, "").into_owned();
    if matches(r"(?i)^cancel\s+workflow(?:\s+please)?$", &command) {
        return Some(Learning::Cancel);
    }
    if matches(r"(?i)^review\s+workflow(?:\s+please)?$", &command) {
        return Some(Learning::Review);
    }
    let learn = Regex::new(r"(?i)^learn\s+workflow\s+([a-z](?:[a-z0-9 -]*[a-z0-9-])?)$").unwrap();
    let name = learn.captures(&command).map(|found| {
        let words: Vec<&str> = found[1].split(' ').filter(|w| !w.is_empty()).collect();
        words.join("-").to_lowercase() // "My Search" -> "my-search"
    });
    Some(match name {
        Some(name) if name.len() <= 48 => Learning::Learn(name),
        _ => Learning::Invalid,
    })
}

/// A workflow being learned.
pub struct Lesson {
    name: String, // what it will be saved as
    lines: Vec<String>, // the lines so far
    texts: u32, // text inputs used
    controls: u32, // control inputs used
    failed: bool, // something could not be written down
}

// "{{text}}", then "{{text2}}" and so on.
fn input(kind: &str, count: &mut u32) -> String {
    *count += 1; // one more of this kind
    let number = if *count == 1 { String::new() } else { count.to_string() };
    format!("{{{{{kind}{number}}}}}")
}

impl Lesson {
    /// Starts an empty lesson.
    pub fn new(name: &str) -> Self {
        Lesson { name: name.to_string(), lines: Vec::new(), texts: 0, controls: 0, failed: false }
    }

    // The line for one finished action, or nothing when it cannot be kept.
    fn template(&mut self, step: &Value) -> Option<String> {
        let text = step["text"].as_str(); // keys or app name
        match step["action"].as_str()? {
            "type" => Some(format!("type {}", input("text", &mut self.texts))), // never the text itself
            "click" => Some(format!("click {}", input("control", &mut self.controls))), // never the place
            "press" => PHRASES
                .iter()
                .rev() // the last phrase for the same keys wins
                .find(|p| matches!(local(p, "auto"), Some(Step::Press(keys)) if Some(keys.as_str()) == text))
                .map(|p| p.to_string()),
            "open" => {
                let command = format!("open {}", text?);
                let same = matches!(local(&command, "auto"), Some(Step::Open(app)) if Some(app.as_str()) == text);
                same.then_some(command) // only if it reads back the same
            }
            "scroll" => {
                if !step["x"].is_null() || !step["y"].is_null() {
                    return None; // a scroll at a place cannot be replayed
                }
                let dy = step["dy"].as_i64().filter(|n| *n != 0 && n.unsigned_abs() <= 3000)?;
                let way = if dy < 0 { "up" } else { "down" };
                Some(format!("scroll {way} {}", dy.unsigned_abs()))
            }
            "wait" => Some("wait".to_string()),
            _ => None,
        }
    }

    /// Adds actions after they were carried out.
    pub fn add(&mut self, steps: &[Value]) {
        if self.failed {
            return;
        }
        for step in steps {
            match self.template(step) {
                Some(line) if self.lines.len() < MAX_STEPS => self.lines.push(line),
                _ => {
                    // Dropping one step could turn the next key into another action.
                    self.lines.clear();
                    self.failed = true;
                    return;
                }
            }
        }
    }

    /// The save command to show for review, if anything useful was learned.
    pub fn draft(&self) -> Option<String> {
        if self.failed || !self.lines.iter().any(|line| line != "wait") {
            return None;
        }
        Some(format!("save workflow {} {}", self.name, json!(self.lines)))
    }
}

// ---- Typing the learning commands, ported from manageLearning() in app/main.js. ----

/// A forgotten lesson is thrown away after this long (milliseconds).
const FORGET_AFTER: u64 = 5 * 60 * 1000;

/// What to tell the person after they typed something.
#[derive(Debug, PartialEq)]
pub enum Said {
    NotMine,                      // not about learning: handle it as usual
    Ignored,                      // swallow it, say nothing
    Note(String),                 // a short notice
    Reply(String),                // an answer to show
    Done(String),                 // the workflow was saved
    Draft(String, u32, String),   // the command to edit, its editor number, the answer to show
}

// Where we are in learning.
#[derive(Default)]
enum State {
    #[default]
    Idle,              // not learning
    Recording(Lesson), // writing actions down
    Editing(u32),      // the draft is being edited, under this number
}

/// Remembers the lesson between two typed lines.
#[derive(Default)]
pub struct Learner {
    state: State,   // see above
    editors: u32,   // gives each draft a new number
    used: u64,      // when the lesson was last used
}

impl Learner {
    /// Takes one typed line. `editor` is the draft it came from, if any.
    pub fn manage(&mut self, directory: &std::path::Path, input: &str, editor: Option<u32>, busy: bool, now: u64) -> Said {
        let current = match self.state { State::Editing(number) => Some(number), _ => None }; // the open draft
        if editor != current { // an old draft must never become a new task
            return Said::Ignored; // drop it
        }
        let command = learning_command(input); // is it a learning command?
        let idle = matches!(self.state, State::Idle); // no lesson running
        if command.is_none() && idle { // nothing to do with learning
            return Said::NotMine; // leave it alone
        }
        if command == Some(Learning::Cancel) { // throw the lesson away
            self.state = State::Idle; // forgotten
            return Said::Note("Workflow draft discarded.".into()); // say so
        }
        if busy { // wait for the running task
            return Said::Ignored; // drop it
        }
        if current.is_some() { // the edited draft was sent: save it
            return match crate::skyworkflows::workflow_file(directory, input, false, true) {
                Ok(crate::skyworkflows::Outcome::Changed(saved)) => { // written
                    self.state = State::Idle; // lesson over
                    Said::Done(saved) // say what was saved
                }
                Err(error) if error == "This workflow already exists." => Said::Reply("That name is taken. Change it or press Escape to discard the draft.".into()),
                Err(error) if error == crate::skyworkflows::CANNOT_SAVE => Said::Reply(error), // disk trouble
                _ => Said::Reply("Check the name and steps. Use {{text}} for typing. Escape discards the draft.".into()),
            }; // the draft stays open after a failure
        }
        if command.is_none() && !crate::skyworkflows::is_workflow(input) { // an ordinary request while recording
            return Said::NotMine; // let it run, it gets recorded
        }
        match (&self.state, command) {
            (State::Idle, Some(Learning::Learn(name))) => { // start a lesson
                self.state = State::Recording(Lesson::new(&name)); // empty so far
                self.used = now; // start the timer
                Said::Reply("Type commands, then \u{201c}review workflow\u{201d}. Text and clicks become placeholders. Escape discards the draft.".into())
            }
            (State::Recording(lesson), Some(Learning::Review)) => { // show what was learned
                let Some(draft) = lesson.draft() else { // nothing useful yet
                    return Said::Reply("Try a command like \u{201c}scroll down\u{201d} first.".into()); // hint
                };
                let list: Vec<String> = lesson.lines.iter().map(|line| format!("- {line}")).collect(); // one per row
                self.editors += 1; // a new draft number
                self.state = State::Editing(self.editors); // now editing
                let reply = format!("Edit the command above. Enter saves it. Escape discards it.\n{}", list.join("\n"));
                Said::Draft(draft, self.editors, reply) // hand the draft over
            }
            (State::Idle, _) => Said::Reply("Type \u{201c}learn workflow\u{201d} followed by a short name.".into()),
            _ => Said::Reply("Type \u{201c}review workflow\u{201d} or \u{201c}cancel workflow\u{201d} first.".into()),
        }
    }

    /// Call after actions were carried out, so a running lesson writes them down.
    pub fn learned(&mut self, steps: &[Value], now: u64) {
        if let State::Recording(lesson) = &mut self.state { // only while recording
            lesson.add(steps); // write them down
            self.used = now; // restart the timer
            if lesson.failed { // something could not be written down
                self.state = State::Idle; // give the lesson up
            }
        }
    }

    /// Call now and then. Says so when an unused lesson was thrown away.
    pub fn tick(&mut self, busy: bool, now: u64) -> Option<Said> {
        let stale = matches!(self.state, State::Recording(_)) && now.saturating_sub(self.used) >= FORGET_AFTER; // too old
        (stale && !busy).then(|| { // never in the middle of a task
            self.state = State::Idle; // forgotten
            Said::Note("Workflow draft discarded.".into()) // say so
        })
    }
}

#[cfg(test)]
mod learner_tests {
    use super::*; // the code above

    #[test]
    fn learn_review_save() {
        let directory = std::env::temp_dir().join(format!("islet-lesson-{}", std::process::id())); // a test folder
        std::fs::create_dir_all(&directory).unwrap(); // make it
        let mut learner = Learner::default(); // nothing learned
        assert_eq!(learner.manage(&directory, "what time is it", None, false, 0), Said::NotMine); // ordinary
        assert!(matches!(learner.manage(&directory, "learn workflow down", None, false, 0), Said::Reply(_))); // starts
        learner.learned(&[json!({"action": "scroll", "dy": 300})], 1); // one action
        let Said::Draft(draft, editor, _) = learner.manage(&directory, "review workflow", None, false, 2) else { panic!() };
        assert_eq!(learner.manage(&directory, &draft, None, false, 3), Said::Ignored); // not from the draft box
        assert!(matches!(learner.manage(&directory, &draft, Some(editor), false, 4), Said::Done(_))); // saved
        std::fs::remove_dir_all(&directory).unwrap(); // tidy up
    }

    #[test]
    fn an_unused_lesson_is_forgotten() {
        let mut learner = Learner::default(); // nothing learned
        learner.manage(std::path::Path::new("."), "learn workflow x", None, false, 0); // starts
        assert_eq!(learner.tick(false, FORGET_AFTER - 1), None); // still fresh
        assert!(learner.tick(false, FORGET_AFTER).is_some()); // gone
    }
}

#[cfg(test)] // only built when testing
mod tests {
    use super::*; // everything above

    #[test]
    fn commands() {
        assert_eq!(learning_command("learn workflow My Search."), Some(Learning::Learn("my-search".into())));
        assert_eq!(learning_command("cancel workflow"), Some(Learning::Cancel));
        assert_eq!(learning_command("learn workflows"), Some(Learning::Invalid));
        assert_eq!(learning_command("open chrome"), None);
    }

    #[test]
    fn lesson_keeps_no_private_text() {
        let mut lesson = Lesson::new("a");
        lesson.add(&[json!({"action": "type", "text": "secret"}), json!({"action": "scroll", "dy": -600})]);
        assert_eq!(lesson.draft().unwrap(), r#"save workflow a ["type {{text}}","scroll up 600"]"#);
        lesson.add(&[json!({"action": "press", "text": "7"})]); // cannot be kept
        assert!(lesson.draft().is_none());
    }
}
