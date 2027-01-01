// What went wrong, in words that help, and the way back, ported from app/trouble.js (MIT).
// The name is Islet. Each sheet has two buttons; "act" names what the program does.
// Not used by the engine yet. Left out: translation, and ai.js's service names (passed in).

use regex::Regex; // text patterns
use std::sync::LazyLock; // build a pattern once

fn pattern(text: &str) -> Regex {
    Regex::new(text).expect("the patterns are fixed") // checked by the tests
}

/// A button: its words, what it does, and the settings page it opens.
#[derive(Debug, Clone, PartialEq)]
pub struct Button {
    pub label: &'static str, // words
    pub act: &'static str,   // what happens
    pub page: &'static str,  // settings page, or empty
}

fn button(label: &'static str, act: &'static str) -> Button {
    Button { label, act, page: "" }
}

/// The sheet the person sees.
#[derive(Debug)]
pub struct Sheet {
    pub id: &'static str,      // which problem
    pub title: String,         // the big line
    pub text: String,          // the advice
    pub left: Option<Button>,  // the quiet button
    pub right: Option<Button>, // the main button
}

const HERE: &str = "Gemini isn't available in your location. Choose another AI."; // Google says where it does not work
const HERE_OPENAI: &str = "OpenAI isn't available in your location. Choose another AI."; // so does OpenAI

/// Google's own reason for "not in your country". Other words are never shown.
pub fn google_location_error(reason: &str) -> Option<&'static str> {
    static LOCATION: LazyLock<Regex> = LazyLock::new(|| pattern(r"(?i)^User location is not supported for the API use\.?$"));
    LOCATION.is_match(reason.trim()).then_some(HERE)
}

/// OpenAI says it with a code.
pub fn openai_location_error(code: &str) -> Option<&'static str> {
    (code == "unsupported_country_region_territory").then_some(HERE_OPENAI)
}

// The AI sent something that is not a plan, or nothing at all.
static UNUSABLE: LazyLock<Regex> = LazyLock::new(|| pattern(r"^(?:Invalid (?:region|position|text|response from|tool arguments|(?:local )?model response|OpenAI Realtime response|(?:Gemini Live|Realtime) tool call)|Unsupported tool request|Unknown tool|Duplicate (?:tool request|or missing tool ID)|The completed call changed|Expected 1-\d+ actions|A pointing request can only|The model (?:sent an invalid response|stream failed|response (?:ended early|was too large))|No (?:answer|response) from|Missing local model response|The local model (?:didn't return valid JSON|stopped before finishing))"));
// Somebody can ask for these as well.
static IMPOSSIBLE: LazyLock<Regex> = LazyLock::new(|| pattern(r"^(?:Unsupported (?:action|app|shortcut)|Invalid scroll amount|Record 1-15 seconds)"));
static UNSEEN: LazyLock<Regex> = LazyLock::new(|| pattern(r"^(?:Missing (?:Gemini Live screen frame|screen image)|No screen image from the desktop|Expected a PNG screenshot|(?:Gemini Live|MiniCPM) needs a|Cannot check the current screen)"));
// The service stopped or never answered: not the internet, the key or the sign-in.
static SILENT: LazyLock<Regex> = LazyLock::new(|| pattern(r"^(?:Gemini Live (?:stopped|timed out|refused|is temporarily)|OpenAI Realtime (?:refused|is temporarily)|Codex (?:disconnected|timed out)|.+ returned 5\d\d\.$)"));
static MICROPHONE: LazyLock<Regex> = LazyLock::new(|| pattern(r"(?i)microphone"));
static SIGN_IN: LazyLock<Regex> = LazyLock::new(|| pattern(r"Sign in with ChatGPT|Codex CLI|launch Codex"));
static USAGE: LazyLock<Regex> = LazyLock::new(|| pattern(r"(?i)usage limit|rate limit|quota|limit reached"));
static KEY: LazyLock<Regex> = LazyLock::new(|| pattern(r"(?i)API key|provider key|\bsk-"));
static NETWORK: LazyLock<Regex> = LazyLock::new(|| pattern(r"(?i)network"));
static LIMIT: LazyLock<Regex> = LazyLock::new(|| pattern(r"(?i)rate limit|quota|more credits|usage limit"));
static SPEECH: LazyLock<Regex> = LazyLock::new(|| pattern(r"(?i)whisper|^Voice (?:couldn't start|stopped)"));
static DOWNLOAD: LazyLock<Regex> = LazyLock::new(|| pattern(r"(?i)download"));
static UNREACHABLE: LazyLock<Regex> = LazyLock::new(|| pattern(r"(?i)network|DNS|could not (?:reach|resolve)|timed out|refused|disconnected|lost the connection|fetch failed|connection failed"));
static SLOW_MODEL: LazyLock<Regex> = LazyLock::new(|| pattern(r"^The local model took more than (?:\{seconds\}|\d+) seconds to reply\. Try a smaller model or a shorter request\.$"));
static OLLAMA: LazyLock<Regex> = LazyLock::new(|| pattern(r"(?i)Start Ollama|local (?:API|server|model)|Ollama"));

