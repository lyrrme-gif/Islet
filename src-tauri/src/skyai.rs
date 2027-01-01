// The services in the words people see, ported from app/ai.js (MIT). A key is recognised on
// this computer before anything is sent. "connection" is the id used in settings.
// Not used by the engine yet.

/// One model offered in setup.
pub struct Model {
    pub connection: &'static str,
    pub id: &'static str,
    pub name: &'static str,
    pub detail: &'static str,
    pub live: bool, // hears you directly
}

/// One company.
pub struct Company {
    pub name: &'static str,
    pub key_page: &'static str, // which key page setup opens
    pub models: &'static [Model],
}

const fn model(connection: &'static str, id: &'static str, name: &'static str, detail: &'static str) -> Model {
    Model { connection, id, name, detail, live: false }
}

const fn live(connection: &'static str, id: &'static str, name: &'static str, detail: &'static str) -> Model {
    Model { connection, id, name, detail, live: true }
}

const TERRA: &str = "Sees your screen well, and answers quickly.";
const HAIKU: &str = "Anthropic's small, quick model.";
const NEON: &str = "Google's quick model.";

/// Every company and its models.
pub const COMPANIES: [Company; 6] = [
    Company {
        name: "OpenAI",
        key_page: "api",
        models: &[
            model("openai", "gpt-6.1-terra", "GPT-6.1 Terra", "Sees your screen well. Billed separately from ChatGPT."),
            model("openai", "gpt-6.2-sol", "GPT-6.2 Sol", "Better at long tasks. Costs more."),
            live("api", "gpt-realtime-2.1", "GPT Realtime 2.1", "Hears you directly, so your voice goes to OpenAI."),
        ],
    },
    Company {
        name: "Google",
        key_page: "gemini",
        models: &[
            live("gemini", "gemini-4-live", "Gemini 4 Live", "Follows along live. Your voice and screen go to Google."),
            live("gemini", "gemini-3.8-live", "Gemini 3.8 Live", "The earlier version. Also hears you directly."),
            model("google", "gemini-4-neon", "Gemini 4 Neon", "Your voice stays on this computer."),
        ],
    },
    Company {
        name: "OpenRouter",
        key_page: "openrouter",
        models: &[
            model("openrouter", "openai/gpt-6.1-terra", "GPT-6.1 Terra", TERRA),
            model("openrouter", "anthropic/claude-haiku-5.5", "Claude Haiku 5.5", HAIKU),
            model("openrouter", "google/gemini-4-neon", "Gemini 4 Neon", NEON),
            live("routerlive", "google/gemini-3.8-live", "Gemini 3.8 Live", "Your voice and screen go to OpenRouter and Google."),
        ],
    },
    Company {
        name: "Vercel",
        key_page: "vercel",
        models: &[
            model("vercel", "openai/gpt-6.1-terra", "GPT-6.1 Terra", TERRA),
            model("vercel", "anthropic/claude-haiku-5.5", "Claude Haiku 5.5", HAIKU),
            model("vercel", "google/gemini-4-neon", "Gemini 4 Neon", NEON),
        ],
    },
    Company { name: "DeepSeek", key_page: "deepseek", models: &[model("deepseek", "deepseek-flash", "DeepSeek Flash", TERRA)] },
    Company {
        name: "TrustedRouter",
        key_page: "trustedrouter",
        models: &[model("trustedrouter", "anthropic/claude-haiku-5.5", "Claude Haiku 5.5", TERRA)],
    },
];

/// Services whose whole list can be browsed one level down.
pub const BROWSABLE: [&str; 4] = ["openrouter", "vercel", "deepseek", "trustedrouter"];

/// The ChatGPT plan's models: id, name, detail.
pub const CHAT_MODELS: [(&str, &str, &str); 3] = [
    ("gpt-6.1-terra", "GPT-6.1 Terra", "Quick, and sees your screen well."),
    ("gpt-6.2-sol", "GPT-6.2 Sol", "Better at long tasks. Uses more of your plan."),
    ("gpt-6.3-astra", "GPT-6.3 Astra", "The most capable. Uses the most of your plan."),
];

/// What a pasted key looks like.
#[derive(Debug, PartialEq)]
pub enum Recognised {
    Service(&'static str), // this company's
    Ask,                   // OpenAI or DeepSeek: they share a shape
    Unknown(bool),         // true = long enough to be a key of some kind
}

pub fn recognize(value: &str) -> Recognised {
    let key = value.trim();
    let starts = |list: &[&str]| list.iter().any(|p| key.starts_with(p));
    let found = if starts(&["sk-proj-", "sk-svcacct-", "sk-admin-"]) {
        Some("OpenAI")
    } else if starts(&["AIza", "AQ."]) {
        Some("Google")
    } else if starts(&["sk-or-"]) {
        Some("OpenRouter")
    } else if starts(&["vck_", "vck-"]) {
        Some("Vercel")
    } else if starts(&["sk-tr-v1-"]) {
        Some("TrustedRouter")
    } else {
        None
    };
    match found {
        Some(name) => Recognised::Service(name),
        None if key.starts_with("sk-") && key.len() > 8 => Recognised::Ask,
        None => Recognised::Unknown(key.len() > 8),
    }
}

pub fn company_for(connection: &str) -> Option<&'static Company> {
    COMPANIES.iter().find(|c| c.models.iter().any(|m| m.connection == connection))
}

/// The name people see for a connection.
pub fn service_name(connection: &str) -> &'static str {
    match connection {
        "chatgpt" => "ChatGPT",
        "custom" => "Your server",
        "ollama" => "Ollama",
        "studio" => "MonstarX Studio",
        "minicpm" => "MiniCPM",
        "here" => "On-device AI",
        other => company_for(other).map_or("ChatGPT", |c| c.name),
    }
}

/// A model's friendly name, or its id if we do not know it.
pub fn model_name(id: &str) -> String {
    let offered = COMPANIES.iter().flat_map(|c| c.models).map(|m| (m.id, m.name));
    let chat = CHAT_MODELS.iter().map(|m| (m.0, m.1));
    offered.chain(chat).chain([("qwen3-vl-2b", "Qwen3-VL 2B")]).find(|m| m.0 == id).map_or(id, |m| m.1).to_string()
}

pub fn is_live(connection: &str) -> bool {
    ["api", "gemini", "routerlive", "minicpm"].contains(&connection)
}

/// A live model and one that keeps speech here, for the same key.
pub fn live_pair(connection: &str) -> Option<(&'static Model, &'static Model)> {
    let models = company_for(connection)?.models;
    Some((models.iter().find(|m| m.live)?, models.iter().find(|m| !m.live)?))
}

#[cfg(test)]
mod tests {
    use super::*; // the code above

    #[test]
    fn recognises_keys_and_names() {
        assert_eq!(recognize("  sk-proj-abc "), Recognised::Service("OpenAI"));
        assert_eq!(recognize("sk-or-v1-abc"), Recognised::Service("OpenRouter"));
        assert_eq!(recognize("sk-abcdefghij"), Recognised::Ask);
        assert_eq!(recognize("hello"), Recognised::Unknown(false));
        assert_eq!(service_name("routerlive"), "OpenRouter");
        assert_eq!(service_name("nothing"), "ChatGPT");
        assert_eq!(model_name("deepseek-flash"), "DeepSeek Flash");
        assert_eq!(live_pair("google").unwrap().0.id, "gemini-4-live");
        assert!(live_pair("vercel").is_none() && is_live("api"));
    }
}
