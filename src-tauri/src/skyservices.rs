// How each model service differs, ported from app/openrouter.js, deepseek.js, vercel.js,
// trustedrouter.js and the Google class of openai.js (MIT). The model lists are in skymodels.rs.
// Not used by the engine yet. Left out: the web calls themselves.

use crate::skygateway::{chat_completions_path, normalize_base_url}; // a person's own server
use crate::skymodels::quick_thinking; // which models should think less
use crate::skystream::{refusal, Trouble}; // reading a refusal
use crate::skytrouble::{google_location_error, openai_location_error}; // "not in your country"
use regex::Regex; // text patterns
use serde_json::{json, Value}; // request settings are JSON
use std::sync::LazyLock; // build a pattern once

/// The services that are reached by an address.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Service {
    OpenRouter,
    DeepSeek,
    Vercel,
    TrustedRouter,
    Google,
    OpenAi,
    Custom, // the person's own server
}

/// The name shown to people.
pub fn label(service: Service) -> &'static str {
    match service {
        Service::OpenRouter => "OpenRouter",
        Service::DeepSeek => "DeepSeek",
        Service::Vercel => "Vercel AI Gateway",
        Service::TrustedRouter => "TrustedRouter",
        Service::Google => "Google",
        Service::OpenAi => "OpenAI",
        Service::Custom => "Custom gateway",
    }
}

/// Where requests go. `base` is only read for a person's own server.
pub fn endpoint(service: Service, base: &str) -> Result<String, &'static str> {
    Ok(match service {
        Service::OpenRouter => "https://openrouter.ai/api/v1/chat/completions".into(),
        Service::DeepSeek => "https://api.deepseek.com/chat/completions".into(),
        Service::Vercel => "https://ai-gateway.vercel.sh/v1/chat/completions".into(),
        Service::TrustedRouter => "https://api.trustedrouter.com/v1/chat/completions".into(),
        Service::Google => "https://generativelanguage.googleapis.com/v1beta/openai/chat/completions".into(),
        Service::OpenAi => "https://api.openai.com/v1/responses".into(),
        Service::Custom => {
            let root = normalize_base_url(base)?; // checked and tidied
            format!("{root}{}", chat_completions_path(&root))
        }
    })
}

/// Where the list of models is, for the services that publish one.
pub fn models_url(service: Service) -> Option<&'static str> {
    match service {
        Service::OpenRouter => Some("https://openrouter.ai/api/v1/models"),
        Service::DeepSeek => Some("https://api.deepseek.com/models"),
        Service::Vercel => Some("https://ai-gateway.vercel.sh/v1/models"),
        Service::TrustedRouter => Some("https://api.trustedrouter.com/v1/models"),
        _ => None,
    }
}

/// Whether the reply should come piece by piece.
pub fn streams(service: Service) -> bool {
    service != Service::Custom
}

/// A header of this service's own.
pub fn extra_header(service: Service) -> Option<(&'static str, &'static str)> {
    (service == Service::OpenRouter).then_some(("X-Title", "Islet"))
}

/// Extra settings in the request. Short answers matter more than long thinking for one click.
pub fn options(service: Service, model: &str) -> Value {
    match service {
        Service::OpenRouter if quick_thinking(model) => json!({ "reasoning": { "effort": "low" } }),
        Service::Google => json!({ "reasoning_effort": "low" }),
        // Thinking is on by default there and would have to be sent back each turn.
        Service::DeepSeek => json!({ "thinking": { "type": "disabled" } }),
        _ => json!({}),
    }
}

/// A refused request.
#[derive(Debug, PartialEq)]
pub enum Refused {
    Say(&'static str), // a sentence of its own
    Number(Trouble),   // the usual sentence for this number
}

static USED_UP: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(?:Key|Budget) limit exceeded\b").expect("fixed pattern"));
static API_KEY: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)\bAPI key\b").expect("fixed pattern"));

/// What a refusal means for this service. `body` is the small error reply.
pub fn refused(service: Service, status: u16, body: &[u8]) -> Refused {
    let number = |status| Refused::Number(Trouble::Service(status));
    let reply = refusal(body);
    match (service, status) {
        // A used-up budget gets the same number as a blocked request.
        (Service::OpenRouter, 403) => number(if reply.limited || USED_UP.is_match(&reply.reason) { 402 } else { 403 }),
        // A new account's key works, but nothing answers without a card.
        (Service::Vercel, 403) if reply.kind == "customer_verification_required" => {
            Refused::Say("Vercel needs a payment card on your account before it answers. Add one there, then try again.")
        }
        (Service::OpenAi, 403) => reply.code.as_str().and_then(openai_location_error).map_or_else(|| number(403), Refused::Say),
        // A wrong or old key can get a 400, and a leaked one gets a 403.
        (Service::Google, 403) => number(401),
        (Service::Google, 400) => match google_location_error(&reply.reason) {
            Some(elsewhere) => Refused::Say(elsewhere),
            None => number(if API_KEY.is_match(&reply.reason) { 401 } else { 400 }),
        },
        _ => number(status),
    }
}

#[cfg(test)]
mod tests {
    use super::*; // the code above

    #[test]
    fn reads_each_refusal() {
        let number = |n| Refused::Number(Trouble::Service(n));
        assert_eq!(refused(Service::OpenRouter, 403, br#"{"error":{"message":"Key limit exceeded"}}"#), number(402));
        assert_eq!(refused(Service::OpenRouter, 403, b"{}"), number(403));
        assert!(matches!(refused(Service::Vercel, 403, br#"{"error":{"type":"customer_verification_required"}}"#), Refused::Say(_)));
        assert!(matches!(refused(Service::OpenAi, 403, br#"{"error":{"code":"unsupported_country_region_territory"}}"#), Refused::Say(_)));
        assert_eq!(refused(Service::Google, 400, br#"[{"error":{"message":"API key not valid"}}]"#), number(401));
        assert_eq!(refused(Service::Google, 403, b""), number(401));
        assert_eq!(refused(Service::DeepSeek, 429, b""), number(429));
    }

    #[test]
    fn knows_where_to_send() {
        assert!(endpoint(Service::Custom, "not an address").is_err());
        assert!(endpoint(Service::Custom, "http://localhost:1234/v1").unwrap().ends_with("/chat/completions"));
        assert_eq!(options(Service::DeepSeek, "x")["thinking"]["type"], "disabled");
        assert_eq!(options(Service::OpenRouter, "other/model"), json!({}));
        assert!(!streams(Service::Custom) && models_url(Service::Google).is_none());
    }
}
