// The "browser ..." commands, ported from app/browser-commands.js (MIT), with browserURL from
// app/browser/index.js. Even half-finished commands stay on this computer: neither a typo nor a
// missing window may send a page address or a field's contents to a model.
// Not used by the engine yet.

use crate::skycommands::{local, Step}; // the built-in commands
use crate::skycost::cost; // is a press risky?
use crate::skylanguages::{spoken, without_command_prefix}; // tidy what was said
use crate::skymap::clean_name; // drops private or odd names
use regex::Regex; // text patterns
use serde_json::{json, Value}; // the step as the other parts expect it
use std::sync::LazyLock; // build a pattern once

/// What a browser command asks for.
#[derive(Debug, Clone, PartialEq)]
pub enum Browser {
    Close,                                                        // close the browser window
    Invalid,                                                      // a browser command we refuse
    Open(String),                                                 // open this address
    Click { name: String, scope: Option<String> },                // press a control
    Type { name: String, text: String, scope: Option<String> },   // fill a field
    Select { name: String, text: String, scope: Option<String> }, // choose from a menu
}

fn pattern(text: &str) -> Regex {
    Regex::new(text).expect("the patterns are fixed") // checked by the tests
}

static START: LazyLock<Regex> = LazyLock::new(|| pattern(r"(?i)^(?:(?:open|close)\s+)?browser\b")); // is it for us?
static OPEN: LazyLock<Regex> = LazyLock::new(|| pattern(r"(?i)^open\s+browser\s+(.+)$")); // "open browser <address>"
static POLITE: LazyLock<Regex> = LazyLock::new(|| pattern(r"(?i)^(\S+?),?\s+please[.!]?$")); // "... please"
static SCOPED: LazyLock<Regex> = LazyLock::new(|| pattern(r"(?is)^browser\s+in\s+([^>]+)>\s*(.+)$")); // "browser in X > ..."
static PREFIX: LazyLock<Regex> = LazyLock::new(|| pattern(r"(?i)^browser\s+")); // the word in front
static CLICK: LazyLock<Regex> = LazyLock::new(|| pattern(r"(?i)^click\s+(.+)$")); // "click <name>"
static FIELD: LazyLock<Regex> = LazyLock::new(|| pattern(r"(?i)^(type|select)\s+([^=]+)=(?: )?([\s\S]+)$")); // "type <name> = <text>"
static BAD_IN_URL: LazyLock<Regex> = LazyLock::new(|| pattern(r"[\s\\\p{Cc}\p{Cf}]")); // spaces and hidden characters

/// A safe https address, or nothing: no spaces, no hidden characters, no name or password inside.
pub fn browser_url(raw: &str) -> Option<String> {
    if raw.encode_utf16().count() > 4096 || BAD_IN_URL.is_match(raw) {
        return None;
    }
    let head = raw.get(..8)?; // the start, if there is one
    if !head.eq_ignore_ascii_case("https://") {
        return None;
    }
    let host = raw[8..].split(['/', '?', '#']).next().unwrap_or(""); // the part that names the site
    if host.is_empty() || host.contains('@') {
        return None;
    }
    let url = url::Url::parse(raw).ok()?; // read it the way browsers do
    let plain = url.scheme() == "https" && url.host_str().is_some_and(|h| !h.is_empty()) && url.username().is_empty() && url.password().is_none();
    plain.then(|| url.to_string())
}

/// Reads a command. None means it is not a browser command and goes on as usual.
pub fn browser_command(input: &str) -> Option<Browser> {
    let raw = without_command_prefix(input.trim_start()); // drop "OpenSky, please"
    let value = raw.trim_end();
    if !START.is_match(value) {
        return None;
    }
    // A whole command can end like a sentence or say please. Only typed text gets long.
    if value.encode_utf16().count() <= 100 {
        // That is the usual browser, and a built-in command.
        if matches!(local(value, "en-US"), Some(Step::Open(what)) if what == "browser") {
            return None;
        }
        if spoken(value) == "close browser" {
            return Some(Browser::Close);
        }
    }
    if let Some(open) = OPEN.captures(value) {
        let rest = open.get(1).map_or("", |m| m.as_str());
        // An address has no spaces, so what follows one is not part of it.
        let address = POLITE.captures(rest).and_then(|c| c.get(1)).map_or(rest, |m| m.as_str());
        return Some(browser_url(address).map_or(Browser::Invalid, Browser::Open));
    }
    // Only an explicit prefix narrows the search, so names with ">" keep their meaning.
    let scoped = SCOPED.captures(&raw);
    let scope = scoped.as_ref().map(|c| clean_name(&c[1]));
    if scope.as_deref() == Some("") {
        return Some(Browser::Invalid);
    }
    let command = match &scoped {
        Some(c) => c[2].to_string(),
        None => PREFIX.replace(&raw, "").into_owned(),
    };
    if let Some(click) = CLICK.captures(command.trim_end()) {
        let name = clean_name(&click[1]);
        return Some(if name.is_empty() { Browser::Invalid } else { Browser::Click { name, scope } });
    }
    if let Some(field) = FIELD.captures(&command) {
        let name = clean_name(&field[2]);
        let select = field[1].eq_ignore_ascii_case("select");
        let text = if select { clean_name(&field[3]) } else { field[3].to_string() };
        let fine = !name.is_empty() && !text.trim().is_empty() && text.encode_utf16().count() <= 5000 && !text.contains(['\0', '\r']);
        if fine {
            return Some(if select { Browser::Select { name, text, scope } } else { Browser::Type { name, text, scope } });
        }
    }
    Some(Browser::Invalid)
}

