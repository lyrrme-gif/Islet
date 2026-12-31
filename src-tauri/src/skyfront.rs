// Which app is in front, ported from app/controls/front.js (MIT). It stays on this computer.
// Not used by the engine yet. Left out: the Mac parts (AppKit, naming and bringing forward
// Mac windows). On Windows the caller says how to bring an app forward.

use windows::core::PWSTR; // a text box Windows writes into
use windows::Win32::Foundation::CloseHandle; // gives a handle back
use windows::Win32::System::Threading::{OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION}; // a program's file
use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId}; // the window in front

/// The app in front: its file name ("chrome.exe"), its short name and its process number.
#[derive(Debug, Clone, PartialEq)]
pub struct App {
    pub id: String,   // the file name
    pub name: String, // without ".exe"
    pub pid: u32,     // the program's number
}

// The last part of a path, and the name without ".exe".
fn named(path: &str, pid: u32) -> Option<App> {
    let id = path.rsplit('\\').next().filter(|id| !id.is_empty())?; // the file name
    let cut = id.len().checked_sub(4).filter(|at| id.get(*at..).is_some_and(|end| end.eq_ignore_ascii_case(".exe"))); // where ".exe" starts
    Some(App { id: id.to_string(), name: cut.map_or(id, |at| &id[..at]).to_string(), pid })
}

/// None means unknown. The caller asks first then.
pub fn front_app() -> Option<App> {
    // SAFETY: the handle is ours and closed here; the box is as long as we say.
    unsafe {
        let window = GetForegroundWindow(); // the window in front
        if window.is_invalid() {
            return None;
        }
        let mut pid = 0u32; // whose it is
        GetWindowThreadProcessId(window, Some(&mut pid));
        if pid == 0 {
            return None;
        }
        let program = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?; // only to read its file name
        let mut path = [0u16; 1024]; // room for the path
        let mut size = path.len() as u32;
        let found = QueryFullProcessImageNameW(program, PROCESS_NAME_WIN32, PWSTR(path.as_mut_ptr()), &mut size).is_ok();
        let _ = CloseHandle(program);
        if !found {
            return None;
        }
        named(&String::from_utf16_lossy(&path[..size as usize]), pid)
    }
}

/// An app that is busy can fail to name its window for a moment (the answer then ends
/// in ":0"). That does not mean another window took over, so ask again briefly.
pub fn settled_window(mut read: impl FnMut() -> Option<String>, expected: &str, mut wait: impl FnMut(u64)) -> Option<String> {
    let mut now = read(); // the first answer
    for _ in 0..6 {
        if !now.as_deref().is_some_and(|n| n.ends_with(":0") && n != expected) {
            break;
        }
        wait(50); // milliseconds
        now = read();
    }
    now
}

/// The last app that was in front and was not us.
pub struct LastApp {
    own: u32,             // our own process number
    pub pid: Option<u32>, // the other app's
}

impl LastApp {
    pub fn new(own: u32) -> Self {
        LastApp { own, pid: None }
    }

    /// Remember who is in front, unless it is us.
    pub fn look(&mut self, front: Option<u32>) {
        if let Some(pid) = front.filter(|pid| *pid != self.own && *pid != 0) {
            self.pid = Some(pid);
        }
    }

    /// True once another app has been in front `quiet` times in a row. `top` finds the app
    /// whose window is on top and is only asked if the last one is unknown or gone.
    pub fn restore(
        &mut self,
        quiet: u32,
        mut front: impl FnMut() -> Option<u32>,
        mut activate: impl FnMut(u32, bool) -> bool,
        mut top: impl FnMut() -> Option<u32>,
        mut wait: impl FnMut(u64),
        stopped: impl Fn() -> bool,
    ) -> bool {
        let (mut calm, mut asked) = (0, 0); // quiet looks in a row, and how often we asked
        for _ in 0..40 {
            if stopped() {
                break;
            }
            let ours = front() == Some(self.own); // are we in front?
            calm = if ours { 0 } else { calm + 1 };
            if calm >= quiet {
                return true;
            }
            if calm == 0 {
                let insist = asked > 2; // ask harder after three tries
                asked += 1;
                if !self.pid.is_some_and(|pid| activate(pid, insist)) {
                    self.pid = top();
                    let Some(pid) = self.pid else { return false };
                    activate(pid, insist);
                }
            }
            wait(20);
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*; // the code above

    #[test]
    fn names_the_app() {
        assert_eq!(named(r"C:\Apps\Code.EXE", 7).unwrap().name, "Code");
        assert_eq!(named(r"C:\Apps\tool", 7).unwrap().name, "tool");
        assert!(named("C:\\", 7).is_none());
    }

    #[test]
    fn asks_again_only_for_an_unnamed_window() {
        let mut answers = ["5:0", "5:0", "5:3"].into_iter();
        let got = settled_window(|| answers.next().map(String::from), "5:3", |_| {});
        assert_eq!(got.as_deref(), Some("5:3"));
    }

    #[test]
    fn gives_the_keys_back() {
        let mut last = LastApp::new(1);
        last.look(Some(9));
        last.look(Some(1)); // ourselves: not remembered
        assert_eq!(last.pid, Some(9));
        let front = std::cell::Cell::new(1u32);
        let done = last.restore(3, || Some(front.get()), |pid, _| { front.set(pid); true }, || None, |_| {}, || false);
        assert!(done);
    }
}
