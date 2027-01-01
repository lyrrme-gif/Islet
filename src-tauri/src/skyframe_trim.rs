// The one rule of Opensky's app/controls/windows.js that Islet's own reader does not cover yet:
// cutting the invisible border off a window's frame. The rest of that file drives a helper program.

// A rectangle on the screen: left, top, width, height.
pub type Frame = (f64, f64, f64, f64);

// True when `a` lies completely inside `b`.
fn inside(a: Frame, b: Frame) -> bool {
    a.0 >= b.0 && a.1 >= b.1 && a.0 + a.2 <= b.0 + b.2 && a.1 + a.3 <= b.1 + b.3
}

// The frame to use. Only a border Windows can account for is removed: the frame must be
// exactly the window's outer edge, and the visible part must still hold the typing field.
pub fn trimmed(frame: Frame, outer: Frame, visible: Frame, field: Option<Frame>) -> Frame {
    let fits = frame == outer && inside(visible, frame) && field.map_or(true, |f| inside(f, visible));
    if fits { visible } else { frame } // never guess
}

#[cfg(test)] // only built for tests
mod tests {
    use super::*; // the function above

    // The border goes only when everything adds up.
    #[test]
    fn cuts_only_a_known_border() {
        let (outer, seen) = ((0.0, 0.0, 100.0, 100.0), (8.0, 0.0, 84.0, 92.0));
        assert_eq!(trimmed(outer, outer, seen, None), seen); // trimmed
        assert_eq!(trimmed(outer, seen, seen, None), outer); // not the outer edge
        assert_eq!(trimmed(outer, outer, seen, Some((0.0, 0.0, 5.0, 5.0))), outer); // field would be cut
    }
}