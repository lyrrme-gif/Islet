// enginepage.rs: TOOLS THAT LIVE IN THE PAGE (task 139, step P1).
// Some things the engine can do are not done by Rust but by the island's page, because the page owns the data and the pop-ups: the timer, the to-do list, the calendar, the clipboard cards, the wallpaper tab ... This file is the BRIDGE: when the model asks for such a tool, Rust sends the page the event "engine-page-tool" (an id, the tool's name and its arguments), the page does the work, shows its small island output (a chip like "Timer set") and answers with the command engine_page_result. Rust waits for that answer for a few seconds, so the model still gets a normal result sentence.
// New page tools are added in two places only: the table PAGE_DEFS below (name, description for the model, schema) and a registerEngineAction call in the page (src/engineActions.ts).

// JSON values and the json! macro.
use serde_json::{json, Value};
// A counter and a pipe between threads (the page's answer travels through the pipe).
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{mpsc, Mutex, OnceLock};
// Lengths of time.
use std::time::Duration;
// AppHandle points at the running app; Emitter sends events to the page.
use tauri::{AppHandle, Emitter};
// What the model is shown about a tool, and the result sentence of a tool.
use crate::engineapi::ToolSpec;
use crate::enginetools::Outcome;

// How long Rust waits for the page's answer (seconds). The page answers in a blink, so this is only a safety net.
const WAIT_SECONDS: u64 = 6;

// How long Rust waits for one tool's answer, in seconds: slow tools (listening to the PC's sound) wait longer than the quick ones.
fn wait_for(name: &str) -> u64 {
    match name {
        // Shazam records up to 12 seconds and then asks the network.
        "shazam_identify" => 30,
        // Starting a recording may have to open OBS first (the page itself waits up to 15 seconds for it).
        "record_control" => 20,
        _ => WAIT_SECONDS,
    }
}

// One row of the page tool table: name, description for the model (it says WHEN to use the tool) and the arguments as a JSON schema.
pub struct PageDef {
    pub name: &'static str,
    pub description: &'static str,
    pub schema: &'static str,
}

