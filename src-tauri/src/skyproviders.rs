// Settings about model services and their keys, ported from app/providers.js (MIT). The model
// list filters and valid_model are in skymodels.rs. Settings are one JSON object. Encrypting
// is the caller's job. Not used by the engine yet.
// Names here say OPENSKY_ as in the original, so a person's existing settings keep working.

use crate::skygateway::normalize_base_url; // checks a person's own server address
use crate::skylanguages::language_code; // a language we know
use crate::skymodels::valid_model; // is this model name allowed?
use serde_json::{json, Map, Value}; // settings are JSON
use std::collections::HashMap; // the computer's variables

type Config = Map<String, Value>; // the saved settings

/// How often the person is asked first.
const REVIEW_MODES: [&str; 3] = ["matters", "all", "never"];

pub fn review_level(config: &Config) -> &str {
    config.get("reviewMode").and_then(Value::as_str).filter(|m| REVIEW_MODES.contains(m)).unwrap_or("matters")
}

/// An old version saved "all" for everyone. Move it once.
pub fn ask_less(mut config: Config) -> Config {
    if config.get("reviewMode").and_then(Value::as_str) == Some("all") && !config.contains_key("asksLess") {
        config.insert("reviewMode".into(), json!("matters"));
        config.insert("asksLess".into(), json!(false));
    }
    config
}

// Is this setting on, the way JavaScript counts it?
fn on(config: &Config, key: &str) -> bool {
    match config.get(key) {
        None | Some(Value::Null) => false,
        Some(Value::Bool(b)) => *b,
        Some(Value::String(s)) => !s.is_empty(),
        Some(_) => true,
    }
}

/// Opening the bar starts listening, unless turned off. A live conversation waits for a yes.
pub fn listens_on_open(config: &Config, voice_here: bool, direct: bool) -> bool {
    config.get("voice") != Some(&json!(false)) && config.get("autoListen").and_then(Value::as_bool).unwrap_or(voice_here && !direct)
}

/// The name shown for a connection.
pub fn name(id: &str) -> &'static str {
    match id {
        "openai" | "api" => "OpenAI",
        "google" | "gemini" => "Google",
        "vercel" => "Vercel AI Gateway",
        "deepseek" => "DeepSeek",
        "custom" => "OpenAI-compatible API",
        "openrouter" | "routerlive" => "OpenRouter",
        "trustedrouter" => "TrustedRouter",
        _ => "",
    }
}

const IDS: [&str; 10] = ["openai", "google", "api", "vercel", "deepseek", "custom", "openrouter", "trustedrouter", "routerlive", "gemini"];

// Where a service's saved key is. Two ways to use one service share its key.
fn slot(id: &str) -> Option<&'static str> {
    Some(match id {
        "openai" | "api" => "secret",
        "google" | "gemini" => "geminiSecret",
        "vercel" => "gatewaySecret",
        "deepseek" => "deepseekSecret",
        "custom" => "customSecret",
        "openrouter" | "routerlive" => "routerSecret",
        "trustedrouter" => "trustedRouterSecret",
        _ => return None,
    })
}

// The computer variable that can hold a service's key.
fn variable(id: &str) -> Option<&'static str> {
    Some(match id {
        "openai" | "api" => "OPENAI_API_KEY",
        "google" | "gemini" | "GEMINI" => "GEMINI_API_KEY",
        "vercel" => "AI_GATEWAY_API_KEY",
        "deepseek" => "DEEPSEEK_API_KEY",
        "custom" => "OPENSKY_CUSTOM_API_KEY",
        "openrouter" | "routerlive" => "OPENROUTER_API_KEY",
        "trustedrouter" => "TRUSTEDROUTER_API_KEY",
        _ => return None,
    })
}

/// Take the keys out of the variables, so programs we start do not get them.
pub fn take_provider_environment(env: &mut HashMap<String, String>) -> HashMap<String, String> {
    let names: Vec<&str> = IDS.iter().filter_map(|id| variable(id)).collect();
    let settings = names.iter().copied().chain(["OPENSKY_CUSTOM_BASE_URL", "OPENSKY_MODEL"]).filter_map(|n| env.get(n).map(|v| (n.to_string(), v.clone()))).collect();
    // Windows does not care about capital letters in these names.
    env.retain(|key, _| {
        let upper = key.to_uppercase();
        !names.contains(&upper.as_str()) && !upper.ends_with("_API_KEY")
    });
    settings
}

