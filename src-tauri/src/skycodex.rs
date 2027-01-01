// The rules of Opensky's app/codex.js: using a ChatGPT sign-in through the Codex program.
// Left to port: starting Codex, talking to it and running a turn.

use serde_json::Value; // an error from Codex
use std::sync::LazyLock; // builds a pattern once

// Codex gets the desktop tool and nothing else: its own tools would skip Islet's checks.
// Each one is passed to Codex as "-c <setting>".
pub const SETTINGS: [&str; 16] = [
    "model_provider=\"openai\"",
    "web_search=\"disabled\"",
    "features.shell_tool=false",
    "features.apps=false",
    "features.plugins=false",
    "features.hooks=false",
    "features.multi_agent=false",
    "features.goals=false",
    "features.memories=false",
    "features.view_image=false",
    "features.image_generation=false",
    "features.sleep_tool=false",
    "skills.include_instructions=false",
    "include_permissions_instructions=false",
    "tools.experimental_request_user_input.enabled=false", // nobody would see these questions
    "notify=[]",
];

// True for a Codex older than 0.177, read from its name line such as "codex/0.150.1".
pub fn too_old(user_agent: &str) -> bool {
    let read = || {
        let mut parts = user_agent.split_once('/')?.1.split('.'); // after the slash
        let major: u32 = parts.next()?.parse().ok()?;
        let digits: String = parts.next()?.chars().take_while(char::is_ascii_digit).collect();
        Some((major, digits.parse::<u32>().ok()?))
    };
    read().is_some_and(|version| version < (0, 177)) // unreadable = not called old
}

// What to tell the person.
#[derive(Debug, PartialEq)]
pub enum Failure {
    SignIn,          // sign in with ChatGPT again
    Service(u16),    // the usual message for this web status
    Message(String), // these words
}

// True when `text` matches the pattern.
fn says(pattern: &str, text: &str) -> bool {
    regex::Regex::new(pattern).is_ok_and(|found| found.is_match(text))
}

// The web status written inside a message, such as "(HTTP 403)".
static STATUS: LazyLock<regex::Regex> = LazyLock::new(|| regex::Regex::new(r"\(HTTP (\d{3})\)").unwrap());

// Codex's own words can hold addresses and folders, so people get plain ones instead.
pub fn failure(error: &Value, otherwise: &str) -> Failure {
    let message = error["message"].as_str().unwrap_or("");
    let info = &error["codexErrorInfo"]; // a code, or {code: details}
    let (code, detail) = match (info.as_str(), info.as_object().and_then(|map| map.iter().next())) {
        (Some(code), _) => (code, &Value::Null),
        (_, Some((code, detail))) => (code.as_str(), detail),
        _ => ("", &Value::Null),
    };
    let status = detail["httpStatusCode"].as_u64()
        .or_else(|| error["data"]["statusCode"].as_u64())
        .or_else(|| STATUS.captures(message).and_then(|found| found[1].parse().ok()))
        .map(|status| status as u16)
        .filter(|&status| status != 0);
    let words = |text: &str| Failure::Message(text.to_string());
    if code == "unauthorized" || status == Some(401) || error["data"]["action"] == "relogin"
        || says(r"(?i)sign in again|unauthorized \(401\)|^selected workspace missing", message) {
        return Failure::SignIn; // the sign-in no longer works
    }
    if code == "rateLimitExceeded" || status == Some(429) {
        return Failure::Service(429);
    }
    if code.ends_with("LimitExceeded") || code.ends_with("BudgetExceeded") {
        // A plan's limit comes back. Credits do not.
        return Failure::Service(if message.to_lowercase().contains("usage limit") { 429 } else { 402 });
    }
    if says(r"^(?:internalServerError|.+Overloaded|.+Unavailable)$", code) {
        return Failure::Service(503);
    }
    if status == Some(403) {
        return words("ChatGPT refused the request. It may not be available in your location or on your account.");
    }
    if let Some(status) = status {
        return Failure::Service(status);
    }
    if says(r"^(?:http|responseStream)", code) || says(r"(?i)^workspace routing discovery (?:failed|timed out)|cloud config\b", message) {
        return words("Could not reach ChatGPT. Check your network or proxy settings.");
    }
    if says(r"(?i): invalid (?:configuration at |data$)", message) {
        return words("Codex can't read its own settings. Correct config.toml in your .codex folder, or use another AI.");
    }
    words(if message.is_empty() { otherwise } else { message })
}

#[cfg(test)] // only built for tests
mod tests {
    use super::*; // the functions above
    use serde_json::json; // short way to write JSON

    // Versions and errors are read right.
    #[test]
    fn reads_versions_and_errors() {
        assert!(too_old("codex/0.150.1") && !too_old("codex/0.180.0") && !too_old("?"));
        assert_eq!(failure(&json!({"codexErrorInfo": "unauthorized"}), "x"), Failure::SignIn);
        assert_eq!(failure(&json!({"message": "no (HTTP 429)"}), "x"), Failure::Service(429));
        assert_eq!(failure(&json!({"codexErrorInfo": "usageLimitExceeded", "message": "usage limit"}), "x"), Failure::Service(429));
        assert_eq!(failure(&json!({}), "x"), Failure::Message("x".to_string()));
    }
}