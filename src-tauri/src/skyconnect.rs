// The first whole action through the safety check: PRESS one button. Look, pick the button, ask, check again, press, look what happened.
// Used by the tool screen_press only when Settings > Engine > "Press buttons: new checked way" is On.

use std::sync::atomic::{AtomicBool, Ordering}; // switches every thread can read
use std::sync::Arc; // a Stop flag shared with the desk
use std::time::{Duration, Instant}; // the time limit
use serde_json::json; // builds the step
use tauri::AppHandle; // to reach the Allow card
use windows::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_CXSCREEN, SM_CYSCREEN}; // the screen's size

use crate::screenpress::{find, front, matching}; // the old, checked search for a button by name
use crate::skyguard::Rect; // a place on the screen
use crate::skyguardclass::{Controls, Guard, Review, STOPPED}; // the safety check
use crate::skyreal::{Host, RealControls}; // the real calls
use crate::skysend::{Input, RealInput}; // the one sender

static ON: AtomicBool = AtomicBool::new(false); // the setting, told by the engine at each question
const LIMIT: Duration = Duration::from_secs(45); // a press never happens later than this

// The engine says whether the setting is on.
pub fn set_on(on: bool) {
    ON.store(on, Ordering::SeqCst);
}

// Is the new way switched on?
pub fn on() -> bool {
    ON.load(Ordering::SeqCst)
}

// The whole job. "ask" shows the Allow card, "input" sends, "stopped" says if the user pressed Stop.
fn job(wanted: &str, ask: Box<dyn FnMut(&str, bool) -> bool>, input: &mut impl Input, stopped: fn() -> bool) -> Result<String, String> {
    let started = Instant::now(); // for the time limit
    let fail = |_| "Windows could not use the window in front.".to_string();
    let automation = unsafe { crate::screencontrols::start() }.map_err(fail)?; // also makes places on screen true dots
    let (window, owner, _) = unsafe { front() };
    if window.is_invalid() || owner == std::process::id() {
        return Err("There is no other app's window in front.".to_string()); // Islet never presses its own buttons
    }
    // Exactly one button must have that name, in a window that could be read completely.
    let found = unsafe { find(&automation, window, wanted) }?;
    if found.is_empty() {
        return Err("No button with that name can be seen in the window in front.".to_string());
    }
    if found.len() != 1 {
        return Err(format!("{} things have that name, so nothing was pressed.", found.len()));
    }
    // The main screen, in real dots.
    let (w, h) = unsafe { (GetSystemMetrics(SM_CXSCREEN) as f64, GetSystemMetrics(SM_CYSCREEN) as f64) };
    let screen = Rect { x: 0.0, y: 0.0, w, h };
    let stop = Arc::new(AtomicBool::new(false)); // ends the desk's pauses
    let host = Host {
        ask,
        // Where the Allow card sits (top middle), so its fading picture is not taken for a change.
        island: Box::new(move || Some(Rect { x: 300.0, y: 0.0, w: 400.0, h: 250.0 })),
        secret: Box::new(crate::skyreal::may_be_password),
    };
    let mut desk = RealControls::new(crate::skydesk::real(screen, stop.clone()), screen, host);
    let mut guard = Guard::default(); // remembers only this one press
    let frame = desk.read().ok_or("The screen could not be looked at.")?; // the picture to compare with
    guard.saw(frame, None, &mut desk); // who has the keyboard now
    guard.observe(Some(frame), false, false, &mut desk); // the controls on that picture
    // The same button in the guard's own list.
    let names: Vec<String> = guard.listed().iter().map(|item| item.name.clone()).collect();
    let places = matching(&names, &found[0].name);
    if places.len() != 1 {
        return Err("That button could not be told apart on this screen, so nothing was pressed.".to_string());
    }
    let item = &guard.listed()[places[0]];
    let step = json!({ "action": "click", "x": item.x, "y": item.y });
    let name = item.name.clone();
    // Before anything is sent: still wanted, and not too late?
    let mut check = |_: bool| {
        if stopped() {
            stop.store(true, Ordering::Relaxed);
            return Err(STOPPED);
        }
        if started.elapsed() > LIMIT {
            return Err("That took too long, so nothing was pressed.");
        }
        Ok(())
    };
    // Review::All = the card every time.
    let words = crate::skysend::step(&mut guard, &mut desk, input, screen, &step, None, Review::All, &mut check).map_err(str::to_string)?;
    // The guard's words speak of a new picture, which this model never gets.
    let words = plain(words); // say it without the picture this model never gets
    Ok(format!("Pressed \"{name}\". {words}").trim_end().to_string())
}

// The guard's words, retold for a model that gets no new picture.
fn plain(words: String) -> String {
    use crate::skyguard::{CHANGED, NEARBY}; // the two answers that mean the window did change
    if words.contains(NEARBY) || words.contains(CHANGED) {
        return "The window changed after the press, so it very likely worked. Do not press it again unless the user asks.".to_string();
    }
    if words.contains("image") {
        return "No change was seen, so it is not confirmed. Do not press it again unless the user asks.".to_string(); // anything else that speaks of a picture
    }
    words // already plain
}