/// Which live models are supported.
pub fn live_models(id: &str) -> Option<&'static [&'static str]> {
    match id {
        "gemini" => Some(&["gemini-4-live", "gemini-3.8-live"]),
        "routerlive" => Some(&["google/gemini-3.8-live"]),
        _ => None,
    }
}

/// Button names make Gemini Live click worse, and MiniCPM cannot click.
pub fn shares_names(id: &str) -> bool {
    id != "gemini" && id != "minicpm"
}

/// The model used until another is chosen. None = no such connection.
pub fn default_model(id: &str) -> Option<&'static str> {
    Some(match id {
        "openai" => "gpt-6.1-terra",
        "google" => "gemini-4-neon",
        "api" => "gpt-realtime-2.1",
        "vercel" | "openrouter" => "openai/gpt-6.1-terra",
        "deepseek" => "deepseek-flash",
        "trustedrouter" => "anthropic/claude-haiku-5.5",
        "gemini" => "gemini-4-live",
        "routerlive" => "google/gemini-3.8-live",
        "here" => "qwen3-vl-2b",
        "ollama" => "qwen3-vl:2b-instruct",
        "minicpm" => "MiniCPM-o 4.5",
        "custom" | "studio" | "chatgpt" => "",
        _ => return None,
    })
}

// A variable that is there and not empty.
fn set<'a>(env: &'a HashMap<String, String>, id: &str) -> Option<&'a str> {
    env.get(variable(id)?).map(String::as_str).filter(|v| !v.is_empty())
}

/// The first service that has a key. The order stays, so a new key does not reroute.
pub fn available_key(config: &Config, env: &HashMap<String, String>) -> Option<&'static str> {
    ["gemini", "api", "openrouter", "vercel", "deepseek", "trustedrouter"].into_iter().find(|id| set(env, id).is_some() || slot(id).is_some_and(|s| on(config, s)))
}

// A custom key only applies to its own address.
fn custom_env_root(env: &HashMap<String, String>) -> String {
    if set(env, "custom").is_none() {
        return String::new();
    }
    env.get("OPENSKY_CUSTOM_BASE_URL").and_then(|u| normalize_base_url(u).ok()).unwrap_or_default()
}

fn entered(config: &Config) -> Vec<String> {
    config.get("enteredKeys").and_then(Value::as_array).map(|a| a.iter().filter_map(|v| v.as_str().map(String::from)).collect()).unwrap_or_default()
}

/// The variable whose key counts now. A key set on the computer comes before a saved one,
/// unless somebody entered theirs while it was set.
pub fn active_variable(id: &str, config: &Config, env: &HashMap<String, String>) -> Option<&'static str> {
    if id == "custom" {
        let base = config.get("customBaseUrl").and_then(Value::as_str).unwrap_or("");
        if base.is_empty() || base != custom_env_root(env) {
            return None;
        }
    }
    let slot = slot(id)?;
    if on(config, slot) && entered(config).iter().any(|e| e == slot) {
        return None;
    }
    set(env, id).and(variable(id))
}

/// Without the saved key, the one set on the computer counts again.
pub fn forget_key(mut config: Config, slot: &str) -> Config {
    config.remove(slot);
    let rest: Vec<String> = entered(&config).into_iter().filter(|e| e != slot).collect();
    config.remove("enteredKeys");
    if !rest.is_empty() {
        config.insert("enteredKeys".into(), json!(rest));
    }
    config
}

// Keys that clearly belong to another service.
fn wrong_key(id: &str, key: &str) -> Option<&'static str> {
    let any = |list: &[&str]| list.contains(&id);
    let starts = |list: &[&str]| list.iter().any(|p| key.starts_with(p));
    if id != "trustedrouter" && id != "custom" && starts(&["sk-tr-v1-"]) {
        return Some("Choose TrustedRouter for this key.");
    }
    if id != "vercel" && id != "custom" && starts(&["vck_", "vck-"]) {
        return Some("Choose Vercel AI Gateway for this key.");
    }
    if id == "vercel" && starts(&["sk-", "AIza", "AQ.", "vcp_"]) {
        return Some("Use a Vercel AI Gateway API key.");
    }
    if any(&["openai", "api", "deepseek", "trustedrouter"]) && starts(&["sk-or-"]) {
        return Some("Choose OpenRouter for this key.");
    }
    if any(&["deepseek", "trustedrouter"]) && starts(&["sk-proj-"]) {
        return Some("Choose OpenAI for this key.");
    }
    if slot(id) == Some("routerSecret") && !starts(&["sk-or-"]) {
        return Some("Use an OpenRouter key beginning with sk-or-.");
    }
    if any(&["gemini", "google"]) && starts(&["sk-"]) {
        return Some("Use a Gemini API key from Google AI Studio.");
    }
    if any(&["openai", "api", "deepseek", "trustedrouter"]) && starts(&["AIza", "AQ."]) {
        return Some("Choose Google for this key.");
    }
    None
}