// All the tools that live in the page. Each step of task 139 adds its rows here.
pub const PAGE_DEFS: &[PageDef] = &[
    // ---- summarize what is playing (src/engineTools/listen.ts) ----
    PageDef {
        name: "listen_summary",
        description: "Listen to what the PC is PLAYING and summarize it on a card (\"summarize what I'm hearing\", \"recap this video for 2 minutes\"). action start begins, finish ends early and summarizes, cancel drops it. It works in the background: after calling it say nothing more.",
        schema: r#"{"type":"object","properties":{"action":{"type":"string","enum":["start","finish","cancel"]},"seconds":{"type":"number","description":"How long to listen, only if the user said."}},"required":["action"]}"#,
    },
    // ---- PC stats and speed test (src/engineTools/stats.ts) ----
    PageDef {
        name: "pc_stats",
        description: "How the PC is doing: processor, memory, time since start (\"how is my PC\", \"show my stats\"). For disk space use disk_space, for the battery use battery.",
        schema: r#"{"type":"object","properties":{}}"#,
    },
    PageDef {
        name: "speed_test",
        description: "Test the internet speed (\"run a speed test\"). action cancel stops it. It works in the background and shows a card: after calling it say nothing more.",
        schema: r#"{"type":"object","properties":{"action":{"type":"string","enum":["start","cancel"]}}}"#,
    },
    PageDef {
        name: "disk_space",
        description: "Used and free space of each drive, shown on the island (\"how much space is left\", \"is my disk full\").",
        schema: r#"{"type":"object","properties":{}}"#,
    },
    PageDef {
        name: "battery",
        description: "The battery charge, plugged in or not, shown on the island (\"what is my battery\").",
        schema: r#"{"type":"object","properties":{}}"#,
    },
    PageDef {
        name: "prayer_times",
        description: "Prayer times of today and the countdown to the next one, shown on the island (\"when is the next prayer\", \"when is maghrib\").",
        schema: r#"{"type":"object","properties":{}}"#,
    },
    PageDef {
        name: "network_speed",
        description: "Live download and upload speed of this PC right now, drawn as graphs on the island (\"show my network speed\"). Not an internet speed test.",
        schema: r#"{"type":"object","properties":{}}"#,
    },
    PageDef {
        name: "top_apps",
        description: "The apps using the most CPU and GPU right now, shown on the island (\"what is using my processor\", \"why is my PC slow\").",
        schema: r#"{"type":"object","properties":{}}"#,
    },
    // ---- memory (src/engineTools/memory.ts) ----
    PageDef {
        name: "memory_remember",
        description: "Save one fact about the user for later (\"remember that my sister is called Sara\"). Only when the user asks you to remember it. Write it as one short sentence.",
        schema: r#"{"type":"object","properties":{"text":{"type":"string","description":"The fact, one short sentence."}},"required":["text"]}"#,
    },
    PageDef {
        name: "memory_list",
        description: "Read out what is remembered about the user (\"what do you remember about me\").",
        schema: r#"{"type":"object","properties":{}}"#,
    },
    PageDef {
        name: "memory_forget",
        description: "Forget one remembered fact (\"forget what I said about my sister\").",
        schema: r#"{"type":"object","properties":{"about":{"type":"string","description":"Words of the fact to forget."}},"required":["about"]}"#,
    },
    // ---- translation card (src/engineTools/translate.ts) ----
    PageDef {
        name: "translate",
        description: "Show a translation as a card on the island. Translate the words YOURSELF first (fix speech-recognition mistakes, keep the meaning and tone), then call this with the original text and the finished translation. Use it for \"translate X to French\", \"how do you say X in Spanish\", \"what does X mean\" (translate into the user's language). For \"translate what I copied\" call clipboard_read first; for \"translate what I selected / highlighted\" call selected_text first. Never answer with the translation in words as well.",
        schema: r#"{"type":"object","properties":{"text":{"type":"string","description":"The original text."},"translation":{"type":"string","description":"The finished translation, nothing else."},"from":{"type":"string","description":"English name of the original language, like French. Leave empty when unsure."},"to":{"type":"string","description":"English name of the target language, like Arabic."}},"required":["text","translation","to"]}"#,
    },
    PageDef {
        name: "translate_mode",
        description: "Start or stop INTERPRETER mode (\"translation mode Arabic and English\", \"interpret between French and English\", \"stop translating\"). While on, every sentence the user says is translated into the other language with the translate tool. Leave a and b empty when the user names no languages.",
        schema: r#"{"type":"object","properties":{"action":{"type":"string","enum":["start","stop"]},"a":{"type":"string","description":"First language, English name."},"b":{"type":"string","description":"Second language, English name."}},"required":["action"]}"#,
    },
    // ---- search result cards (src/engineTools/search.ts) ----
    PageDef {
        name: "search_cards",
        description: "Show search results as cards on the island. kind: youtube (videos), movies (films and series), web (everything else).",
        schema: r#"{"type":"object","properties":{"kind":{"type":"string","enum":["youtube","movies","web"]},"query":{"type":"string"}},"required":["kind","query"]}"#,
    },
    PageDef {
        name: "open_result",
        description: "Open result number N of the cards on screen (\"play the second one\").",
        schema: r#"{"type":"object","properties":{"number":{"type":"integer"}},"required":["number"]}"#,
    },    // ---- P2: timers, stopwatch / pomodoro, alarms, reminders (src/engineTools/time.ts) ----
    PageDef {
        name: "timer_set",
        description: "Start a countdown timer NOW (\"timer for 10 minutes\", \"set a 30 second timer\"). Replaces a timer that already runs.",
        schema: r#"{"type":"object","properties":{"minutes":{"type":"number","description":"Minutes (can be 0 or fractional)."},"seconds":{"type":"number","description":"Extra seconds."},"label":{"type":"string","description":"Optional short name, like pasta."}}}"#,
    },
    PageDef {
        name: "timer_control",
        description: "Control or read the island's timer, pomodoro or stopwatch: start, pause, resume, stop it, or ask how much time is left (status). Use for \"pause the timer\", \"start the stopwatch\", \"start a pomodoro\", \"how long is left\".",
        schema: r#"{"type":"object","properties":{"mode":{"type":"string","enum":["timer","pomodoro","stopwatch"],"description":"Which one (timer when not said)."},"action":{"type":"string","enum":["start","pause","resume","stop","status"]}},"required":["action"]}"#,
    },
    PageDef {
        name: "reminder_set",
        description: "Set an alarm or a reminder that pops up on the island at a time (\"remind me to call mum at 6\", \"wake me at 7\", \"remind me in 20 minutes\"). For an alarm leave text empty or use \"Wake up\". Give EITHER in_minutes OR when.",
        schema: r#"{"type":"object","properties":{"text":{"type":"string","description":"What to remind. Short."},"in_minutes":{"type":"number","description":"Minutes from now."},"when":{"type":"string","description":"Local date and time as YYYY-MM-DD HH:MM (24 hour), or only HH:MM for the next time the clock shows it. Work it out from the current time you were given."}}}"#,
    },
    // ---- P4: Shazam by voice (src/engineTools/shazam.ts) ----
    PageDef {
        name: "shazam_identify",
        description: "Find out which song is playing on this PC (\"what song is this\", \"shazam this\", \"what is playing\"). It listens for several seconds, then you get the title and artist. Say the answer in one short sentence.",
        schema: r#"{"type":"object","properties":{}}"#,
    },
    // ---- P5: calendar (src/engineTools/calendar.ts) ----
    PageDef {
        name: "event_add",
        description: "Put an event in the calendar (\"dentist on Friday at 3\", \"birthday party on 2026-12-30\"). Work out the date from the current time you were given. Use a whole-day date when no time is said.",
        schema: r#"{"type":"object","properties":{"title":{"type":"string","description":"Short title."},"when":{"type":"string","description":"YYYY-MM-DD HH:MM (24 hour, local) for a timed event, or YYYY-MM-DD for a whole day."},"duration_minutes":{"type":"number","description":"Length, default 60."},"remind_minutes_before":{"type":"number","description":"Optional: also pop up a reminder this many minutes before."}},"required":["title","when"]}"#,
    },
    PageDef {
        name: "event_list",
        description: "Read what is planned in the calendar (\"what is on today\", \"what do I have this week\"). Give the first day and how many days.",
        schema: r#"{"type":"object","properties":{"from":{"type":"string","description":"First day as YYYY-MM-DD. Today when left out."},"days":{"type":"number","description":"How many days to cover, default 1."}}}"#,
    },
    PageDef {
        name: "event_remove",
        description: "Delete an event from the calendar (\"cancel the dentist\").",
        schema: r#"{"type":"object","properties":{"title":{"type":"string","description":"Words of the event's title."}},"required":["title"]}"#,
    },
    // ---- P6: clipboard (src/engineTools/clipboard.ts). Translate / summarize / fix = clipboard_read, the model does the work, clipboard_write. ----
    PageDef {
        name: "clipboard_read",
        description: "Read the text the user last copied (\"what did I copy\", \"translate this\", \"summarize what I copied\", \"fix this text\"). For translating, summarizing or fixing: call this first, do the work yourself, then call clipboard_write with the result.",
        schema: r#"{"type":"object","properties":{}}"#,
    },
    PageDef {
        name: "clipboard_write",
        description: "Put a text on the clipboard so the user can paste it with Ctrl+V (a translation, a summary, a fixed text, or any text they asked to copy). Give the complete final text, nothing else.",
        schema: r#"{"type":"object","properties":{"text":{"type":"string","description":"The exact text to put on the clipboard."}},"required":["text"]}"#,
    },
    // ---- P7: recording with OBS (src/engineTools/record.ts) ----
    PageDef {
        name: "record_control",
        description: "Control the screen recording in OBS Studio: start, stop, pause, resume it, or ask how long it has been recording (status). Use for \"start recording\", \"stop recording\", \"pause the recording\", \"am I recording\". Starting opens OBS by itself when it is off.",
        schema: r#"{"type":"object","properties":{"action":{"type":"string","enum":["start","stop","pause","resume","status"]}},"required":["action"]}"#,
    },
    // ---- P8: wallpaper (src/engineTools/wallpaper.ts) ----
    PageDef {
        name: "wallpaper_control",
        description: "Change the desktop wallpaper: next, previous or a random one from the user's wallpaper folder, or stop the live (video) wallpaper. Use for \"next wallpaper\", \"change my wallpaper\", \"random wallpaper\", \"go back\", \"turn off the live wallpaper\".",
        schema: r#"{"type":"object","properties":{"action":{"type":"string","enum":["next","previous","random","stop"]},"kind":{"type":"string","enum":["video","picture"],"description":"Only when the user says live / video wallpaper or picture wallpaper. Leave out otherwise."}},"required":["action"]}"#,
    },
    // ---- P9: the island itself (src/engineTools/island.ts) ----
    PageDef {
        name: "island_control",
        description: "Open or close the island, and optionally show one of its tabs (\"open the island\", \"close the island\", \"show my clipboard\", \"open the timer tab\", \"go to the to-do list tab\"). Naming a tab opens the island on it.",
        schema: r#"{"type":"object","properties":{"action":{"type":"string","enum":["open","close"],"description":"Open when a tab is named."},"tab":{"type":"string","enum":["home","music","timer","todo","clipboard","record","controls","wallpaper"]}}}"#,
    },
    PageDef {
        name: "island_set",
        description: "Change an island setting: game mode on or off (\"turn game mode off\"), the look attached or floating (\"make the island floating\"), the idle look mini or hidden (\"hide the island when idle\").",
        schema: r#"{"type":"object","properties":{"setting":{"type":"string","enum":["game_mode","look","idle_look"]},"value":{"type":"string","description":"on / off for game_mode, attached / floating for look, mini / hidden for idle_look."}},"required":["setting","value"]}"#,
    },
    // ---- P3: to-do and lists (src/engineTools/todo.ts) ----
    PageDef {
        name: "todo_add",
        description: "Add one or several things to the to-do list or to a named list like Shopping (\"add milk and eggs to my shopping list\", \"add call the bank to my to-dos\"). Without a list name it goes on the plain to-do list.",
        schema: r#"{"type":"object","properties":{"items":{"type":"array","items":{"type":"string"},"description":"The things to add, each short. Use this for several things."},"text":{"type":"string","description":"A single thing (when there is only one)."},"list":{"type":"string","description":"List name like Shopping or Work. Leave out for the plain to-do list."}}}"#,
    },
    PageDef {
        name: "todo_done",
        description: "Tick a thing off the to-do list or a named list (\"I bought the milk\", \"mark call mum as done\"). Set done false to untick.",
        schema: r#"{"type":"object","properties":{"text":{"type":"string","description":"Words of the thing, as close to what is on the list as you can."},"list":{"type":"string","description":"List name, only if the user named one."},"done":{"type":"boolean","description":"false = untick. Default true."}},"required":["text"]}"#,
    },
    PageDef {
        name: "todo_remove",
        description: "Delete a thing from the to-do list or a named list (\"remove milk from the list\"), or clear all ticked things (clear_done true).",
        schema: r#"{"type":"object","properties":{"text":{"type":"string","description":"Words of the thing to delete."},"list":{"type":"string","description":"List name, only if the user named one."},"clear_done":{"type":"boolean","description":"true = delete all ticked things instead."}}}"#,
    },
    PageDef {
        name: "todo_list",
        description: "Read out what is still open on the to-do list or a named list (\"what is on my shopping list\", \"what do I have to do\").",
        schema: r#"{"type":"object","properties":{"list":{"type":"string","description":"List name. Leave out for every open thing."}}}"#,
    },
    // ---- P10: volume of one app (src/engineTools/appvolume.ts, Rust in appvolume.rs) ----
    PageDef {
        name: "app_volume",
        description: "Set, change or mute the volume of ONE app only, not the whole PC (\"turn Spotify down to 30\", \"mute Chrome\", \"unmute Discord\", \"make YouTube louder\"). Give app plus percent (exact), or change (+ or - percent), or muted. With no app it lists the apps that make sound. Use volume_set for the whole PC volume instead.",
        schema: r#"{"type":"object","properties":{"app":{"type":"string","description":"The app's name as people say it: Spotify, Chrome, Discord, Edge, Firefox, VLC."},"percent":{"type":"number","description":"Exact volume 0 to 100."},"change":{"type":"number","description":"Move the volume by this many percent (negative = quieter)."},"muted":{"type":"boolean","description":"true = mute the app, false = unmute it."}}}"#,
    },
    // ---- P11: weather and quick math (src/engineTools/weather.ts, math.ts) ----
    PageDef {
        name: "weather_get",
        description: "Get the weather now, today or tomorrow (\"what is the weather\", \"will it rain tomorrow\", \"how hot is it in Paris\"). Leave city out to use the user's own city. Say the answer in one short sentence.",
        schema: r#"{"type":"object","properties":{"city":{"type":"string","description":"City name. Leave out for the user's own city."},"day":{"type":"string","enum":["today","tomorrow"],"description":"today by default."}}}"#,
    },
    PageDef {
        name: "calculate",
        description: "Work out any arithmetic exactly (percent, tips, splits, roots, powers, unit factors). ALWAYS use this instead of calculating in your head. But NOT when the user wants it done in an app (\"in Calculator\"): then use screen_task, or screen_press for each button; if you were given neither tool, say that screen tasks are off under Settings > Engine > Brain. If a tool you do have failed, that is NOT the same: tell the user its error, and do not work the sum out here instead. Write the sum with numbers and + - * / ^ % ( ) and sqrt abs round floor ceil log ln sin cos tan pi, e.g. \"18% of 240\" or \"(52.5 + 18) / 3\".",
        schema: r#"{"type":"object","properties":{"expression":{"type":"string","description":"The sum to work out."}},"required":["expression"]}"#,
    },
    // ---- P12: windows and desktop control (src/engineTools/windows.ts, Rust in windowsctl.rs) ----
    PageDef {
        name: "windows_control",
        description: "Move the window in front or the desktop: minimize / maximize / restore it, snap it to the left or right half, show the desktop, lock the PC, open the screenshot bar, open task view (\"minimize this\", \"snap it right\", \"lock my computer\", \"take a screenshot\"). It cannot close windows.",
        schema: r#"{"type":"object","properties":{"action":{"type":"string","enum":["minimize","maximize","restore","snap_left","snap_right","show_desktop","lock","screenshot","task_view"]}},"required":["action"]}"#,
    },
    // ---- P13: the page's way back for "undo that" (hidden from the model, see specs()) ----
    PageDef {
        name: "undo_page",
        description: "Internal.",
        schema: r#"{"type":"object","properties":{}}"#,
    },
];

