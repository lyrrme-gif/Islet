// The rules of Opensky's app/browser/index.js that need no window.
// Left to port: the private WebView2 window, its safety blocks and running a step in it.

use tauri::Url; // reads web addresses

// The script that finds and uses one control inside the page.
pub const LOCATE: &str = include_str!("skybrowser_control.js");

// True when `raw` is a safe https address on the same site as `origin`.
pub fn same_origin(raw: &str, origin: &str) -> bool {
    crate::skybrowser_commands::browser_url(raw) // refuses unsafe addresses
        .and_then(|url| Url::parse(&url).ok())
        .is_some_and(|url| url.origin().ascii_serialization() == origin)
}

// May this step run at all? `named` says if a control name is clean enough to search for.
pub fn step_allowed(action: &str, name: &str, text: Option<&str>, scope: Option<&str>, named: impl Fn(&str) -> bool) -> bool {
    let words = match (action, text) {
        ("click", None) => true, // a click carries no words
        ("select", Some(choice)) => named(choice), // the choice must be a clean name
        ("type", Some(words)) => {
            // Something to type, not too long (counted as the page counts), no NUL or return.
            !words.trim().is_empty() && words.encode_utf16().count() <= 5000 && !words.contains(['\0', '\r'])
        }
        _ => false, // any other action or mix
    };
    words && named(name) && scope.map_or(true, named)
}

// The small part of the page shown in the approval card.
#[derive(Debug, PartialEq)]
pub struct Preview {
    pub area: (f64, f64, f64, f64), // cut-out: left, top, width, height in window pixels
    pub x: i64,                     // centre of the control, in thousandths of the cut-out
    pub y: i64,
    pub w: i64,                     // size of the control, in thousandths of the cut-out
    pub h: i64,
}

// `control` is its place in page units, `page` the page's size and `window` the window's size.
pub fn preview(control: (f64, f64, f64, f64), page: (f64, f64), window: (f64, f64)) -> Preview {
    let (sx, sy) = (window.0 / page.0, window.1 / page.1); // page units to window pixels
    let (cx, cy) = ((control.0 + control.2 / 2.0) * sx, (control.1 + control.3 / 2.0) * sy); // centre
    let (w, h) = (window.0.min(240.0), window.1.min(108.0)); // size of the cut-out
    let left = (cx - w / 2.0).round().max(0.0).min(window.0 - w); // kept inside the window
    let top = (cy - h / 2.0).round().max(0.0).min(window.1 - h);
    let part = |value: f64, whole: f64| (1000.0 * value / whole).round() as i64; // in thousandths
    Preview { area: (left, top, w, h), x: part(cx - left, w), y: part(cy - top, h), w: part(control.2 * sx, w), h: part(control.3 * sy, h) }
}

#[cfg(test)] // only built for tests
mod tests {
    use super::*; // the functions above

    // Only the same https site, and only known steps.
    #[test]
    fn keeps_to_the_rules() {
        let named = |name: &str| !name.trim().is_empty(); // stand-in name check
        assert!(same_origin("https://a.com/x", "https://a.com"));
        assert!(!same_origin("https://b.com/", "https://a.com") && !same_origin("http://a.com/", "https://a.com"));
        assert!(step_allowed("click", "OK", None, None, named));
        assert!(!step_allowed("click", "OK", Some("x"), None, named));
        assert!(!step_allowed("type", "Box", Some("a\rb"), None, named));
        assert!(!step_allowed("run", "OK", None, None, named));
        assert!(LOCATE.contains("function locate("));
    }

    // The cut-out stays inside the window.
    #[test]
    fn places_the_preview() {
        let shown = preview((0.0, 0.0, 24.0, 12.0), (1000.0, 500.0), (1000.0, 500.0));
        assert_eq!(shown, Preview { area: (0.0, 0.0, 240.0, 108.0), x: 50, y: 56, w: 100, h: 111 });
    }
}