/// The risk of a press or entry on a web page, with the step the hands will carry out.
/// Every web step is heard strictly when it is allowed by voice.
pub fn browser_step(action: &str, name: &str, role: &str, text: &str, x: f64, y: f64) -> (Value, Option<&'static str>) {
    let step = if action == "click" { json!({ "action": action, "x": x, "y": y }) } else { json!({ "action": action, "text": text }) };
    let kind = cost(&step, Some((role, name)), &[], None); // the same judge as for apps
    (step, kind)
}

/// The sentence for a failure code. An unknown code reads as a refused command.
pub fn browser_message(code: &str) -> &'static str {
    match code {
        "missing" => "Open a site first. Type \u{201c}open browser\u{201d} followed by its https:// address.",
        "ambiguous" => "Keep one matching control in view and check its name.",
        "changed" => "The page changed. Check the control and try again.",
        "unconfirmed" => "Opensky couldn't confirm the change. Check the page before continuing.",
        "load" => "Couldn't open this page. Check the site's final https:// address.",
        "cancelled" => "Cancelled",
        _ => "Check the browser command. Use one site and one visible control.",
    }
}

#[cfg(test)]
mod tests {
    use super::*; // the code above

    #[test]
    fn leaves_other_requests_alone() {
        for phrase in ["open browser", "Islet, open browser!", "Open browser app", "open browser, please", "open my browser", "find Browser in the menu", "type browser type Search = hi"] {
            assert_eq!(browser_command(phrase), None, "{phrase}");
        }
    }

    #[test]
    fn reads_the_commands() {
        let open = Some(Browser::Open("https://example.org/News?q=City".into()));
        assert_eq!(browser_command("Hey Islet, please open browser https://EXAMPLE.org/News?q=City"), open);
        for end in [", please", " please", ", please."] {
            let got = browser_command(&format!("open browser https://example.org/please{end}"));
            assert_eq!(got, Some(Browser::Open("https://example.org/please".into())), "{end}");
        }
        assert_eq!(browser_command("Browser click   Find  flights"), Some(Browser::Click { name: "Find flights".into(), scope: None }));
        assert_eq!(browser_command("browser type Search = A = B  "), Some(Browser::Type { name: "Search".into(), text: "A = B  ".into(), scope: None }));
        for phrase in ["close browser", "Close browser.", "close browser, please!", "close browser?", "close browser .", "Hey Islet. Please close browser."] {
            assert_eq!(browser_command(phrase), Some(Browser::Close), "{phrase}");
        }
        assert_eq!(
            browser_command("browser in Travel plans > type Notes = a > b = c  "),
            Some(Browser::Type { name: "Notes".into(), text: "a > b = c  ".into(), scope: Some("Travel plans".into()) })
        );
        assert_eq!(browser_command("Browser SELECT Sort = Most recent"), Some(Browser::Select { name: "Sort".into(), text: "Most recent".into(), scope: None }));
    }

    #[test]
    fn refuses_instead_of_passing_on() {
        let long = "abc".repeat(1700); // too long to type
        let long = format!("browser type Search = {long}");
        for input in [
            "open browser file:///test", "open browser http://example.org", "please open browser https://invalid@invalid.example",
            "browser click", "browser in Travel click Edit", "browser in  > click First", "browser in Travel > close browser",
            "browser in Travel > open browser https://example.org/", "browser in Travel > select Flight = ", "browser select Sort",
            "browser select Sort = a\nb", "browser type", "close browser now", "close browser now.", "browser type Search =   ",
            "browser type PIN = a\u{0}b", long.as_str(),
        ] {
            assert_eq!(browser_command(input), Some(Browser::Invalid), "{input}");
        }
        assert_eq!(browser_message("toString"), browser_message("refused"));
    }

    // Names that look private are refused too.
    #[test]
    fn refuses_private_names() {
        for input in ["browser in Password > click Edit", "browser select Password = sample", "browser select Sort = secret", "browser type Password = private"] {
            assert_eq!(browser_command(input), Some(Browser::Invalid), "{input}");
        }
    }

    #[test]
    fn a_risky_web_button_is_noticed() {
        assert_eq!(browser_step("click", "Delete", "button", "", 5.0, 5.0).1, Some("delete"));
        assert_eq!(browser_step("type", "City", "", "Seoul", 0.0, 0.0).0["text"], "Seoul");
    }
}