// A model that runs on this computer, not in a cloud.
fn local_model(model: &str) -> bool {
    let shape = regex::Regex::new(r"^[0-9A-Za-z_][0-9A-Za-z_.:/-]{0,159}$").expect("fixed pattern");
    let cloud = regex::Regex::new(r"(?i)(?:^|[-:/.])cloud(?:$|[:/.-])").expect("fixed pattern");
    shape.is_match(model) && !cloud.is_match(model)
}

/// What the settings page sends.
#[derive(Default)]
pub struct Prefs {
    pub provider: String,
    pub model: String,
    pub key: String,    // empty = unchanged
    pub remove: bool,   // forget the saved key
    pub base_url: String,
    pub slow: bool,
    pub review_mode: String,
    pub share_controls: bool,
    pub local_voice: Option<bool>,
    pub speed: String,
    pub language: Option<String>,
    pub preferences: String,
    pub auto_listen: Option<bool>,
}

/// The new settings, or why they cannot be saved. `encrypt` gives the text to store, or
/// nothing if the system's key store is locked.
pub fn save_config(config: &Config, prefs: &Prefs, env: &HashMap<String, String>, encrypt: impl Fn(&str) -> Option<String>) -> Result<Config, String> {
    let id = prefs.provider.as_str();
    let model = prefs.model.as_str();
    if default_model(id).is_none() {
        return Err("Unknown connection.".into());
    }
    // Studio names can hold spaces; skymodels knows each service's rule.
    if !valid_model(id, model) {
        return Err("Choose a model first.".into());
    }
    if id == "ollama" && !local_model(model) {
        return Err("Use a locally installed model.".into());
    }
    if live_models(id).is_some_and(|m| !m.contains(&model)) {
        return Err("Select a supported Gemini Live model.".into());
    }
    let custom = id == "custom";
    let root = if custom { Some(normalize_base_url(&prefs.base_url)?) } else { None };
    let old = |key: &str| config.get(key).and_then(Value::as_str);
    // A new connection must not silently keep "never ask".
    let changed = old("provider").is_some_and(|p| !p.is_empty() && (id != p || (custom && root.as_deref() != old("customBaseUrl"))));
    let mut next = config.clone();
    let mut models = config.get("models").and_then(Value::as_object).cloned().unwrap_or_default();
    models.insert(id.into(), json!(model));
    next.insert("provider".into(), json!(id));
    next.insert("models".into(), Value::Object(models));
    next.insert("slow".into(), json!(prefs.slow));
    let mode = if REVIEW_MODES.contains(&prefs.review_mode.as_str()) { prefs.review_mode.clone() } else { review_level(config).to_string() };
    next.insert("reviewMode".into(), json!(if changed && mode == "never" { "matters".to_string() } else { mode }));
    next.insert("shareControls".into(), json!(shares_names(id) && prefs.share_controls));
    let local_voice = prefs.local_voice.filter(|_| id == "chatgpt").unwrap_or_else(|| on(config, "localVoice"));
    next.insert("localVoice".into(), json!(local_voice));
    if id == "chatgpt" {
        let speed = if ["priority", "ultrafast"].contains(&prefs.speed.as_str()) { prefs.speed.as_str() } else { "" };
        next.insert("speed".into(), json!(speed));
    }
    let language = prefs.language.as_deref().or(old("language")).unwrap_or("");
    next.insert("language".into(), json!(language_code(language)));
    next.insert("preferences".into(), json!(prefs.preferences.chars().take(3000).collect::<String>()));
    next.insert("onboarded".into(), json!(true));
    if let Some(listen) = prefs.auto_listen {
        next.insert("autoListen".into(), json!(listen));
    }
    if let Some(root) = root {
        let moved = old("customBaseUrl") != Some(root.as_str());
        let had_one = old("customBaseUrl").is_some_and(|u| !u.is_empty());
        next.insert("customBaseUrl".into(), json!(root));
        if moved {
            next = forget_key(next, "customSecret");
            if had_one {
                next.insert("shareControls".into(), json!(false));
                next.insert("autoListen".into(), json!(false));
            }
        }
    }
    if let Some(slot) = slot(id) {
        if prefs.remove {
            next = forget_key(next, slot);
        }
        if !prefs.key.is_empty() {
            // Someone who enters a key wants that one, whatever is set already.
            let replaces = active_variable(id, &next, env).is_some();
            if let Some(problem) = wrong_key(id, &prefs.key) {
                return Err(problem.into());
            }
            let secret = if custom { format!("{}\n{}", next["customBaseUrl"].as_str().unwrap_or(""), prefs.key) } else { prefs.key.clone() };
            let stored = encrypt(&secret).ok_or_else(|| {
                if custom {
                    "Unlock the system key store or set both OPENSKY_CUSTOM_BASE_URL and OPENSKY_CUSTOM_API_KEY.".to_string()
                } else {
                    format!("Unlock the system key store or set {}.", variable(id).unwrap_or(""))
                }
            })?;
            next.insert(slot.into(), json!(stored));
            if replaces {
                let mut list = entered(&next);
                list.push(slot.into());
                next.insert("enteredKeys".into(), json!(list));
            }
        }
        if !custom && set(env, id).is_none() && !on(&next, slot) && !prefs.remove {
            return Err(format!("Enter your {} API key.", name(id)));
        }
        if prefs.remove && prefs.key.is_empty() {
            next.insert("autoListen".into(), json!(false));
        }
    }
    Ok(next)
}