// The running app, remembered the first time the engine is used (so a tool can talk to the page).
static APP: OnceLock<AppHandle> = OnceLock::new();
// Counts the calls (1, 2, 3 ...), so every answer finds its question.
static NEXT_ID: AtomicU64 = AtomicU64::new(0);
// The calls that wait for an answer: the call's number and the pipe to answer through.
static WAITING: Mutex<Vec<(u64, mpsc::Sender<Outcome>)>> = Mutex::new(Vec::new());

// Takes the waiting list even if a thread once crashed while holding it.
fn waiting() -> std::sync::MutexGuard<'static, Vec<(u64, mpsc::Sender<Outcome>)>> {
    WAITING.lock().unwrap_or_else(|e| e.into_inner())
}

// Remember the app (does nothing after the first time).
pub fn set_app(app: &AppHandle) {
    let _ = APP.set(app.clone());
}

// Is this a tool of the page?
pub fn has(name: &str) -> bool {
    PAGE_DEFS.iter().any(|d| d.name == name)
}

// The page tools in the shape the model wants.
pub fn specs() -> Vec<ToolSpec> {
    PAGE_DEFS
        .iter()
        // undo_page is only called by "undo that" (engineundo.rs), never chosen by the model.
        .filter(|d| d.name != "undo_page")
        .map(|d| ToolSpec { name: d.name.to_string(), description: d.description.to_string(), params: serde_json::from_str(d.schema).unwrap_or_else(|_| json!({ "type": "object", "properties": {} })) })
        .collect()
}

