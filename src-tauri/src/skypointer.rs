// Borrowing the one real mouse pointer for a moment and giving it back where the hand would
// have left it, ported from app/pointer.js (MIT). Not used by the engine yet.
// Left out: Unseen (hiding our own pointer window from pictures on Windows 10).

/// A place in the screen's own dots.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Point {
    pub x: i32,
    pub y: i32,
}

/// The mouse, as the borrowing needs it.
pub trait Mouse {
    fn cursor(&mut self) -> Result<Point, String>; // where it is now
    fn move_to(&mut self, to: Point) -> Result<(), String>;
    fn pressing(&mut self) -> bool; // is a button held down?
    fn pin(&mut self, _at: Point) {} // keep it there, if the system can
    fn unpin(&mut self) {}
    fn wait(&mut self, milliseconds: u64);
}

/// How long the pointer rests before a wheel turn: sooner, and Chrome can count it twice.
pub const WHEEL_REST: u64 = 100;

const TOOK: &str = "Paused \u{2014} You took control";

// Never click in the middle of somebody's drag.
fn free(mouse: &mut impl Mouse, check: &mut impl FnMut() -> Result<(), String>) -> Result<(), String> {
    for _ in 0..100 {
        check()?;
        if !mouse.pressing() {
            return Ok(());
        }
        mouse.wait(50);
    }
    Err(TOOK.into())
}

/// `act` sends the input. It runs at most once, right after the last check.
pub fn borrow<M: Mouse>(
    mouse: &mut M,
    target: Point,
    mut check: impl FnMut() -> Result<(), String>,
    act: impl FnOnce(&mut M, Point) -> Result<(), String>,
    rest: u64,
) -> Result<(), String> {
    free(mouse, &mut check)?;
    let home = mouse.cursor()?;
    mouse.move_to(target)?;
    let result = used(mouse, target, &mut check, act, rest);
    mouse.unpin();
    // Put it back. Windows can refuse to read or move it after a click: keep the result then.
    if let Ok(now) = mouse.cursor() {
        let mut hand = (f64::from(now.x - target.x), f64::from(now.y - target.y)); // how far the hand moved
        // No hand gets that far so fast, or exactly back to the start: the reading was old.
        if hand.0.hypot(hand.1) > 200.0 || now == home {
            hand = (0.0, 0.0);
        }
        let _ = mouse.move_to(Point { x: home.x + hand.0 as i32, y: home.y + hand.1 as i32 });
    }
    result
}

// The part while the pointer is on the target.
fn used<M: Mouse>(
    mouse: &mut M,
    target: Point,
    check: &mut impl FnMut() -> Result<(), String>,
    act: impl FnOnce(&mut M, Point) -> Result<(), String>,
    rest: u64,
) -> Result<(), String> {
    // If a drag starts during the loan, let go at once.
    let mut ready = |mouse: &mut M| {
        check()?;
        if mouse.pressing() { Err(TOOK.to_string()) } else { Ok(()) }
    };
    mouse.pin(target);
    mouse.wait(rest); // apps need a moment to notice what is under the pointer
    ready(mouse)?;
    // A hand may have moved it meanwhile. Moving again is safe.
    if mouse.cursor()? != target {
        mouse.move_to(target)?;
        ready(mouse)?;
    }
    act(mouse, target)?;
    mouse.wait(30);
    Ok(())
}

/// Grid 1000 is the last dot of this screen, even when another screen starts beside it.
pub fn grid_point(left: i32, top: i32, width: i32, height: i32, x: f64, y: f64) -> Point {
    // The tiny amount makes a dot's own place always lead back to it.
    let offset = |value: f64, extent: i32| (extent - 1).min((value * f64::from(extent) / 1000.0 + 1e-6).floor() as i32);
    Point { x: left + offset(x, width), y: top + offset(y, height) }
}

#[cfg(test)]
mod tests {
    use super::*; // the code above

    // A pretend mouse whose hand moves while the click happens.
    struct Pretend {
        at: Point,
        held: bool,
    }

    impl Mouse for Pretend {
        fn cursor(&mut self) -> Result<Point, String> {
            Ok(self.at)
        }
        fn move_to(&mut self, to: Point) -> Result<(), String> {
            self.at = to;
            Ok(())
        }
        fn pressing(&mut self) -> bool {
            self.held
        }
        fn wait(&mut self, _: u64) {}
    }

    #[test]
    fn gives_it_back_where_the_hand_left_it() {
        let mut mouse = Pretend { at: Point { x: 10, y: 10 }, held: false };
        let done = borrow(&mut mouse, Point { x: 500, y: 500 }, || Ok(()), |m, p| {
            m.at = Point { x: p.x + 5, y: p.y }; // the hand moved
            Ok(())
        }, 15);
        assert_eq!(done, Ok(()));
        assert_eq!(mouse.at, Point { x: 15, y: 10 });
    }

    #[test]
    fn never_during_a_drag_and_returns_after_a_failure() {
        let mut mouse = Pretend { at: Point { x: 10, y: 10 }, held: true };
        assert!(borrow(&mut mouse, Point { x: 1, y: 1 }, || Ok(()), |_, _| panic!("no click"), 15).is_err());
        mouse.held = false;
        assert!(borrow(&mut mouse, Point { x: 500, y: 500 }, || Ok(()), |_, _| Err("refused".into()), 15).is_err());
        assert_eq!(mouse.at, Point { x: 10, y: 10 });
    }

    #[test]
    fn the_last_grid_line_stays_on_this_screen() {
        assert_eq!(grid_point(0, 0, 1920, 1080, 1000.0, 1000.0), Point { x: 1919, y: 1079 });
        assert_eq!(grid_point(1920, 0, 100, 100, 0.0, 0.0), Point { x: 1920, y: 0 });
    }
}