#[cfg(test)]
mod tests {
    use super::*; // the code above

    fn prefs(provider: &str, model: &str, key: &str) -> Prefs {
        Prefs { provider: provider.into(), model: model.into(), key: key.into(), ..Prefs::default() }
    }

    #[test]
    fn saves_a_key_and_refuses_a_wrong_one() {
        let none = HashMap::new();
        let lock = |s: &str| Some(format!("x{s}"));
        let saved = save_config(&Config::new(), &prefs("openai", "gpt-6.1-terra", "sk-abc"), &none, lock).unwrap();
        assert_eq!(saved["secret"], "xsk-abc");
        assert_eq!(saved["reviewMode"], "matters");
        assert_eq!(save_config(&Config::new(), &prefs("openai", "m", "sk-or-1"), &none, lock).unwrap_err(), "Choose OpenRouter for this key.");
        assert_eq!(save_config(&Config::new(), &prefs("openai", "m", ""), &none, lock).unwrap_err(), "Enter your OpenAI API key.");
        assert!(save_config(&Config::new(), &prefs("openai", "m", "sk-a"), &none, |_| None).is_err());
        assert!(save_config(&Config::new(), &prefs("ollama", "big:cloud", ""), &none, lock).is_err());
    }

    #[test]
    fn a_new_connection_asks_again() {
        let config = json!({ "provider": "openai", "reviewMode": "never", "secret": "s", "geminiSecret": "g" });
        let next = save_config(config.as_object().unwrap(), &prefs("google", "gemini-4-neon", ""), &HashMap::new(), |_| None).unwrap();
        assert_eq!(next["reviewMode"], "matters");
    }

    #[test]
    fn variables_and_entered_keys() {
        let mut env: HashMap<String, String> = [("OPENAI_API_KEY", "e"), ("Other_Api_Key", "o"), ("PATH", "p")].map(|(k, v)| (k.to_string(), v.to_string())).into();
        let taken = take_provider_environment(&mut env);
        assert_eq!(env.keys().collect::<Vec<_>>(), ["PATH"]);
        assert_eq!(active_variable("openai", &Config::new(), &taken), Some("OPENAI_API_KEY"));
        let config = json!({ "secret": "s", "enteredKeys": ["secret"] });
        let config = config.as_object().unwrap().clone();
        assert_eq!(active_variable("api", &config, &taken), None);
        assert!(!forget_key(config, "secret").contains_key("enteredKeys"));
    }

    #[test]
    fn old_settings_ask_only_when_it_matters() {
        let config = json!({ "reviewMode": "all" });
        assert_eq!(ask_less(config.as_object().unwrap().clone())["reviewMode"], "matters");
    }
}