// Ask the page to run a tool and wait for its answer. Always gives back a sentence (a failure sentence when the page does not answer).
pub fn call(name: &str, args: &Value) -> Outcome {
    // Without the app there is nobody to ask.
    let Some(app) = APP.get() else {
        return Outcome { ok: false, text: "The island page is not ready.".to_string() };
    };
    // A number for this call, and the pipe for the answer.
    let id = NEXT_ID.fetch_add(1, Ordering::SeqCst) + 1;
    let (tx, rx) = mpsc::channel();
    // Now the answer may arrive.
    waiting().push((id, tx));
    // Send the call to the page.
    if app.emit("engine-page-tool", json!({ "id": id, "name": name, "args": args })).is_err() {
        waiting().retain(|(i, _)| *i != id);
        return Outcome { ok: false, text: "The island page could not be reached.".to_string() };
    }
    // Wait for the answer (or the time limit).
    let got = rx.recv_timeout(Duration::from_secs(wait_for(name)));
    // Nobody waits any more.
    waiting().retain(|(i, _)| *i != id);
    match got {
        Ok(outcome) => outcome,
        Err(_) => Outcome { ok: false, text: "The island did not answer in time.".to_string() },
    }
}

// Hand an answer to the call that waits for it. Gives back false when nobody waits (too late, or a wrong number).
fn deliver(id: u64, outcome: Outcome) -> bool {
    // Find the waiting call.
    let guard = waiting();
    match guard.iter().find(|(i, _)| *i == id) {
        // Send the answer through its pipe.
        Some((_, tx)) => tx.send(outcome).is_ok(),
        None => false,
    }
}

