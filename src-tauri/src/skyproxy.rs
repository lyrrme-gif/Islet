// Using the proxy the system has set, ported from app/proxy.js (MIT). This is the deciding
// part: which addresses may go through one, and how Windows' answer is read.
// Not used by the engine yet. Left out: asking Windows where an address goes, and live
// connections. Node-only pieces have no match here.

use crate::skygateway::is_loopback; // is it this computer?

/// Passed to programs we start, so they skip the proxy for this computer.
pub const LOCAL: &str = "localhost,127.0.0.1,[::1],::1";

/// Without encryption a proxy could read keys and screenshots, so only encrypted
/// addresses outside this computer may use one.
pub fn direct(address: &url::Url) -> bool {
    !["https", "wss"].contains(&address.scheme()) || address.host_str().map_or(true, is_loopback)
}

/// The system answers in order of preference, such as "PROXY 127.0.0.1:7890; DIRECT".
pub fn proxy_in(answer: &str) -> Option<String> {
    for part in answer.split(';') {
        let mut words = part.split_whitespace();
        let kind = words.next().unwrap_or("").to_ascii_lowercase();
        if kind == "direct" {
            break;
        }
        let scheme = match kind.as_str() {
            "proxy" => "http://",
            "https" => "https://",
            _ => continue, // other kinds cannot be used
        };
        let Some(place) = words.next() else { continue };
        if let Ok(url) = url::Url::parse(&format!("{scheme}{place}")) {
            if url.host_str().is_some() {
                return Some(url.origin().ascii_serialization());
            }
        }
    }
    None
}

/// For a program that we start. What somebody set by hand goes first.
pub fn proxy_variables<'a>(set: impl IntoIterator<Item = &'a str>, proxy: Option<&str>) -> Vec<(&'static str, String)> {
    let Some(proxy) = proxy else { return Vec::new() };
    let by_hand = set.into_iter().any(|name| ["http_proxy", "https_proxy", "all_proxy"].iter().any(|p| name.eq_ignore_ascii_case(p)));
    if by_hand {
        return Vec::new();
    }
    vec![("HTTPS_PROXY", proxy.to_string()), ("NO_PROXY", LOCAL.to_string())]
}

#[cfg(test)]
mod tests {
    use super::*; // the code above

    #[test]
    fn reads_the_answer() {
        assert_eq!(proxy_in("PROXY 127.0.0.1:7890; DIRECT").as_deref(), Some("http://127.0.0.1:7890"));
        assert_eq!(proxy_in("SOCKS x:1; HTTPS proxy.example:443").as_deref(), Some("https://proxy.example"));
        assert_eq!(proxy_in("DIRECT; PROXY a:1"), None);
        assert_eq!(proxy_in(""), None);
    }

    #[test]
    fn keeps_plain_and_local_addresses_direct() {
        let url = |s: &str| url::Url::parse(s).unwrap();
        assert!(direct(&url("http://example.org")) && direct(&url("https://127.0.0.1/x")));
        assert!(!direct(&url("https://example.org")));
        assert!(proxy_variables(["Https_Proxy"], Some("http://a")).is_empty());
        assert_eq!(proxy_variables(["PATH"], Some("http://a")).len(), 2);
    }
}
