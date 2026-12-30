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

// Cut a text into small-letter words ("Don't Stop!" gives don, t, stop).
fn words_of(text: &str) -> Vec<String> {
    text.to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(String::from).collect()
}

// Find the asked song in a DuckDuckGo results page: its Spotify track id and its name.
pub fn pick_track(page: &str, query: &str) -> Option<(String, String)> {
    let asked: Vec<String> = words_of(query).into_iter().filter(|w| w != "by").collect(); // "by" is only glue
    for link in page.split("class=\"result__a\"").skip(1) { // one piece per result
        let Some(at) = link.find("open.spotify.com/track/") else { continue }; // not a song link
        let id: String = link[at + "open.spotify.com/track/".len()..].chars().take_while(|c| c.is_ascii_alphanumeric()).collect(); // read the id
        let Some(title) = link.split_once('>').and_then(|(_, rest)| rest.split_once("</a>")).map(|(t, _)| t) else { continue }; // the result's headline
        let title = title.replace("&#x27;", "'").replace("&#39;", "'").replace("&quot;", "\"").replace("&amp;", "&"); // undo the web escapes
        let Some((song, by)) = title.split_once(" - song") else { continue }; // "Song - song and lyrics by Artist | Spotify"
        let song = song.split(" (").next().unwrap_or(song).split(" - ").next().unwrap_or(song).trim(); // drop "(feat. X)" and "- Remastered"
        let by = by.split_once("by ").map_or("", |(_, a)| a.split(" | ").next().unwrap_or(a)); // the artist
        let (name, artist) = (words_of(song), words_of(by));
        let all_found = asked.iter().all(|w| name.contains(w) || artist.contains(w)); // nothing asked for is missing
        let song_asked = !name.is_empty() && name.iter().all(|w| asked.contains(w)); // the song was named, not only the artist
        if id.len() == 22 && all_found && song_asked { return Some((id, song.to_string())); } // a sure match
    }
    None // not sure: the Play button does it instead
}

// Run a short PowerShell script without a window; the values are handed over as data, never as script text.
pub fn powershell(script: &str, values: &[(&str, &str)]) -> Result<std::process::Output, String> {
    use std::os::windows::process::CommandExt; // to hide the console window
    std::process::Command::new("powershell.exe")
        .args(["-NoProfile", "-NonInteractive", "-Command", script])
        .envs(values.iter().copied()) // the values, as environment variables
        .creation_flags(0x0800_0000) // no window
        .output().map_err(|e| e.to_string())
}

// Search the web for the song's Spotify id (no key needed). Nothing found or blocked = None.
// PowerShell fetches the page: DuckDuckGo answers the app's own web client with a robot check.
fn find_track(query: &str) -> Option<(String, String)> {
    let script = "[Console]::OutputEncoding = [Text.Encoding]::UTF8; $ProgressPreference = 'SilentlyContinue'; (Invoke-WebRequest -UseBasicParsing -Method Post -Uri 'https://html.duckduckgo.com/html/' -Body @{q=('site:open.spotify.com/track ' + $env:ISLET_WORDS)} -UserAgent 'Mozilla/5.0 (Windows NT 10.0; Win64; x64)' -TimeoutSec 5).Content";
    let out = powershell(script, &[("ISLET_WORDS", query)]).ok()?;
    pick_track(&String::from_utf8_lossy(&out.stdout), query)
}

// The model sometimes writes a search as Some+Song+Name: with no real space, the plus signs mean spaces.
fn plain_words(query: &str) -> String {
    if query.contains(' ') { query.trim().to_string() } else { query.replace('+', " ").trim().to_string() }
}

// Play a song, artist or playlist in the Spotify app. Takes a few seconds.
pub fn spotify_play(query: &str) -> Result<String, String> {
    let plain = plain_words(query); // real spaces
    let query = plain.as_str();
    let (id, song) = find_track(query).unwrap_or_default(); // empty = no direct link
    let words = encode(query); // safe for the address
    let out = powershell(include_str!("spotify_play.ps1"), &[("ISLET_QUERY", &words), ("ISLET_WORDS", query), ("ISLET_TRACK", &id), ("ISLET_SONG", &song)])?; // the script is built into the program
    let said = String::from_utf8_lossy(&out.stdout).trim().to_string(); // the script's one sentence
    if out.status.success() { Ok(said) } else { Err("Could not start the song in Spotify.".to_string()) }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn encodes_words() { assert_eq!(encode("a b&c"), "a%20b%26c"); } // spaces and & are escaped
    #[test]
    fn plus_signs_become_spaces() {
        assert_eq!(plain_words("Hate+That+I"), "Hate That I");
        assert_eq!(plain_words("love + war"), "love + war"); // a real plus stays
    }
    #[test]
    fn picks_only_the_asked_song() {
        let page = r#"<a class="result__a" href="https://open.spotify.com/track/5Sg09MvHqNWPWsYeuY2toY">Blinding Lights - song and lyrics by The Weeknd | Spotify</a>"#; // a tiny fake result
        assert_eq!(pick_track(page, "blinding lights by the weeknd"), Some(("5Sg09MvHqNWPWsYeuY2toY".to_string(), "Blinding Lights".to_string())));
        assert_eq!(pick_track(page, "the weeknd"), None); // only the artist: leave it to Spotify's top result
        assert_eq!(pick_track(page, "blinding lights loi"), None); // a cover by someone else is refused
    }
    #[test]
    #[ignore] // needs the internet: cargo test live_track -- --ignored --nocapture
    fn live_track() { println!("{:?}", find_track("blinding lights the weeknd")); }
    #[test]
    fn reads_first_video() {
        let page = r#"x"videoRenderer":{"videoId":"abcdefghijk","title":{"runs":[{"text":"Song"}]}"#; // a tiny fake page
        assert_eq!(first_video(page), Some(("abcdefghijk".to_string(), "Song".to_string())));
        assert_eq!(first_video("nothing"), None);
    }
}
