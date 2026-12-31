// The address of a model server, ported from Opensky's app/gateway-url.js (MIT).
// Plain http is only allowed on this PC or a home / office network.
// Not used by the engine yet.

use tauri::Url; // reads web addresses
use std::sync::LazyLock; // build a pattern once
use regex::Regex; // text patterns

const BAD: &str = "Enter a base URL like https://gateway.example.com/v1 without credentials, a query or a fragment.";

/// Is it this computer?
pub fn is_loopback(host: &str) -> bool {
    ["localhost", "127.0.0.1", "[::1]"].contains(&host)
}

/// Is it an address that only exists inside a home or office network?
pub fn is_private_host(host: &str) -> bool {
    let parts: Vec<&str> = host.split('.').collect();
    let digits = |p: &&str| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit());
    if parts.len() == 4 && parts.iter().all(digits) {
        let (a, b) = (parts[0].parse().unwrap_or(0u32), parts[1].parse().unwrap_or(0u32)); // first two numbers
        return a == 10 || (a == 172 && (16..=31).contains(&b)) || (a == 192 && b == 168);
    }
    // Private IPv6 (fc00::/7, fe80::/10), and names ending in .local.
    static LOCAL: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\[(?:f[cd][0-9a-f]{2}|fe[89ab][0-9a-f]):|^[a-z0-9-]+\.local$").unwrap());
    LOCAL.is_match(host)
}

/// Checks a typed address and gives one spelling of it.
pub fn normalize_base_url(value: &str) -> Result<String, &'static str> {
    let input = value.trim();
    static START: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^https?://[^/]").unwrap()); // http or https
    let url = Url::parse(input).map_err(|_| BAD)?;
    let odd = input.chars().any(|c| c.is_whitespace() || matches!(c, '\\' | '?' | '#')); // not wanted
    if !START.is_match(input) || odd || !url.username().is_empty() || url.password().is_some() {
        return Err(BAD);
    }
    let host = url.host_str().unwrap_or("");
    if url.scheme() == "http" && !is_loopback(host) && !is_private_host(host) {
        return Err("Use an address that starts with https://. Without it, only servers on your own network are allowed.");
    }
    // A pasted chat address is accepted without doubling the route.
    let path = url.path().trim_end_matches('/');
    let path = match path.strip_suffix("/chat/completions") {
        Some(rest) => rest.trim_end_matches('/'),
        None => path,
    };
    if path.ends_with("/chat/completions") {
        return Err("Enter the base URL without repeated /chat/completions paths.");
    }
    Ok(url.origin().ascii_serialization() + path)
}

/// Where chat requests go under a base address.
pub fn chat_completions_path(root: &str) -> &'static str {
    static AZURE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^https://[a-z0-9-]+\.openai\.azure\.com$").unwrap());
    if AZURE.is_match(root) { "/openai/v1/chat/completions" } else { "/chat/completions" }
}

#[cfg(test)] // only built when testing
mod tests {
    use super::*; // everything above

    #[test]
    fn addresses() {
        assert_eq!(normalize_base_url(" https://A.example.com/v1/chat/completions/ ").unwrap(), "https://a.example.com/v1");
        assert_eq!(normalize_base_url("http://192.168.1.5:8080").unwrap(), "http://192.168.1.5:8080");
        assert!(normalize_base_url("http://example.com").is_err());
        assert!(normalize_base_url("https://user@example.com").is_err());
        assert!(is_private_host("[fd12::1]") && !is_private_host("[fd::1]"));
        assert_eq!(chat_completions_path("https://x.openai.azure.com"), "/openai/v1/chat/completions");
    }
}
