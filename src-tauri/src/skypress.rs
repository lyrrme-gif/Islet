// The two calls of the safety check's "Controls" that DO something: press a button, and move the pointer back.
// Ported from Opensky (app/windows-helper.cs Press, app/main.js putBack), MIT, see THIRD_PARTY.md.
// Only the safety check may call these, after it has passed the step.
#![allow(dead_code)] // not used by the engine yet

use crate::skycontrols::find; // the very same control, looked up again
use crate::skyguardclass::Press; // what the safety check wants to hear back
use crate::skymap::Item; // one control of the list
use std::sync::mpsc::{channel, RecvTimeoutError}; // talking to the pressing thread
use std::time::{Duration, Instant}; // time limits
use windows::Win32::Foundation::POINT; // a point on the screen
use windows::Win32::UI::Accessibility::{IUIAutomationInvokePattern, UIA_InvokePatternId}; // "press this"
use windows::Win32::UI::WindowsAndMessaging::{GetCursorPos, SetCursorPos}; // the pointer

const LOOK: Duration = Duration::from_millis(35); // how often the check runs while waiting (Opensky's pace)
const FINDING: Duration = Duration::from_secs(5); // the longest wait before anything is sent
const ANSWER: Duration = Duration::from_secs(3); // the longest wait for the app after sending

// What the pressing thread says.
enum Say {
    Ready,         // found it: may I press?
    Answer(Press), // finished
}

// Press the control without the pointer. "still" runs just before and all the while: an Err from it ends the job.
// The press happens on its own thread, because an app may only answer once the dialog it opened is closed.
pub fn press(item: &Item, still: &mut dyn FnMut() -> Result<(), &'static str>) -> Result<Press, &'static str> {
    let (say, hear) = channel();
    let (go, gone) = channel::<()>();
    let target = item.clone();
    std::thread::spawn(move || unsafe {
        let done = |press| {
            let _ = say.send(Say::Answer(press));
        };
        let Some(element) = find(&target) else { return done(Press::Changed) };
        // Only a button that can be pressed directly. The rest needs the real pointer.
        let button = target.control["role"] == "button";
        let Ok(click) = element.GetCurrentPatternAs::<IUIAutomationInvokePattern>(UIA_InvokePatternId) else { return done(Press::Pointer) };
        if !button {
            return done(Press::Pointer);
        }
        if !element.CurrentIsEnabled().is_ok_and(|on| on.as_bool()) {
            return done(Press::Unsent);
        }
        // Wait for the yes. If the caller gave up, the line is closed and nothing is pressed.
        if say.send(Say::Ready).is_err() || gone.recv().is_err() {
            return;
        }
        done(if click.Invoke().is_ok() { Press::Done } else { Press::Unknown });
    });
    let mut sent = false; // has the press been allowed to go?
    let mut until = Instant::now() + FINDING;
    loop {
        still()?;
        match hear.recv_timeout(LOOK) {
            Ok(Say::Ready) => {
                still()?; // the very last look
                sent = go.send(()).is_ok();
                until = Instant::now() + ANSWER;
            }
            Ok(Say::Answer(press)) => return Ok(press),
            Err(RecvTimeoutError::Timeout) if Instant::now() < until => {}
            // No answer. After sending, nobody knows whether it was pressed.
            Err(_) => return Ok(if sent { Press::Unknown } else { Press::Unsent }),
        }
    }
}

// The shared pointer goes back to where it was in the picture. False = it is there already, or Windows refused.
pub fn put_back(place: (f64, f64)) -> bool {
    let (x, y) = (place.0.round() as i32, place.1.round() as i32);
    let mut now = POINT::default();
    unsafe {
        if GetCursorPos(&mut now).is_ok() && (now.x, now.y) == (x, y) {
            return false;
        }
        SetCursorPos(x, y).is_ok()
    }
}

// Checks run by "cargo test skypress".
#[cfg(test)]
mod tests {
    use super::*;
    use crate::skyguard::Rect;

    // Live check, presses "Five" in Calculator: cargo test skypress -- --ignored --nocapture
    #[test]
    #[ignore]
    fn presses_five_in_calculator() {
        let _ = std::process::Command::new("calc.exe").spawn();
        std::thread::sleep(Duration::from_secs(4));
        let items = crate::skycontrols::list(Rect { x: -10000.0, y: -10000.0, w: 20000.0, h: 20000.0 }, false);
        let five = items.iter().find(|i| i.name == "Five").expect("no Five button");
        println!("stopped first: {:?}", press(five, &mut || Err("stop")).err());
        println!("pressed: {:?}", press(five, &mut || Ok(())));
    }
}
