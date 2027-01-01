// Which models each service offers, ported from the list filters in Opensky's
// app/providers.js, openrouter.js, deepseek.js, vercel.js and trustedrouter.js (MIT).
// Left out: fetching the lists and sending requests. Not used by the engine yet.

use regex::Regex; // text patterns
use serde_json::Value; // the lists are JSON
use std::sync::LazyLock; // build a pattern once

/// Is this a usable model name? A custom service allows more shapes.
pub fn valid_model(service: &str, model: &str) -> bool {
    if service == "custom" {
        let count = model.chars().count();
        return !model.trim().is_empty() && count <= 256 && !model.chars().any(char::is_control);
    }
    // A model on this computer through Studio can have spaces in its name.
    if service == "studio" {
        static STUDIO: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[\p{L}\p{N}][\p{L}\p{N} ._+:()/-]{0,159}$").unwrap());
        return STUDIO.is_match(model);
    }
    // These two have exactly one model each.
    if service == "minicpm" {
        return model == "MiniCPM-o 4.5";
    }
    if service == "here" {
        return model == "qwen3-vl-2b";
    }
    static PLAIN: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[~a-zA-Z0-9._:/-]{1,160}$").unwrap());
    PLAIN.is_match(model)
}

// Is `name` in this JSON list?
fn has(list: &Value, name: &str) -> bool {
    list.as_array().is_some_and(|l| l.iter().any(|v| v == name))
}

// The names that pass `keep`.
fn ids<'a>(data: &'a [Value], service: &'a str, keep: impl Fn(&Value) -> bool + 'a) -> impl Iterator<Item = (String, &'a Value)> {
    data.iter().filter_map(move |m| {
        let id = m["id"].as_str().filter(|id| valid_model(service, id))?;
        keep(m).then(|| (id.to_string(), m))
    })
}

/// OpenRouter: (name, hears audio). Models that hear come first.
pub fn router_models(data: &[Value]) -> Vec<(String, bool)> {
    let mut list: Vec<(String, bool)> = ids(data, "openrouter", |m| {
        has(&m["architecture"]["input_modalities"], "image") && has(&m["supported_parameters"], "tools")
    })
    .filter(|(id, _)| !id.ends_with(":batch"))
    .map(|(id, m)| (id, has(&m["architecture"]["input_modalities"], "audio")))
    .collect();
    list.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    list
}

/// DeepSeek: models that can see.
pub fn deepseek_models(data: &[Value]) -> Vec<String> {
    let mut list: Vec<String> = ids(data, "deepseek", |m| has(&m["input_modalities"], "image")).map(|p| p.0).collect();
    list.sort();
    list
}

/// Vercel AI Gateway: language models that see, write and use tools.
pub fn gateway_models(data: &[Value]) -> Vec<String> {
    let mut list: Vec<String> = ids(data, "vercel", |m| {
        let tools = if m["supported_parameters"].is_null() {
            has(&m["tags"], "tool-use")
        } else {
            has(&m["supported_parameters"], "tools")
        };
        m["type"] == "language" && has(&m["modalities"]["input"], "image") && has(&m["modalities"]["output"], "text") && tools
    })
    .map(|p| p.0)
    .filter(|id| !["-batch", ":batch", "/batch"].iter().any(|end| id.ends_with(end)))
    .collect();
    list.sort();
    list
}

/// TrustedRouter: the OpenRouter rules on models that write text.
pub fn trusted_router_models(data: &[Value]) -> Vec<String> {
    let eligible: Vec<Value> = data
        .iter()
        .filter(|m| {
            m["architecture"]["input_modalities"].is_array()
                && has(&m["architecture"]["output_modalities"], "text")
                && m["supported_parameters"].is_array()
        })
        .cloned()
        .collect();
    let mut list: Vec<String> = router_models(&eligible).into_iter().map(|p| p.0).collect();
    list.sort();
    list.dedup();
    list
}

/// Models on OpenRouter that should think only briefly.
pub fn quick_thinking(model: &str) -> bool {
    ["google/gemini-3.5-flash", "google/gemini-4-neon"].contains(&model) || model.starts_with("openai/gpt-6")
}

/// One of ChatGPT's (Codex) models.
pub struct CodexModel {
    pub id: String,                   // its name
    pub audio: bool,                  // can it hear?
    pub preferred: bool,              // the service's own choice
    pub tiers: Vec<(String, String)>, // faster modes: name in code, name shown
}

/// Codex models that can see. Hearing ones come first, then the preferred one.
pub fn codex_models(data: &[Value]) -> Vec<CodexModel> {
    let mut list: Vec<CodexModel> = data
        .iter()
        .filter_map(|m| {
            let id = m["model"].as_str().filter(|id| valid_model("chatgpt", id))?;
            let hidden = m["hidden"].as_bool().unwrap_or(false);
            if !has(&m["inputModalities"], "image") || hidden {
                return None;
            }
            let tiers = m["serviceTiers"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|t| {
                    let id = t["id"].as_str().filter(|id| ["priority", "ultrafast"].contains(id))?;
                    Some((id.to_string(), t["name"].as_str().unwrap_or(id).to_string()))
                })
                .collect();
            Some(CodexModel { id: id.to_string(), audio: has(&m["inputModalities"], "audio"), preferred: m["isDefault"] == true, tiers })
        })
        .collect();
    list.sort_by_key(|m| (!m.audio, !m.preferred)); // false sorts first
    list
}
#[cfg(test)] // only built when testing
mod tests {
    use super::*; // everything above
    use serde_json::json;

    #[test]
    fn lists() {
        let see = |id: &str, extra: &str| json!({"id": id, "architecture": {"input_modalities": ["image", extra], "output_modalities": ["text"]}, "supported_parameters": ["tools"]});
        let data = vec![see("b/x", "text"), see("a/y:batch", "text"), see("c/z", "audio")];
        assert_eq!(router_models(&data), vec![("c/z".to_string(), true), ("b/x".to_string(), false)]);
        assert_eq!(trusted_router_models(&data), vec!["b/x", "c/z"]);
        assert!(valid_model("custom", "@org/model+vision") && !valid_model("openrouter", "a b"));
    }
}
