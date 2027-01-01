// Using the proxy the system has set, ported from app/proxy.js (MIT). This is the deciding
// part: which addresses may go through one, and how Windows' answer is read.
// Not used by the engine yet. Left out: live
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

// ---- Asking Windows where an address goes (the proxy of "Internet options", or its setup script). ----

// Windows' list "a:1" or "http=a:1;https=b:2" (also split by spaces) -> the one for encrypted addresses.
fn for_https(list: &str) -> Option<&str> {
    let parts = || list.split([';', ' ']).filter(|p| !p.is_empty()); // the entries, without empty ones
    parts().find_map(|p| p.strip_prefix("https=")).or_else(|| parts().find(|p| !p.contains('='))) // the https one, else the one for everything
}

// Does the "skip the proxy for" list name this host? "*" stands for anything, "<local>" for names without a dot.
fn bypassed(list: &str, host: &str) -> bool {
    let host = host.to_ascii_lowercase(); // capitals do not matter in host names
    list.split([';', ' ']).filter(|p| !p.is_empty()).any(|pattern| { // one matching entry is enough
        let pattern = pattern.to_ascii_lowercase(); // compare in small letters
        if pattern == "<local>" { // Windows' word for "plain local names"
            return !host.contains('.'); // a name without a dot
        }
        let pieces: Vec<&str> = pattern.split('*').collect(); // the fixed texts between the stars
        if pieces.len() == 1 { // no star at all
            return host == pattern; // must be exactly the same
        }
        let (first, last) = (pieces[0], pieces[pieces.len() - 1]); // what it starts and ends with
        if !host.starts_with(first) || !host[first.len()..].ends_with(last) { // start or end differs
            return false; // not this entry
        }
        let mut rest = &host[first.len()..host.len() - last.len()]; // the part between start and end
        pieces[1..pieces.len() - 1].iter().all(|piece| rest.find(piece).map(|at| rest = &rest[at + piece.len()..]).is_some()) // middle pieces, in order
    }) // end of the search
}

// The proxy Windows would use for this address, or None for a direct connection. Gives up after 2 seconds.
pub fn system_proxy(address: &url::Url) -> Option<String> {
    if direct(address) { // local or unencrypted addresses never use a proxy
        return None; // go direct
    }
    let (send, receive) = std::sync::mpsc::channel(); // carries the answer back from the helper thread
    let (url, host) = (address.to_string(), address.host_str()?.to_string()); // copies the thread can own
    std::thread::spawn(move || { // ask on the side, because a setup script can be slow
        let _ = send.send(ask_windows(&url, &host)); // nobody listening any more is fine
    }); // end of the helper thread
    receive.recv_timeout(std::time::Duration::from_secs(2)).ok().flatten() // too late = direct
}

// Windows' answer as an address of the proxy.
fn ask_windows(url: &str, host: &str) -> Option<String> {
    use windows::core::{HSTRING, PCWSTR, PWSTR}; // Windows' kinds of text
    use windows::Win32::Foundation::{GlobalFree, HGLOBAL}; // to give text memory back
    use windows::Win32::Networking::WinHttp::*; // the proxy functions

    // Copies a text Windows gave us and frees it.
    unsafe fn take(text: PWSTR) -> Option<String> {
        if text.is_null() { // Windows gave no text
            return None; // nothing to copy
        }
        let copy = text.to_string().ok(); // our own copy
        let _ = GlobalFree(Some(HGLOBAL(text.0.cast()))); // Windows expects us to free it
        copy // hand the copy back
    }
    let answer = |list: &str| for_https(list).and_then(|place| proxy_in(&format!("PROXY {place}"))); // list -> checked address
    unsafe { // calls into Windows
        let mut config = WINHTTP_CURRENT_USER_IE_PROXY_CONFIG::default(); // empty form for the user's settings
        WinHttpGetIEProxyConfigForCurrentUser(&mut config).ok()?; // Windows fills it in
        let (script, fixed, skip) = (take(config.lpszAutoConfigUrl), take(config.lpszProxy), take(config.lpszProxyBypass)); // setup script, fixed proxy, exceptions
        // A setup script (or "detect automatically") goes first.
        if script.is_some() || config.fAutoDetect.as_bool() {
            let session = WinHttpOpen(&HSTRING::from("Islet"), WINHTTP_ACCESS_TYPE_NO_PROXY, PCWSTR::null(), PCWSTR::null(), 0); // needed to run the script
            if !session.is_null() { // it opened
                let script = script.as_deref().map(HSTRING::from); // the script's address, kept alive here
                let mut options = WINHTTP_AUTOPROXY_OPTIONS::default(); // how to find the proxy
                match &script { // a known script, or search for one
                    Some(script) => {
                        options.dwFlags = WINHTTP_AUTOPROXY_CONFIG_URL; // use this script
                        options.lpszAutoConfigUrl = PCWSTR(script.as_ptr()); // where it is
                    }
                    None => {
                        options.dwFlags = WINHTTP_AUTOPROXY_AUTO_DETECT; // let Windows search
                        options.dwAutoDetectFlags = WINHTTP_AUTO_DETECT_TYPE_DHCP | WINHTTP_AUTO_DETECT_TYPE_DNS_A; // ask the router, then the name server
                    }
                }
                let mut found = WINHTTP_PROXY_INFO::default(); // empty form for the result
                let worked = WinHttpGetProxyForUrl(session, &HSTRING::from(url), &mut options, &mut found).is_ok(); // run it for this address
                let _ = WinHttpCloseHandle(session); // done with the session
                if worked { // the script answered
                    let (list, _) = (take(found.lpszProxy), take(found.lpszProxyBypass)); // take both so both are freed
                    return list.and_then(|list| answer(&list)); // no list = the script says "direct"
                }
            }
        }
        if bypassed(skip.as_deref().unwrap_or(""), host) { // the user listed this host as an exception
            return None; // go direct
        }
        answer(&fixed?) // the fixed proxy, if there is one
    }
}

#[cfg(test)]
mod ask_tests {
    use super::*; // the code above

    #[test]
    fn reads_windows_lists() {
        assert_eq!(for_https("127.0.0.1:7890"), Some("127.0.0.1:7890")); // one proxy for everything
        assert_eq!(for_https("http=a:1;https=b:2"), Some("b:2")); // picks the https one
        assert_eq!(for_https("http=a:1"), None); // only for plain addresses
        assert!(bypassed("<local>;*.corp.net", "printer") && bypassed("*.corp.net", "x.Corp.net")); // both are exceptions
        assert!(!bypassed("<local>;*.corp.net", "example.org")); // this one is not
    }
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