// The page's answer to a call: did it work, and a short sentence for the model.
#[tauri::command]
pub fn engine_page_result(id: u64, ok: bool, text: String) {
    // Keep the sentence short (the model reads it).
    let text: String = text.chars().take(400).collect();
    deliver(id, Outcome { ok, text });
}

#[cfg(test)]
mod tests {
    // Use everything above.
    use super::*;

    // An answer reaches the call that waits for it, and only that one.
    #[test]
    fn answer_finds_its_call() {
        // A call that waits with number 9001.
        let (tx, rx) = mpsc::channel();
        waiting().push((9001, tx));
        // A wrong number finds nobody.
        assert!(!deliver(9002, Outcome { ok: true, text: "x".to_string() }));
        // The right number arrives.
        assert!(deliver(9001, Outcome { ok: true, text: "Timer set.".to_string() }));
        assert_eq!(rx.recv().unwrap().text, "Timer set.");
        // Tidy up.
        waiting().retain(|(i, _)| *i != 9001);
    }

    // Without the app a call fails politely instead of waiting.
    #[test]
    fn call_without_app_fails() {
        // (In the tests nobody ever sets the app.)
        let outcome = call("anything", &json!({}));
        assert!(!outcome.ok);
    }

    // A slow tool waits longer than the quick ones.
    #[test]
    fn slow_tools_wait_longer() {
        assert!(wait_for("shazam_identify") > wait_for("timer_set"));
        // Starting a recording may have to open OBS, so it waits longer than a quick tool too.
        assert!(wait_for("record_control") > wait_for("timer_set"));
    }

    // Every page tool has a schema that parses and a name that is not used twice.
    #[test]
    fn page_table_is_sound() {
        let mut names: Vec<&str> = PAGE_DEFS.iter().map(|d| d.name).collect();
        names.sort();
        let count = names.len();
        names.dedup();
        assert_eq!(names.len(), count);
        for d in PAGE_DEFS {
            let schema: Value = serde_json::from_str(d.schema).expect(d.name);
            assert_eq!(schema["type"], "object", "{}", d.name);
        }
    }
}