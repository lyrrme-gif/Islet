// skynumbersrun.rs: "show numbers" and "click 7" on the real screen. One thread keeps the numbers and their safety
// check alive between the two commands. Only used when Settings > Engine > "Screen tasks" is On.

use std::sync::atomic::{AtomicBool, Ordering}; // are numbers showing?
use std::sync::mpsc::{channel, Sender}; // talking to the thread
use std::sync::{Arc, Mutex}; // shared pieces
use std::time::{Duration, Instant}; // the clock
use serde_json::json; // events
use tauri::{AppHandle, Emitter, Manager}; // events and the window's scale
use windows::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_CXSCREEN, SM_CYSCREEN}; // screen size

use crate::skyguard::Rect; // a place on the screen
use crate::skyguardclass::{Desk, Guard, Review, STOPPED}; // the safety check
use crate::skynumbers::{number_command, Badges, Choice, Numbers, Ran}; // the rules
use crate::skyreal::{Host, RealControls}; // the real calls

type Job = (Choice, Review, Sender<Result<String, String>>); // what to do, how careful, where to answer
static THREAD: Mutex<Option<Sender<Job>>> = Mutex::new(None); // the one thread
static SHOWN: AtomicBool = AtomicBool::new(false); // numbers are on the screen

// Is this about numbers? Asked before the words go to a model.
pub fn command(text: &str) -> Option<Choice> {
    number_command(text, SHOWN.load(Ordering::Relaxed), "auto")
}

// The window that draws the numbers.
struct Page {
    app: AppHandle, // to send events
    started: Instant, // the clock starts here
}

impl Badges for Page {
    fn size(&mut self) -> (f64, f64) {
        // The page measures in its own pixels: screen dots divided by the Windows scale.
        let scale = self.app.get_webview_window("main").and_then(|w| w.scale_factor().ok()).unwrap_or(1.0);
        let (w, h) = unsafe { (GetSystemMetrics(SM_CXSCREEN) as f64, GetSystemMetrics(SM_CYSCREEN) as f64) };
        (w / scale, h / scale)
    }
    fn show(&mut self, places: &[(i64, i64, usize)]) {
        SHOWN.store(true, Ordering::Relaxed);
        let _ = self.app.emit("number-badges", places); // draw them
    }
    fn hide(&mut self) {
        SHOWN.store(false, Ordering::Relaxed);
        let _ = self.app.emit("number-badges", json!([])); // an empty list = none
    }
    fn now(&mut self) -> u64 {
        self.started.elapsed().as_millis() as u64
    }
}

// The thread: waits for commands, and takes old numbers away.
fn serve(app: AppHandle, jobs: std::sync::mpsc::Receiver<Job>) {
    let Ok(_automation) = (unsafe { crate::screencontrols::start() }) else { return }; // Windows cannot read the screen
    let (w, h) = unsafe { (GetSystemMetrics(SM_CXSCREEN) as f64, GetSystemMetrics(SM_CYSCREEN) as f64) };
    let screen = Rect { x: 0.0, y: 0.0, w, h };
    let stop = Arc::new(AtomicBool::new(false)); // Stop was pressed
    let asker = app.clone(); // for the Allow card
    let host = Host {
        ask: Box::new(move |words, danger| crate::guard::ask(&asker, words, danger)),
        island: Box::new(|| Some(Rect { x: 300.0, y: 0.0, w: 400.0, h: 250.0 })), // where the Allow card sits
        secret: Box::new(crate::skyreal::may_be_password),
    };
    let mut desk = RealControls::new(crate::skydesk::real(screen, stop.clone()), screen, host);
    let mut guard = Guard::default();
    let mut numbers = Numbers::default();
    let mut page = Page { app: app.clone(), started: Instant::now() };
    loop {
        let (choice, review, answer) = match jobs.recv_timeout(Duration::from_millis(500)) {
            Ok(job) => job,
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {
                numbers.tick(&mut page); // too old: remove
                continue;
            }
            Err(_) => return, // the app is closing
        };
        stop.store(false, Ordering::Relaxed); // a new command
        // The open island would cover the app: closed while we look or press.
        let _ = app.emit("screen-task", true);
        std::thread::sleep(Duration::from_millis(500)); // time to close
        // If the keyboard is still on Islet or the taskbar, give it back to the app now that the island is closed.
        let own = std::env::current_exe().ok().and_then(|path| path.file_name().map(|name| name.to_string_lossy().into_owned()));
        if crate::skycontrols::in_front().is_none() || crate::skycontrols::front_app() == own {
            crate::guard::focus_last_app();
            std::thread::sleep(Duration::from_millis(200)); // let it take it
        }
        let said = run(choice, review, screen, &mut numbers, &mut guard, &mut desk, &mut page);
        let _ = app.emit("screen-task", false);
        let _ = answer.send(said.map_err(str::to_string));
    }
}

// One command, and the click it may lead to.
fn run<D: Desk>(choice: Choice, review: Review, screen: Rect, numbers: &mut Numbers, guard: &mut Guard, desk: &mut RealControls<D>, page: &mut Page) -> Result<String, &'static str> {
    match numbers.run(choice, false, guard, desk, page)? {
        // Nothing found: say which program was read, so a wrong window shows at once.
        Ran::Said(words) if words.starts_with("No supported controls") => Ok(format!("{words} (Looked at: {})", crate::skycontrols::front_app().unwrap_or_else(|| "no window".to_string()))),
        Ran::Said(words) => Ok(words.to_string()),
        Ran::Click(step) => {
            if desk.stopped() {
                return Err(STOPPED);
            }
            let mut check = |_: bool| if crate::engine::stopped() { Err(STOPPED) } else { Ok(()) };
            // What comes back is a note for a model ("inspect the new image"), so the person gets a plain word.
            crate::skysend::step(guard, desk, &mut crate::skysend::RealInput, screen, &step, None, review, &mut check)?;
            crate::skylearnrun::learned(std::slice::from_ref(&step)); // for a running lesson
            Ok("Clicked.".to_string())
        }
    }
}

// Carry out one command and wait for its words.
pub fn perform(app: &AppHandle, choice: Choice, review: Review) -> Result<String, String> {
    let gone = || "Numbers are not available.".to_string();
    let (reply, answer) = channel();
    {
        let mut thread = THREAD.lock().unwrap_or_else(|e| e.into_inner());
        let job = (choice, review, reply);
        // Send to the running thread; start one the first time, or again if it ended.
        let unsent = match thread.as_ref() {
            Some(sender) => sender.send(job).err().map(|e| e.0),
            None => Some(job),
        };
        if let Some(job) = unsent {
            let (sender, jobs) = channel();
            let app = app.clone();
            std::thread::spawn(move || serve(app, jobs));
            sender.send(job).map_err(|_| gone())?;
            *thread = Some(sender);
        }
    }
    answer.recv_timeout(Duration::from_secs(120)).unwrap_or_else(|_| Err(gone()))
}