// What the engine tool calls. It runs on its own thread, so a hung app cannot freeze the engine.
pub fn press(app: &AppHandle, wanted: &str) -> Result<String, String> {
    let (send, receive) = std::sync::mpsc::channel();
    let (app, wanted) = (app.clone(), wanted.to_string());
    std::thread::spawn(move || {
        let ask = Box::new(move |words: &str, danger: bool| crate::guard::ask(&app, words, danger));
        let _ = send.send(job(&wanted, ask, &mut RealInput, crate::engine::stopped));
    });
    receive.recv_timeout(LIMIT).unwrap_or_else(|_| Err("The window in front did not answer in time.".to_string()))
}

// Checks run by "cargo test skyconnect".
#[cfg(test)]
mod tests {
    use super::*;

    // A change away from the button (Calculator's display) is not "nothing happened".
    #[test]
    fn a_change_elsewhere_counts() {
        assert!(plain(crate::skyguard::NEARBY.to_string()).contains("very likely worked"));
        assert!(plain(crate::skyguard::CHANGED.to_string()).contains("very likely worked"));
        assert!(plain(crate::skyguard::UNCERTAIN_CLICK.to_string()).contains("not confirmed"));
    }

    // Sends nothing: it only writes down what the sender wanted to send.
    #[derive(Default)]
    struct Fake(Vec<String>);

