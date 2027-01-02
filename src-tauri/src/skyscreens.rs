// Which monitor a screen task looks at: the one with the app you work in. The idea is Opensky's followScreen
// (app/main.js, MIT, see THIRD_PARTY.md). Places are real screen dots; a second monitor may start below zero.

use crate::skyguard::Rect; // a place on the screen
use windows::Win32::Foundation::{HWND, POINT}; // a window and a dot
use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, MonitorFromPoint, MonitorFromWindow, HMONITOR, MONITORINFO, MONITOR_DEFAULTTONEAREST}; // monitors
use windows::Win32::UI::WindowsAndMessaging::GetCursorPos; // where the pointer is

// The whole area of one monitor. None = Windows cannot say (unplugged).
fn area(monitor: HMONITOR) -> Option<Rect> {
    let mut info = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
    unsafe { GetMonitorInfoW(monitor, &mut info) }.as_bool().then(|| {
        let r = info.rcMonitor;
        Rect { x: r.left as f64, y: r.top as f64, w: (r.right - r.left) as f64, h: (r.bottom - r.top) as f64 }
    })
}

// The monitor a window is on.
pub fn of_window(window: HWND) -> Option<Rect> {
    area(unsafe { MonitorFromWindow(window, MONITOR_DEFAULTTONEAREST) })
}

// Is there still a monitor exactly like this one? No = it changed size, moved or was unplugged.
pub fn still_there(screen: Rect) -> bool {
    let middle = POINT { x: (screen.x + screen.w / 2.0) as i32, y: (screen.y + screen.h / 2.0) as i32 };
    let now = area(unsafe { MonitorFromPoint(middle, MONITOR_DEFAULTTONEAREST) });
    now.is_some_and(|now| same(now, screen))
}

// The same monitor area?
pub fn same(a: Rect, b: Rect) -> bool {
    (a.x, a.y, a.w, a.h) == (b.x, b.y, b.w, b.h)
}

// The monitor to work on: the last app that was not Islet, else where the pointer is.
pub fn work() -> Option<Rect> {
    crate::guard::last_app().and_then(of_window).or_else(|| {
        let mut dot = POINT::default();
        unsafe { GetCursorPos(&mut dot) }.ok()?;
        area(unsafe { MonitorFromPoint(dot, MONITOR_DEFAULTTONEAREST) })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    // Live check (prints only sizes): cargo test skyscreens -- --ignored --nocapture
    #[test]
    #[ignore]
    fn shows_the_work_screen() {
        let screen = work().expect("a screen");
        println!("work screen: {} x {} at {}, {}", screen.w, screen.h, screen.x, screen.y);
        assert!(still_there(screen));
    }
}