/// Which kind of problem a message is. `connection` names the AI in use.
pub fn kind(message: &str, connection: &str) -> &'static str {
    let custom = connection == "custom";
    // Only whoever runs the server can put this right.
    if custom && message.starts_with("Duplicate tool request") {
        return "sameId";
    }
    if UNUSABLE.is_match(message) {
        return "unusable";
    }
    if IMPOSSIBLE.is_match(message) {
        return "impossible";
    }
    if UNSEEN.is_match(message) {
        return "unseen";
    }
    if SILENT.is_match(message) || (message.starts_with("{provider} timed out") && !custom) {
        return "failed";
    }
    if MICROPHONE.is_match(message) {
        return "microphone";
    }
    if message.contains("Accessibility in Settings") {
        return "access";
    }
    if message.contains("Windows blocked input") {
        return "protected";
    }
    if connection == "chatgpt" {
        if message.starts_with("This ChatGPT model can't hear you.") {
            return "voiceModel";
        }
        if message.starts_with("This model needs a newer Codex") {
            return "outdated";
        }
        if message.starts_with("ChatGPT refused the request") || message.starts_with("Codex can't read") {
            return "refused";
        }
        if SIGN_IN.is_match(message) {
            return "signedOut";
        }
        if USAGE.is_match(message) {
            return "limit";
        }
    }
    // Its advice names the network too, but the server did answer.
    if message.contains("server certificate") {
        return "other";
    }
    // Some services fold a lost connection into their advice about the key.
    if KEY.is_match(message) && !NETWORK.is_match(message) {
        return "key";
    }
    if LIMIT.is_match(message) {
        return "limit";
    }
    // Speech has a program of its own and its messages say what to do.
    if SPEECH.is_match(message) {
        return "other";
    }
    if connection == "here" && DOWNLOAD.is_match(message) {
        return "missing";
    }
    let local_server = ["ollama", "studio", "minicpm"].contains(&connection);
    if UNREACHABLE.is_match(message) {
        return match connection {
            "here" => "onDevice",
            _ if custom || local_server => "server",
            _ => "offline",
        };
    }
    if connection == "here" {
        return if message.contains("couldn't start") || message.contains("server") { "onDevice" } else { "other" };
    }
    if connection == "ollama" && message == "Choose an installed Ollama model with vision support." {
        return "vision";
    }
    if (connection == "ollama" || connection == "studio") && SLOW_MODEL.is_match(message) {
        return "slowModel";
    }
    if OLLAMA.is_match(message) {
        return "server";
    }
    "other"
}

/// The sheet for a failure. `service` is the AI's name. `original` is the message before translation.
pub fn trouble(message: &str, connection: &str, service: &str, original: &str) -> Sheet {
    let custom = connection == "custom";
    let id = kind(original, connection);
    let dismiss = |label| button(label, "dismiss");
    let retry = || button("Try again", "retry");
    let another = || button("Use another AI", "setup:ai");
    let (title, text, left, right): (&str, &str, Button, Button) = match id {
        "voiceModel" => ("Voice couldn't start", original, dismiss("Type instead"), Button { label: "Settings", act: "settings", page: "voice" }),
        "microphone" => ("Islet can't hear you", "Check that the microphone is on and that Islet may use it. You can still type.", dismiss("Type instead"), button("Turn on", "mic")),
        "access" => ("Islet isn't allowed to click", "Turn on \u{201c}Click and type\u{201d} and Islet will finish this for you.", dismiss("Not now"), button("Turn on", "setup:access")),
        "protected" => ("Windows blocked this step", "An app running as administrator or a security program can cause this. Check the result and finish this step before you carry on.", dismiss("Stop"), button("Carry on", "carry")),
        "signedOut" => ("ChatGPT needs you to sign in", "Sign in to carry on. Your settings are still here.", dismiss("Not now"), button("Sign in", "setup:chatgpt")),
        "outdated" => ("ChatGPT needs a newer connector", "The one on this PC is too old for this model. Islet adds its own and leaves yours as it is.", dismiss("Not now"), button("Add it", "setup:chatgpt")),
        "limit" => (
            if custom { "Your server reached its limit" } else { "You've reached your {service} limit" },
            if connection == "chatgpt" {
                if original.contains("more credits") {
                    "Upgrade your plan or add credits with ChatGPT, or use another AI. Quick commands still work."
                } else {
                    "It comes back when your plan resets. Quick commands still work."
                }
            } else if custom {
                "Check your credit there, or try again soon. Quick commands still work."
            } else {
                "Check your credit with {service}, or try again soon. Quick commands still work."
            },
            dismiss("OK"),
            another(),
        ),
        // Their own server's key goes with its address, so it has its own page.
        "key" => ("{service} didn't accept your key", "It may have been deleted or replaced. Paste a new one to carry on.", dismiss("Not now"), button("Paste a new key", if custom { "setup:server" } else { "setup:key" })),
        "offline" => ("Can't reach {service}", "Check your internet connection. Quick commands like \u{201c}Scroll down\u{201d} still work.", dismiss("OK"), retry()),
        "vision" => ("That didn't work", original, dismiss("OK"), another()),
        "slowModel" => ("Your server isn't answering", message, another(), retry()),
        "server" => (
            "Your server isn't answering",
            if ["ollama", "studio", "minicpm"].contains(&connection) { "Check that {service} is open on this PC." } else { "Check that it's on and on the same network as this PC." },
            another(),
            retry(),
        ),
        "failed" => ("That didn't work", "{service} isn't answering. Try again soon.", another(), retry()),
        "refused" => ("That didn't work", original, another(), retry()),
        "unusable" => ("That didn't work", "The AI sent something Islet can't use. Try again, or use another AI.", another(), retry()),
        "sameId" => ("That didn't work", "The AI used the same ID for two tool calls. Islet stopped so nothing happens twice. Check your server, or use another AI.", another(), retry()),
        "impossible" => ("That didn't work", "Islet can't do one of these steps. Say it another way, or use another AI.", another(), retry()),
        "unseen" => ("That didn't work", "Islet couldn't see the screen.", dismiss("OK"), retry()),
        "missing" => ("The model isn't here yet", "The download needs to finish first. Quick commands already work.", another(), button("Open the download", "setup:local")),
        "onDevice" => ("The model on this PC stopped", "Closing other large apps can help. Quick commands still work.", another(), retry()),
        _ => {
            // A country that is not served: trying again cannot help.
            let elsewhere = (["gemini", "google"].contains(&connection) && original == HERE) || (["openai", "api"].contains(&connection) && original == HERE_OPENAI);
            ("That didn't work", message, dismiss("OK"), if elsewhere { another() } else { retry() })
        }
    };
    let fill = |s: &str| s.replace("{service}", service);
    // The "other" sheet shows the message itself, untouched.
    let text = if id == "other" { message.to_string() } else { fill(text) };
    Sheet { id, title: fill(title), text, left: Some(left), right: Some(right) }
}