    impl Input for Fake {
        fn open(&mut self, _: &str) -> Result<Option<String>, &'static str> {
            Ok(None) // nothing is started
        }
        fn copy(&mut self, _: crate::skyguard::Rect) -> Result<(), &'static str> {
            Ok(()) // no picture is taken
        }
        fn click(&mut self, at: (i32, i32), _: bool, _: u32) -> Result<(), &'static str> {
            self.0.push(format!("click {at:?}"));
            Ok(())
        }
        fn point(&mut self, _: (i32, i32)) {}
        fn scroll(&mut self, _: i32) -> Result<(), &'static str> {
            Ok(())
        }
        fn keys(&mut self, _: &str) -> Result<(), &'static str> {
            Ok(())
        }
        fn text(&mut self, _: &str, _: &mut dyn FnMut() -> Result<(), &'static str>) -> Result<(), &'static str> {
            Ok(())
        }
    }

    // Live check with Calculator, the mouse is never used: cargo test skyconnect -- --ignored --nocapture
    #[test]
    #[ignore]
    fn presses_five_in_calculator() {
        let _ = std::process::Command::new("calc.exe").spawn();
        std::thread::sleep(Duration::from_secs(4));
        println!("front window: {}", unsafe { front() }.2); // says why a button may be missing
        let mut input = Fake::default();
        let no = job("Five", Box::new(|words, _| { println!("asked: {words}"); false }), &mut input, || false);
        println!("refused: {no:?}");
        let yes = job("Five", Box::new(|_, _| true), &mut input, || false);
        println!("allowed: {yes:?}");
        println!("sent: {:?}", input.0);
        assert!(no.is_err());
    }

    // Live check: a sum on Calculator, no mouse: cargo test skyconnect::tests::sum -- --ignored --nocapture
    #[test]
    #[ignore]
    fn sum_in_calculator() {
        let _ = std::process::Command::new("calc.exe").spawn();
        std::thread::sleep(Duration::from_secs(4));
        for name in ["Clear", "Seven", "Multiply by", "Eight", "Equals"] {
            let mut input = Fake::default();
            let result = job(name, Box::new(|_, _| true), &mut input, || false);
            println!("RESULT {name}: {result:?} sent {:?}", input.0);
        }
    }

    // Is Chrome still the window in front? Nothing is typed anywhere else.
    fn in_chrome() -> bool {
        crate::skycontrols::front_app().is_some_and(|app| app.eq_ignore_ascii_case("chrome.exe"))
    }

    // Live check with REAL keys into a Chrome window in front: cargo test skyconnect::tests::website -- --ignored --nocapture
    #[test]
    #[ignore]
    fn website_in_chrome() {
        unsafe { crate::screencontrols::start() }.expect("Windows automation");
        assert!(in_chrome(), "nothing typed, in front: {:?} {}", crate::skycontrols::front_app(), unsafe { front() }.2);
        let (w, h) = unsafe { (GetSystemMetrics(SM_CXSCREEN) as f64, GetSystemMetrics(SM_CYSCREEN) as f64) };
        let screen = Rect { x: 0.0, y: 0.0, w, h };
        let host = Host { ask: Box::new(|words, _| { println!("ASKED {words}"); true }), island: Box::new(|| None), secret: Box::new(crate::skyreal::may_be_password) };
        let mut desk = RealControls::new(crate::skydesk::real(screen, Default::default()), screen, host);
        let mut guard = Guard::default();
        let steps = [json!({"action": "press", "text": "ctrl+l"}), json!({"action": "type", "text": "example.com"}), json!({"action": "press", "text": "enter"})];
        for (i, step) in steps.iter().enumerate() {
            let frame = desk.read().expect("a picture");
            guard.saw(frame, None, &mut desk);
            guard.observe(Some(frame), false, false, &mut desk);
            let mut check = |_: bool| if in_chrome() { Ok(()) } else { Err(STOPPED) };
            let result = crate::skysend::step(&mut guard, &mut desk, &mut RealInput, screen, step, steps.get(i + 1), Review::All, &mut check);
            println!("RESULT {step}: {result:?}");
            if result.is_err() {
                break;
            }
            std::thread::sleep(Duration::from_millis(500));
        }
        std::thread::sleep(Duration::from_secs(3));
        println!("RESULT title: {}", unsafe { front() }.2);
    }

    // Live check with the REAL mouse on a throw-away window of our own: cargo test skyconnect::tests::mouse -- --ignored --nocapture
    #[test]
    #[ignore]
    fn mouse_on_a_test_window() {
        use windows::Win32::{Foundation::RECT, UI::WindowsAndMessaging::GetWindowRect};
        let file = std::env::temp_dir().join("islet-mouse-test.txt");
        let _ = std::fs::remove_file(&file);
        // The window writes down every button press and wheel turn it gets.
        let script = "Add-Type -AssemblyName System.Windows.Forms; $f=New-Object Windows.Forms.Form; $f.Text='IsletMouseTest'; $f.TopMost=$true; $f.Width=600; $f.Height=400; $f.StartPosition='CenterScreen'; \
            $log=\"$env:TEMP\\islet-mouse-test.txt\"; $f.add_MouseDown({ param($s,$e) Add-Content $log \"down $($e.Button) $($e.Clicks)\"; $f.BackColor=[Drawing.Color]::FromArgb((Get-Random 255),(Get-Random 255),90) }); \
            $f.add_MouseWheel({ param($s,$e) Add-Content $log \"wheel $($e.Delta)\" }); $f.add_Shown({$f.Activate()}); $t=New-Object Windows.Forms.Timer; $t.Interval=30000; $t.add_Tick({$f.Close()}); $t.Start(); [void]$f.ShowDialog()";
        let mut child = std::process::Command::new("powershell").args(["-NoProfile", "-Command", script]).spawn().unwrap();
        std::thread::sleep(Duration::from_secs(5));
        unsafe { crate::screencontrols::start() }.expect("Windows automation"); // also makes places true dots
        // Windows may leave it unfocused. It stays on top, so a click on its own title bar chooses it.
        unsafe {
            use windows::Win32::UI::WindowsAndMessaging::FindWindowW;
            let ours = FindWindowW(None, windows::core::w!("IsletMouseTest")).expect("the test window");
            let mut bar = RECT::default();
            GetWindowRect(ours, &mut bar).expect("where it is");
            crate::skyinput::click((bar.left + 150, bar.top + 12), false, 1).expect("a click on the title bar");
        }
        std::thread::sleep(Duration::from_secs(1));
        unsafe { crate::screencontrols::start() }.expect("Windows automation");
        let (window, _, title) = unsafe { front() };
        if title != "IsletMouseTest" {
            let _ = child.kill();
            panic!("RESULT in front is {title:?}, nothing clicked");
        }
        let (w, h) = unsafe { (GetSystemMetrics(SM_CXSCREEN) as f64, GetSystemMetrics(SM_CYSCREEN) as f64) };
        let mut place = RECT::default();
        unsafe { GetWindowRect(window, &mut place) }.expect("where the window is");
        let (x, y) = (((place.left + place.right) as f64 / 2.0 * 1000.0 / w).round(), ((place.top + place.bottom) as f64 / 2.0 * 1000.0 / h).round());
        let screen = Rect { x: 0.0, y: 0.0, w, h };
        let host = Host { ask: Box::new(|words, _| { println!("ASKED {words}"); true }), island: Box::new(|| None), secret: Box::new(|| true) };
        let mut desk = RealControls::new(crate::skydesk::real(screen, Default::default()), screen, host);
        let mut guard = Guard::default();
        for action in ["click", "right_click", "double_click", "scroll"] {
            let step = json!({ "action": action, "x": x, "y": y, "dy": 300 });
            let frame = desk.read().expect("a picture");
            guard.saw(frame, None, &mut desk);
            guard.observe(Some(frame), false, false, &mut desk);
            let mut check = |_: bool| if unsafe { front() }.2 == "IsletMouseTest" { Ok(()) } else { Err(STOPPED) };
            let result = crate::skysend::step(&mut guard, &mut desk, &mut RealInput, screen, &step, None, Review::All, &mut check);
            println!("RESULT {action}: {result:?}");
            std::thread::sleep(Duration::from_millis(800));
        }
        println!("RESULT window got: {:?}", std::fs::read_to_string(&file).unwrap_or_default().lines().collect::<Vec<_>>());
        let _ = child.kill();
        let _ = std::fs::remove_file(&file);
    }
}
