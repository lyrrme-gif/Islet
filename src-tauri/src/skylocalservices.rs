// The checks of Opensky's app/local-services.js: which local address and which model may be used.
// Left to port: the network calls, the packaged speech server and transcribing.

use serde_json::Value; // a server's JSON answer

// The address of a local service. Only the port can be changed, and it never leaves this PC.
// `changed` is the port from the settings, when there is one.
pub fn endpoint(name: &str, changed: Option<&str>) -> Result<String, String> {
    let usual = match name {
        "studio" => "8080",
        "whisper" => "8178",
        "minicpm" => "9060",
        "ollama" => "11434",
        _ => return Err("Unknown local service.".to_string()), // nothing else is local
    };
    let port = changed.filter(|port| !port.is_empty()).unwrap_or(usual); // empty means usual
    // Digits only, no leading zero, at most 65535.
    let good = !port.starts_with('0') && port.bytes().all(|b| b.is_ascii_digit()) && port.parse::<u16>().is_ok();
    if !good {
        return Err(format!("Invalid local port for {name}."));
    }
    Ok(format!("http://127.0.0.1:{port}"))
}

// A model installed on this PC: a plain name, and never a cloud one.
pub fn local_model(model: &str) -> bool {
    let plain = |c: char| c.is_ascii_alphanumeric() || c == '_'; // letters, digits, underscore
    let shaped = model.chars().next().is_some_and(plain) // starts with one of those
        && model.len() <= 160 // not too long
        && model.chars().all(|c| plain(c) || ".:/-".contains(c)); // safe signs only
    let lower = model.to_ascii_lowercase(); // any case
    // "cloud" as a whole part of the name: after - : / . or the start, before : / . - or the end.
    let cloud = lower.match_indices("cloud").any(|(at, word)| {
        let before = lower[..at].chars().next_back(); // sign in front
        let after = lower[at + word.len()..].chars().next(); // sign behind
        before.map_or(true, |c| "-:/.".contains(c)) && after.map_or(true, |c| ":/.-".contains(c))
    });
    shaped && !cloud
}

// A Studio model name: starts with a letter or digit, then a few safe signs.
fn studio_id(id: &str) -> bool {
    id.chars().next().is_some_and(char::is_alphanumeric) // any language
        && id.chars().count() <= 160
        && id.chars().all(|c| c.is_alphanumeric() || " ._+:()/-".contains(c))
}

// The model loaded in MonstarX Studio, read from its model list. `address` is for the message.
pub fn studio_model(data: &Value, address: &str) -> Result<String, String> {
    let fail = format!("Load a vision model in MonstarX Studio and check its local API on {address}.");
    let entry = &data["data"][0]; // the first model
    let id = entry["id"].as_str().filter(|id| studio_id(id)); // a safe name
    let (Some(id), true) = (id, entry["owned_by"] == "monstarx-studio") else {
        return Err(fail); // not Studio
    };
    if entry["capabilities"]["vision"] == false {
        return Err("This Studio model can’t see the screen. For Qwen4, choose 10 GB Memory Saver or turn it off.".to_string());
    }
    Ok(id.to_string())
}

// May this Ollama model be used? `info` is Ollama's description of it.
pub fn check_ollama(info: &Value) -> Result<(), &'static str> {
    // A remote host or model means it really runs elsewhere.
    let set = |name: &str| !info[name].is_null() && info[name] != "" && info[name] != false;
    if set("remote_host") || set("remote_model") {
        return Err("Ollama cloud models are disabled in local mode.");
    }
    let sees = info["capabilities"].as_array().is_some_and(|all| all.iter().any(|one| one == "vision")); // can read pictures
    if !sees {
        return Err("Choose an installed Ollama model with vision support.");
    }
    Ok(())
}

#[cfg(test)] // only built for tests
mod tests {
    use super::*; // the functions above
    use serde_json::json; // short way to write JSON

    // Only this PC, and only a real port.
    #[test]
    fn keeps_to_this_pc() {
        assert_eq!(endpoint("ollama", None), Ok("http://127.0.0.1:11434".to_string())); // usual port
        assert!(endpoint("ollama", Some("70000")).is_err()); // too big
        assert!(endpoint("ollama", Some("1@evil.com")).is_err()); // not a number
        assert!(endpoint("web", None).is_err()); // unknown
    }

    // Cloud and remote models are refused.
    #[test]
    fn refuses_cloud_models() {
        assert!(local_model("qwen3.5:9b")); // normal
        assert!(local_model("cloudy:7b")); // the word is only a part
        assert!(!local_model("gpt-oss:120b-cloud")); // cloud
        assert!(check_ollama(&json!({"capabilities": ["vision"]})).is_ok()); // can see
        assert!(check_ollama(&json!({"capabilities": ["vision"], "remote_host": "x"})).is_err()); // remote
        assert!(studio_model(&json!({"data": [{"id": "m", "owned_by": "other"}]}), "a").is_err()); // not Studio
    }
}