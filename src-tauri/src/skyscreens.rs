// Which monitor a screen task looks at: the one with the app you work in. The idea is Opensky's followScreen
// (app/main.js, MIT, see THIRD_PARTY.md). Places are real screen dots; a second monitor may start below zero.

use crate::skyguard::Rect; // a place on the screen
use windows::Win32::Foundation::{HWND, POINT}; // a window and a dot
use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, MonitorFromPoint, MonitorFromWindow, HMONITOR, MONITORINFO, MONITOR_DEFAULTTONEAREST}; // monitors
use windows::Win32::UI::WindowsAndMessaging::{GetAncestor, GetClassNameW, GetCursorPos, GetForegroundWindow, GetWindowThreadProcessId, WindowFromPoint, GA_ROOT}; // where the pointer is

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
    front_app().or_else(crate::guard::last_app).and_then(of_window).or_else(|| {
        let mut dot = POINT::default();
        unsafe { GetCursorPos(&mut dot) }.ok()?;
        area(unsafe { MonitorFromPoint(dot, MONITOR_DEFAULTTONEAREST) })
    })
}

// The window in front, if it is another app's (not Islet, not the taskbar).
fn front_app() -> Option<HWND> {
    let window = unsafe { GetForegroundWindow() };
    let mut owner = 0u32;
    unsafe { GetWindowThreadProcessId(window, Some(&mut owner)) };
    (owner != std::process::id() && crate::skycontrols::in_front().is_some()).then_some(window)
}

// Is the pointer over nothing that scrolls: the desktop, a taskbar or Islet itself?
pub fn bare(dot: (i32, i32)) -> bool {
    let window = unsafe { GetAncestor(WindowFromPoint(POINT { x: dot.0, y: dot.1 }), GA_ROOT) };
    let (mut owner, mut name) = (0u32, [0u16; 64]);
    unsafe { GetWindowThreadProcessId(window, Some(&mut owner)) };
    let length = unsafe { GetClassNameW(window, &mut name) }.max(0) as usize;
    let class = String::from_utf16_lossy(&name[..length]);
    owner == std::process::id() || matches!(class.as_str(), "Progman" | "WorkerW" | "Shell_TrayWnd" | "Shell_SecondaryTrayWnd")
}

// Where a click or scroll without a position goes, in thousandths of the screen (Opensky's atPointer and
// adrift). A click uses the pointer. A scroll with the pointer over nothing, or on another screen, uses the
// middle of the window worked in. None = no such place on this screen.
pub fn aim(scroll: bool, pointer: (f64, f64), bare: bool, window: Option<Rect>, screen: Rect) -> Option<(f64, f64)> {
    let place = |(x, y): (f64, f64)| {
        let (x, y) = ((x - screen.x) * 1000.0 / screen.w, (y - screen.y) * 1000.0 / screen.h);
        ((0.0..1000.0).contains(&x) && (0.0..1000.0).contains(&y)).then_some((x, y))
    };
    let middle = || window.and_then(|w| place((w.x + w.w / 2.0, w.y + w.h / 2.0)));
    if scroll && (bare || place(pointer).is_none()) {
        return middle();
    }
    place(pointer)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_step_without_a_place_goes_to_the_pointer_or_the_window() {
        let screen = Rect { x: 1920.0, y: 0.0, w: 1000.0, h: 1000.0 };
        let window = Some(Rect { x: 2000.0, y: 100.0, w: 200.0, h: 200.0 });
        assert_eq!(aim(false, (2420.0, 300.0), true, window, screen), Some((500.0, 300.0)));
        assert_eq!(aim(true, (2420.0, 300.0), true, window, screen), Some((180.0, 200.0)));
        assert_eq!(aim(true, (10.0, 10.0), false, window, screen), Some((180.0, 200.0)));
        assert_eq!(aim(false, (10.0, 10.0), false, window, screen), None);
    }

    // Live check (prints only sizes): cargo test skyscreens -- --ignored --nocapture
    #[test]
    #[ignore]
    fn shows_the_work_screen() {
        let screen = work().expect("a screen");
        println!("work screen: {} x {} at {}, {}", screen.w, screen.h, screen.x, screen.y);
        assert!(still_there(screen));
    }
}
