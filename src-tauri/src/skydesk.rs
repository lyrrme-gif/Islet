// The real system calls behind the safety check's "Desk": who has the keyboard, the counts, waiting, Stop and the time.
// The order of these follows Opensky (app/controls/guard.js, focused), MIT, see THIRD_PARTY.md.
#![allow(dead_code)] // not used by the engine yet

use crate::skyfocus; // reads which box gets the keys
use crate::skyguard::Rect; // a place on the screen
use crate::skyguardclass::{focused, Desk, Hands, Raw, Seen}; // what the safety check asks for
use crate::skyhands::{self, Counter}; // counts clicks and key presses
use std::sync::{atomic::{AtomicBool, Ordering}, Arc}; // a Stop flag that other parts of the app can set
use std::time::{Duration, Instant}; // pauses and the clock

// One request's desk. "R" reads a key and "F" reads the focus, so tests can fake both.
pub struct RealDesk<R: FnMut(i32) -> i16, F: FnMut() -> Option<Raw>> {
    counter: Counter<R>,    // the click and key counts
    read: F,                // who has the keyboard
    screen: Rect,           // the screen the pictures show, in real screen dots
    stop: Arc<AtomicBool>,  // true once the person pressed Stop
    start: Instant,         // when this desk was made: time 0
}

// The desk that asks Windows.
pub fn real(screen: Rect, stop: Arc<AtomicBool>) -> RealDesk<impl FnMut(i32) -> i16, impl FnMut() -> Option<Raw>> {
    RealDesk::new(skyhands::real(), skyfocus::read, screen, stop)
}

impl<R: FnMut(i32) -> i16, F: FnMut() -> Option<Raw>> RealDesk<R, F> {
    pub fn new(mut counter: Counter<R>, read: F, screen: Rect, stop: Arc<AtomicBool>) -> Self {
        counter.begin(); // remember which keys are already down
        RealDesk { counter, read, screen, stop, start: Instant::now() }
    }
}

impl<R: FnMut(i32) -> i16, F: FnMut() -> Option<Raw>> Desk for RealDesk<R, F> {
    fn follow(&mut self, screen: Rect) {
        self.screen = screen; // later looks use this monitor
    }
    fn ask(&mut self) -> Option<Seen> {
        let hands = self.hands(); // counted before the read, so anything done during it shows later
        focused((self.read)(), Some(self.screen), None, hands)
    }

    // Opensky starts a helper program that needs warming up. We ask Windows directly, so there is none.
    fn warm(&mut self) -> Option<bool> {
        None
    }

    // Pause in small slices, so Stop ends it at once.
    fn wait(&mut self, ms: u64) {
        let end = Instant::now() + Duration::from_millis(ms);
        while !self.stopped() {
            let left = end.saturating_duration_since(Instant::now());
            if left.is_zero() {
                break;
            }
            std::thread::sleep(left.min(Duration::from_millis(10)));
            self.hands(); // keep counting, or a quick key press during the pause is missed
        }
    }

    fn stopped(&self) -> bool {
        self.stop.load(Ordering::Relaxed)
    }

    fn now(&self) -> u64 {
        self.start.elapsed().as_millis() as u64
    }

    fn hands(&mut self) -> Hands {
        let at = self.now();
        self.counter.hands(at)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCREEN: Rect = Rect { x: 0.0, y: 0.0, w: 1000.0, h: 1000.0 };

    #[test]
    fn answers_with_the_window_and_stops_waiting_on_stop() {
        let stop = Arc::new(AtomicBool::new(false));
        let window = || Some(Raw { window: Some("w".into()), ..Raw::default() });
        let mut desk = RealDesk::new(Counter::new(|_| 0), window, SCREEN, stop.clone());
        assert_eq!(desk.ask().and_then(|s| s.focus.window), Some("w".into()));
        assert!(desk.warm().is_none() && !desk.stopped());
        stop.store(true, Ordering::Relaxed);
        desk.wait(60_000); // returns at once
        assert!(desk.stopped() && desk.now() < 60_000);
    }

    #[test]
    fn no_window_means_no_answer() {
        let mut desk = RealDesk::new(Counter::new(|_| 0), || None, SCREEN, Arc::default());
        assert!(desk.ask().is_none());
    }
}