/// What was not done, and the offer to ask once more.
pub fn unanswered(why: &str, effect: &str) -> Sheet {
    let timeout = why == "timeout";
    let stopped = match effect {
        "send" => "Not sent",
        "pay" => "Not paid",
        "delete" => "Nothing deleted",
        "move" => "Nothing moved",
        "record" => "Not recorded",
        "run" => "Not run",
        _ => "Stopped",
    };
    Sheet {
        id: if timeout { "timeout" } else { "cancelled" },
        title: if timeout { "No answer, so Islet stopped" } else { stopped }.to_string(),
        text: if timeout { "Islet waits 24 seconds, then cancels to be safe." } else { "Everything is still as it was, in case you cancelled by accident." }.to_string(),
        left: Some(button("Discard", "dismiss")),
        right: Some(button(if timeout { "Ask me again" } else { "Try again" }, "carry")),
    }
}

/// When a step could not be confirmed.
pub fn unsure(reason: &str, can_look: bool) -> Sheet {
    let advice = match reason {
        "scroll" => "I couldn't confirm the scroll. Check whether you reached the edge or move the pointer over the list.",
        "type" => "Check the text in the field before typing again. I couldn't confirm it appeared.",
        "press" => "Check which field has the keyboard before pressing the key again.",
        "state" => "The control didn't confirm its new state. Check it before clicking again.",
        "open" => "Check whether the app opened behind another window.",
        _ => "Islet couldn't confirm the result. It stopped to avoid a second click.",
    };
    Sheet {
        id: "unsure",
        title: "Did that work?".to_string(),
        text: advice.to_string(),
        left: can_look.then(|| button("Stop", "dismiss")),
        right: Some(if can_look { button("Look again", "carry") } else { button("OK", "dismiss") }),
    }
}

#[cfg(test)]
mod tests {
    use super::*; // the code above

    #[test]
    fn names_the_problem() {
        assert_eq!(kind("Check your X API key.", "openai"), "key");
        assert_eq!(kind("X returned 503.", "openai"), "failed");
        assert_eq!(kind("{provider} request failed. Check your network and API key.", "openai"), "offline");
        assert_eq!(kind("X rate limit reached.", "openai"), "limit");
        assert_eq!(kind("Unsupported tool request.", "openai"), "unusable");
        assert_eq!(kind("Duplicate tool request.", "custom"), "sameId");
        assert_eq!(kind("Start Ollama first", "ollama"), "server");
    }

    #[test]
    fn fills_the_names() {
        let sheet = trouble("x", "openai", "OpenAI", "X rate limit reached.");
        assert_eq!(sheet.title, "You've reached your OpenAI limit");
        assert_eq!(trouble(HERE, "google", "Google", HERE).right.unwrap().act, "setup:ai");
        assert!(unsure("type", false).left.is_none());
        assert_eq!(unanswered("", "pay").title, "Not paid");
        assert!(google_location_error("User location is not supported for the API use.").is_some());
    }
}
