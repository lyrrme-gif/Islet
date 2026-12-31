// Paste through the clipboard without losing what the person had there, ported from
// app/paste.js (MIT). This is the order of steps; the real Windows clipboard calls plug in
// through the trait and must give an error when the clipboard does not answer in time.
// Not used by the engine yet. Left out: the real clipboard calls, and Linux's second selection.

use std::sync::atomic::{AtomicBool, Ordering}; // one paste at a time

/// The clipboard as the paste needs it.
pub trait Clipboard {
    type Saved; // what was copied before
    fn save(&mut self) -> Result<Self::Saved, ()>; // every part, or an error if one cannot be read
    fn write(&mut self, text: &str, mark: &str) -> Result<(), ()>; // our text, carrying our mark
    fn owns(&mut self, mark: &str) -> Result<bool, ()>; // is our marked copy still there?
    fn restore(&mut self, saved: &Self::Saved) -> Result<(), ()>; // put it back (empty = clear)
}

static PASTING: AtomicBool = AtomicBool::new(false); // a paste is under way

/// `send` presses the paste keys. `stopped` says whether the person pressed Stop.
pub fn paste<C: Clipboard>(
    clipboard: &mut C,
    text: &str,
    stopped: impl Fn() -> bool,
    send: impl FnOnce() -> Result<(), String>,
) -> Result<(), String> {
    const CANCELLED: &str = "Cancelled";
    if stopped() {
        return Err(CANCELLED.into());
    }
    // Stop can let another request start before the last paste gave the clipboard back.
    if PASTING.swap(true, Ordering::SeqCst) {
        return Err("Paused \u{2014} Another action is pending.".into());
    }
    let result = paste_once(clipboard, text, &stopped, send);
    PASTING.store(false, Ordering::SeqCst); // free again
    result
}

fn paste_once<C: Clipboard>(
    clipboard: &mut C,
    text: &str,
    stopped: &impl Fn() -> bool,
    send: impl FnOnce() -> Result<(), String>,
) -> Result<(), String> {
    let saved = clipboard.save().map_err(|_| "Couldn't save your clipboard, so nothing was pasted. Copy something else and try again.".to_string())?;
    let mark = random_mark().ok_or("Couldn't save your clipboard, so nothing was pasted. Copy something else and try again.")?;
    let check = || if stopped() { Err("Cancelled".to_string()) } else { Ok(()) };
    let sent = (|| {
        check()?;
        clipboard.write(text, &mark).map_err(|_| "Clipboard changed. Nothing was pasted.".to_string())?;
        check()?;
        // A new copy cancels the paste, even with the same text. An unreadable clipboard too.
        if !clipboard.owns(&mark).unwrap_or(false) {
            return Err("Clipboard changed. Nothing was pasted.".into());
        }
        check()?;
        send()
    })();
    // Give the old contents back, but never over something copied since.
    let restored = match clipboard.owns(&mark) {
        Ok(true) => clipboard.restore(&saved).is_ok(),
        Ok(false) => true,
        Err(()) => false,
    };
    if !restored {
        return Err("Couldn't put your clipboard back.".into());
    }
    sent
}

// A word nobody else can guess.
fn random_mark() -> Option<String> {
    let mut bytes = [0u8; 16]; // random bytes
    getrandom::fill(&mut bytes).ok()?; // from Windows
    Some(bytes.iter().map(|b| format!("{b:02x}")).collect()) // as letters and digits
}

#[cfg(test)]
mod tests {
    use super::*; // the code above

    // A pretend clipboard: its text and mark.
    #[derive(Default)]
    struct Pretend {
        text: String,       // what is on it
        mark: String,       // our mark, if it is ours
        unreadable: bool,   // saving fails
        taken: bool,        // another app copies right after our write
    }

    impl Clipboard for Pretend {
        type Saved = String;
        fn save(&mut self) -> Result<String, ()> {
            if self.unreadable { Err(()) } else { Ok(self.text.clone()) }
        }
        fn write(&mut self, text: &str, mark: &str) -> Result<(), ()> {
            self.text = text.into();
            self.mark = mark.into();
            if self.taken {
                self.text = "newer".into(); // someone else copied
                self.mark.clear();
            }
            Ok(())
        }
        fn owns(&mut self, mark: &str) -> Result<bool, ()> {
            Ok(self.mark == mark)
        }
        fn restore(&mut self, saved: &String) -> Result<(), ()> {
            self.text = saved.clone();
            self.mark.clear();
            Ok(())
        }
    }

    // One test, because only one paste may run at a time.
    #[test]
    fn pastes_and_gives_the_clipboard_back() {
        let mut board = Pretend { text: "mine".into(), ..Pretend::default() };
        assert_eq!(paste(&mut board, "hello", || false, || Ok(())), Ok(()));
        assert_eq!(board.text, "mine"); // put back

        board.unreadable = true;
        assert!(paste(&mut board, "hello", || false, || panic!("must not send")).is_err());

        board.unreadable = false;
        board.taken = true;
        assert!(paste(&mut board, "hello", || false, || panic!("must not send")).is_err());
        assert_eq!(board.text, "newer"); // the newer copy stays

        board.taken = false;
        assert!(paste(&mut board, "hello", || true, || panic!("must not send")).is_err());
    }
}
