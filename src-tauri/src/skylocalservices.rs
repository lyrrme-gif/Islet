// The checks of Opensky's app/local-services.js: which local address and which model may be used.
// Left to port: the packaged speech server and transcribing.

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

// ---- Asking the local servers (get, verifyOllama, ready, discover). ----

const WHISPER_GONE: &str = "Cannot reach whisper-server. Start it on this computer. You can still type.";

// One question to a server on this PC: GET, or POST when there is data. 3 seconds at most, never redirected.
pub fn fetch(url: &str, data: Option<Value>) -> Result<Value, String> {
    let agent = ureq::AgentBuilder::new().redirects(0).timeout(std::time::Duration::from_secs(3)).build();
    let reply = match data {
        Some(data) => agent.post(url).set("Content-Type", "application/json").send_string(&data.to_string()),
        None => agent.get(url).call(),
    };
    let reply = reply.map_err(|e| e.to_string())?; // no answer, or an error status
    if reply.status() >= 300 {
        return Err(format!("returned {}", reply.status())); // a redirect is refused
    }
    serde_json::from_str(&reply.into_string().map_err(|e| e.to_string())?).map_err(|e| e.to_string())
}

// How a question is asked ("fetch", or a stand-in in the tests).
pub type Ask<'a> = &'a dyn Fn(&str, Option<Value>) -> Result<Value, String>;

// May this Ollama model be used? Asks Ollama about it.
pub fn verify_ollama(model: &str, port: Option<&str>, ask: Ask) -> Result<(), String> {
    if !local_model(model) {
        return Err("Choose a locally installed Ollama model.".into());
    }
    let url = format!("{}/api/show", endpoint("ollama", port)?);
    let info = ask(&url, Some(serde_json::json!({ "model": model }))).map_err(|_| format!("Start Ollama and install {model} before sending a screenshot."))?;
    check_ollama(&info).map_err(str::to_string)
}

// Is this server up? (The speech server packaged with Opensky is not ported.)
pub fn ready(name: &str, port: Option<&str>, ask: Ask) -> Result<(), String> {
    let address = endpoint(name, port)?;
    let health = ask(&format!("{address}/health"), None).ok();
    let ok = health.as_ref().is_some_and(|h| h["status"] == "ok" && (name != "minicpm" || (h["engine"] == "comni" && h["opensky_local"] == true)));
    match (ok, name) {
        (true, _) => Ok(()),
        (false, "whisper") => Err(WHISPER_GONE.into()),
        (false, _) => Err(format!("Start Studio's loopback-only MiniCPM server on {address} first. See the local setup guide.")),
    }
}

// The models a local service offers. The error words say what to do.
pub fn discover(provider: &str, port: Option<&str>, ask: Ask) -> Result<Vec<String>, String> {
    match provider {
        "studio" => {
            let address = endpoint("studio", port)?;
            let data = ask(&format!("{address}/v1/models"), None).unwrap_or(Value::Null); // silence reads as "nothing loaded"
            studio_model(&data, &address).map(|id| vec![id])
        }
        "ollama" => {
            let url = format!("{}/api/tags", endpoint("ollama", port)?);
            let list = ask(&url, None).map_err(|_| "Start Ollama to list installed models.".to_string())?;
            let installed = |m: &&Value| m["remote_host"].as_str().unwrap_or("").is_empty() && m["remote_model"].as_str().unwrap_or("").is_empty();
            let models: Vec<String> = list["models"].as_array().into_iter().flatten().filter(installed)
                .filter_map(|m| m["name"].as_str().filter(|name| local_model(name)).map(str::to_string)).collect();
            if models.is_empty() {
                return Err("Install a local vision model in Ollama.".into());
            }
            Ok(models)
        }
        "minicpm" => ready("minicpm", port, ask).map(|()| Vec::new()),
        _ => Err("Unknown local provider.".into()),
    }
}

#[cfg(test)]
mod network_tests {
    use super::*; // the code above
    use serde_json::json; // stand-in answers

    #[test]
    fn only_installed_models_are_listed() {
        let answer = |_: &str, _: Option<Value>| Ok(json!({"models": [{"name": "qwen3-vl:2b"}, {"name": "big-cloud"}, {"name": "far", "remote_host": "x"}]}));
        assert_eq!(discover("ollama", None, &answer), Ok(vec!["qwen3-vl:2b".to_string()]));
    }

    #[test]
    fn a_silent_server_says_what_to_do() {
        let silent = |_: &str, _: Option<Value>| Err("refused".to_string());
        assert_eq!(ready("whisper", None, &silent), Err(WHISPER_GONE.to_string()));
        assert!(discover("studio", None, &silent).is_err_and(|e| e.starts_with("Load a vision model")));
    }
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