// Which release is a newer version, ported from app/updates.js (MIT), under Islet's name.
// Windows only. Not used by the engine yet.
// Left out: the checking flow, dialogs, download and restart (Islet publishes no releases yet).

use regex::Regex; // text patterns
use serde_json::Value; // release lists are JSON
use std::sync::LazyLock; // build a pattern once

const BAD: &str = "Unexpected release data."; // the list made no sense
const MISMATCH: &str = "The update manifest does not match the release."; // the file list is wrong

// Three numbers with dots, such as 1.20.3.
static VERSION: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(0|[1-9][0-9]{0,7})\.(0|[1-9][0-9]{0,7})\.(0|[1-9][0-9]{0,7})$").expect("fixed pattern"));

/// A release worth offering.
#[derive(Debug, PartialEq)]
pub struct Update {
    pub version: String, // its number
    pub file: String,    // the installer's name
    pub automatic: bool, // can it be installed by itself?
}

// Is version `a` higher than version `b`?
fn newer(a: &str, b: &str) -> bool {
    let numbers = |v: &str| v.split('.').map(|n| n.parse().unwrap_or(0)).collect::<Vec<u64>>(); // "1.2.3" -> [1,2,3]
    numbers(a) > numbers(b) // lists compare part by part
}

/// The highest release above `current` that has a Windows installer for `arch`.
/// Drafts, previews and differently named files are never offered.
pub fn find_update(releases: &Value, current: &str, arch: &str) -> Result<Option<Update>, &'static str> {
    let list = releases.as_array().filter(|_| VERSION.is_match(current)).ok_or(BAD)?; // must be a list
    let mut best: Option<Update> = None; // the winner so far
    for release in list {
        if release["draft"].as_bool() == Some(true) || release["prerelease"].as_bool() == Some(true) {
            continue; // not finished
        }
        let Some(version) = release["tag_name"].as_str().and_then(|t| t.strip_prefix('v')) else { continue }; // "v1.2.3"
        let Some(assets) = release["assets"].as_array() else { continue }; // its files
        if !VERSION.is_match(version) || !newer(version, best.as_ref().map_or(current, |b| &b.version)) {
            continue; // not higher
        }
        let has = |name: &str| assets.iter().any(|a| a["state"] == "uploaded" && a["name"] == name); // fully uploaded
        let file = format!("Islet-{version}-win-{arch}-Setup.exe"); // the only accepted name
        if has(&file) {
            let automatic = has("latest.yml"); // needs the file list too
            best = Some(Update { version: version.to_string(), file, automatic });
        }
    }
    Ok(best)
}

// Is this 64 bytes written as base64 (a SHA-512 fingerprint)?
fn fingerprint(text: &str) -> bool {
    text.strip_suffix("==").is_some_and(|body| body.len() == 86 && body.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'+' || b == b'/'))
}

/// The downloaded file list must name exactly the release we chose.
pub fn verify_manifest(info: &Value, target: &Update) -> Result<(), &'static str> {
    let files = info["files"].as_array().filter(|_| info["version"] == target.version.as_str()); // same version
    let good = files.is_some_and(|files| {
        !files.is_empty() && files.iter().all(|f| f["url"] == target.file.as_str() && f["sha512"].as_str().is_some_and(fingerprint)) // only our file
    });
    good.then_some(()).ok_or(MISMATCH)
}

#[cfg(test)] // only built for tests
mod tests {
    use super::*; // the code above
    use serde_json::json;

    // A release with these files.
    fn release(version: &str, names: &[&str]) -> Value {
        let assets: Vec<Value> = names.iter().map(|n| json!({ "state": "uploaded", "name": n })).collect(); // all uploaded
        json!({ "tag_name": format!("v{version}"), "assets": assets })
    }

    #[test]
    fn offers_only_a_higher_windows_release() {
        let mut preview = release("9.0.0", &["Islet-9.0.0-win-x64-Setup.exe"]); // higher, but a preview
        preview["prerelease"] = json!(true); // mark it
        let list = json!([preview, release("1.10.0", &["Islet-1.10.0-win-x64-Setup.exe", "latest.yml"]), release("1.9.0", &["Islet-1.9.0-win-x64-Setup.exe"]), release("2.0.0", &["other.exe"])]);
        let found = find_update(&list, "1.2.0", "x64").unwrap().unwrap(); // 1.10 beats 1.9
        assert_eq!((found.version.as_str(), found.automatic), ("1.10.0", true));
        assert_eq!(find_update(&list, "1.10.0", "x64"), Ok(None)); // nothing newer
        assert_eq!(find_update(&json!({}), "1.0.0", "x64"), Err(BAD)); // not a list
    }

    #[test]
    fn checks_the_file_list() {
        let target = Update { version: "1.0.1".into(), file: "a.exe".into(), automatic: true }; // chosen
        let sum = format!("{}==", "A".repeat(86)); // a well-shaped fingerprint
        let good = json!({ "version": "1.0.1", "files": [{ "url": "a.exe", "sha512": sum }] }); // matches
        assert!(verify_manifest(&good, &target).is_ok());
        let wrong = json!({ "version": "1.0.1", "files": [{ "url": "b.exe", "sha512": sum }] }); // other file
        assert_eq!(verify_manifest(&wrong, &target), Err(MISMATCH));
    }
}
