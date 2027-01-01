// Borrowing the one real mouse pointer for a moment and giving it back where the hand would
// have left it, ported from app/pointer.js (MIT). Not used by the engine yet.
// Unseen (further down) hides our own pointer window from pictures on Windows 10.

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

// ---- Unseen: keeping our own pointer window out of the pictures of the screen. ----

/// How late a change reaches the pictures of the screen on Windows, in milliseconds.
pub const PICTURE_LAG: u64 = 120;
/// How long the window stays hidden after a picture, because the next one often follows soon.
const STAY_AWAY: u64 = 300;

/// Our own see-through window and the clock, as Unseen needs them.
pub trait Overlay {
    fn showing(&mut self) -> bool; // does it exist and is it on screen?
    fn left_out(&mut self) -> bool; // does Windows already leave it out of pictures?
    fn set_opacity(&mut self, opacity: f64); // 0 = invisible, 1 = solid
    fn now(&mut self) -> u64; // a clock, in milliseconds
    fn wait(&mut self, milliseconds: u64); // pause this long
}

/// What Unseen remembers between two pictures.
#[derive(Default)]
pub struct Unseen {
    settled: u64,        // when pictures are free of what was drawn before
    show_at: Option<u64>, // set while faded: the time to come back
}

impl Unseen {
    /// Takes a picture that does not contain our window.
    pub fn read<O: Overlay, T>(&mut self, overlay: &mut O, picture: impl FnOnce(&mut O) -> T) -> T {
        if !overlay.showing() { // nothing on screen to hide
            return picture(overlay); // just take it
        }
        if overlay.left_out() { // Windows hides it from pictures by itself
            let left = self.settled.saturating_sub(overlay.now()); // time until older pictures are gone
            overlay.wait(left); // zero if that time has passed
            return picture(overlay); // now take it
        }
        if self.show_at.is_none() { // not faded yet (older Windows)
            overlay.set_opacity(0.0); // make it invisible
            overlay.wait(PICTURE_LAG); // until the pictures show that
        }
        let taken = picture(overlay); // the picture without our window
        self.show_at = Some(overlay.now() + STAY_AWAY); // come back a bit later
        taken // hand the picture back
    }

    /// From now on Windows leaves the window out. The latest picture can still have it.
    pub fn leave(&mut self, overlay: &mut impl Overlay) {
        self.settled = overlay.now() + PICTURE_LAG; // wait this out before the next picture
    }

    /// Call now and then: brings the window back when its time has come.
    pub fn tick(&mut self, overlay: &mut impl Overlay) {
        if self.show_at.is_some_and(|due| overlay.now() >= due) { // faded and due
            self.show(overlay); // bring it back
        }
    }

    /// Bring it back right away, such as when the pointer starts to move.
    pub fn show(&mut self, overlay: &mut impl Overlay) {
        if self.show_at.take().is_some() && overlay.showing() { // it was faded and still exists
            overlay.set_opacity(1.0); // solid again
        }
    }
}

#[cfg(test)]
mod unseen_tests {
    use super::*; // the code above

    // A pretend window with its own clock.
    #[derive(Default)]
    struct Pretend {
        time: u64,    // the clock
        opacity: f64, // last set value
        old: bool,    // true = Windows 10, cannot leave it out
    }

    impl Overlay for Pretend {
        fn showing(&mut self) -> bool { true } // always on screen
        fn left_out(&mut self) -> bool { !self.old } // newer Windows leaves it out
        fn set_opacity(&mut self, opacity: f64) { self.opacity = opacity } // remember it
        fn now(&mut self) -> u64 { self.time } // read the clock
        fn wait(&mut self, milliseconds: u64) { self.time += milliseconds } // move the clock
    }

    #[test]
    fn fades_for_a_picture_and_returns_later() {
        let mut window = Pretend { opacity: 1.0, old: true, ..Default::default() }; // an old Windows
        let mut unseen = Unseen::default(); // nothing remembered yet
        assert_eq!(unseen.read(&mut window, |w| w.opacity), 0.0); // invisible in the picture
        unseen.tick(&mut window); // too early to come back
        assert_eq!((window.opacity, window.time), (0.0, PICTURE_LAG)); // still faded
        window.time += STAY_AWAY; // time passes
        unseen.tick(&mut window); // due now
        assert_eq!(window.opacity, 1.0); // back again
    }

    #[test]
    fn waits_after_leaving_it_out() {
        let mut window = Pretend { opacity: 1.0, ..Default::default() }; // a newer Windows
        let mut unseen = Unseen::default(); // nothing remembered yet
        unseen.leave(&mut window); // just asked Windows to leave it out
        assert_eq!(unseen.read(&mut window, |w| w.time), PICTURE_LAG); // picture only after the lag
        assert_eq!(window.opacity, 1.0); // never faded
    }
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
