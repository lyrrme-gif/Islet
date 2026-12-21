// YouTube and Spotify: search them, and play the top YouTube video. No keys needed.
use crate::engineapi::agent; // the shared web client

// Turn words into a safe piece of a web address.
pub fn encode(words: &str) -> String {
    words.trim().bytes().map(|b| match b {
        b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'-' | b'_' | b'.' => (b as char).to_string(), // safe as is
        _ => format!("%{b:02X}"), // everything else is written as %XX
    }).collect()
}

// Find the first real video in YouTube's results page: its id and title.
pub fn first_video(page: &str) -> Option<(String, String)> {
    let start = page.find("\"videoRenderer\":{\"videoId\":\"")?; // adverts use another name, so they are skipped
    let rest = &page[start + "\"videoRenderer\":{\"videoId\":\"".len()..]; // the text right after the marker
    let id: String = rest.chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_').collect(); // read the id
    if id.len() != 11 { return None; } // every YouTube id has 11 characters
    let mark = "\"title\":{\"runs\":[{\"text\":\""; // where the title begins
    let title = rest.find(mark).and_then(|i| rest[i + mark.len()..].split("\"}").next()).unwrap_or("the video"); // read the title
    Some((id, title.replace("\\u0026", "&").replace("\\\"", "\""))) // undo the two common escapes
}

// Ask YouTube for the top video of a search.
pub fn top_video(query: &str) -> Result<(String, String), String> {
    let url = format!("https://www.youtube.com/results?hl=en&search_query={}", encode(query)); // the results page
    let page = agent().get(&url)
        .set("Accept-Language", "en-US,en;q=0.9") // English page
        .set("Cookie", "CONSENT=YES+1") // skip the cookie wall
        .timeout(std::time::Duration::from_secs(8)) // do not hang
        .call().map_err(|_| "Could not reach YouTube.".to_string())?
        .into_string().map_err(|_| "Could not read YouTube's answer.".to_string())?;
    first_video(&page).ok_or_else(|| "No video found.".to_string())
}

// Play the top Spotify result (the words must already be encoded). Takes a few seconds.
pub fn spotify_play(words: &str) -> Result<String, String> {
    use std::os::windows::process::CommandExt; // to hide the console window
    let out = std::process::Command::new("powershell.exe")
        .args(["-NoProfile", "-NonInteractive", "-Command", include_str!("spotify_play.ps1")]) // the script is built into the program
        .env("ISLET_QUERY", words) // handed over as data, never as script text
        .creation_flags(0x0800_0000) // no window
        .output().map_err(|e| e.to_string())?;
    let said = String::from_utf8_lossy(&out.stdout).trim().to_string(); // the script's one sentence
    if out.status.success() { Ok(said) } else { Err("Could not start the song in Spotify.".to_string()) }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn encodes_words() { assert_eq!(encode("a b&c"), "a%20b%26c"); } // spaces and & are escaped
    #[test]
    fn reads_first_video() {
        let page = r#"x"videoRenderer":{"videoId":"abcdefghijk","title":{"runs":[{"text":"Song"}]}"#; // a tiny fake page
        assert_eq!(first_video(page), Some(("abcdefghijk".to_string(), "Song".to_string())));
        assert_eq!(first_video("nothing"), None);
    }
}
