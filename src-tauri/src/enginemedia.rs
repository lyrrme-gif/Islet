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

// Is this Spotify page headline surely the asked song? Gives the song's name if so. The headline looks like "Song - song and lyrics by Artist | Spotify".
fn sure_song(title: &str, query: &str) -> Option<String> {
    let asked: Vec<String> = words_of(query).into_iter().filter(|w| w != "by").collect(); // "by" is only glue
    let title = title.replace("&#x27;", "'").replace("&#39;", "'").replace("&quot;", "\"").replace("&amp;", "&"); // undo the web escapes
    let at = title.to_ascii_lowercase().find(" - song")?; // Spotify writes "song" or "Song"
    let (song, by) = (&title[..at], &title[at..]); // the name, and the rest
    let song = song.split(" (").next().unwrap_or(song).split(" - ").next().unwrap_or(song).trim(); // drop "(feat. X)" and "- Remastered"
    let by = by.split_once("by ").map_or("", |(_, a)| a.split(" | ").next().unwrap_or(a)); // the artist
    let (name, artist) = (words_of(song), words_of(by));
    let all_found = asked.iter().all(|w| name.contains(w) || artist.contains(w)); // nothing asked for is missing
    let song_asked = !name.is_empty() && name.iter().all(|w| asked.contains(w)); // the song was named, not only the artist
    (all_found && song_asked).then(|| song.to_string())
}

// Find the asked song in a DuckDuckGo results page: its Spotify track id and its name.
pub fn pick_track(page: &str, query: &str) -> Option<(String, String)> {
    for link in page.split("class=\"result__a\"").skip(1) { // one piece per result
        let Some(at) = link.find("open.spotify.com/track/") else { continue }; // not a song link
        let id: String = link[at + "open.spotify.com/track/".len()..].chars().take_while(|c| c.is_ascii_alphanumeric()).collect(); // read the id
        let Some(title) = link.split_once('>').and_then(|(_, rest)| rest.split_once("</a>")).map(|(t, _)| t) else { continue }; // the result's headline
        let Some(song) = sure_song(title, query) else { continue }; // not surely the asked song
        if id.len() == 22 { return Some((id, song)); } // a sure match
    }
    None // not sure
}

// Read lines of "id <tab> headline" and take the first one that is surely the asked song.
fn pick_line(lines: &str, query: &str) -> Option<(String, String)> {
    lines.lines().filter_map(|line| line.split_once('\t')).find_map(|(id, title)| sure_song(title, query).map(|song| (id.to_string(), song)))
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
    let script = "[Console]::OutputEncoding = [Text.Encoding]::UTF8; $ProgressPreference = 'SilentlyContinue'; (Invoke-WebRequest -UseBasicParsing -Method Post -Uri 'https://html.duckduckgo.com/html/' -Body @{q=('site:open.spotify.com/track ' + $env:ISLET_WORDS)} -UserAgent 'Mozilla/5.0 (Windows NT 10.0; Win64; x64)' -TimeoutSec 2).Content";
    let ask = |script: &str| powershell(script, &[("ISLET_WORDS", query)]).map(|out| String::from_utf8_lossy(&out.stdout).into_owned()).unwrap_or_default();
    pick_track(&ask(script), query).or_else(|| pick_line(&ask(YAHOO), query)) // DuckDuckGo often shows a robot check: then ask Yahoo
}

// The second search: Yahoo gives song links, then each link's own Spotify page gives its headline (so a cover is not taken by mistake). Prints "id <tab> headline" lines.
const YAHOO: &str = r#"[Console]::OutputEncoding = [Text.Encoding]::UTF8; $ProgressPreference = 'SilentlyContinue'; $page = (Invoke-WebRequest -UseBasicParsing -Uri ('https://search.yahoo.com/search?p=' + [uri]::EscapeDataString('site:open.spotify.com/track ' + $env:ISLET_WORDS)) -UserAgent 'Mozilla/5.0 (Windows NT 10.0; Win64; x64)' -TimeoutSec 2).Content; [regex]::Matches([uri]::UnescapeDataString($page), 'open\.spotify\.com/(?:intl-[a-z]+/)?track/([A-Za-z0-9]{22})') | ForEach-Object { $_.Groups[1].Value } | Select-Object -Unique -First 2 | ForEach-Object { $r = Invoke-WebRequest -UseBasicParsing -Uri ('https://open.spotify.com/track/' + $_) -UserAgent 'Islet' -TimeoutSec 2; $html = [Text.Encoding]::UTF8.GetString($r.RawContentStream.ToArray()); $_ + [char]9 + [regex]::Match($html, '<title>(.*?)</title>').Groups[1].Value }"#;

// The model sometimes writes a search as Some+Song+Name: with no real space, the plus signs mean spaces.
fn plain_words(query: &str) -> String {
    if query.contains(' ') { query.trim().to_string() } else { query.replace('+', " ").trim().to_string() }
}

// The file that remembers which song id each request played: one "words <tab> id <tab> song" line per song.
fn ids_file() -> std::path::PathBuf {
    std::path::PathBuf::from(std::env::var("APPDATA").unwrap_or_default()).join("Islet").join("spotify_ids.tsv")
}

// Look up a request in those lines (the newest line wins).
fn known_track(lines: &str, key: &str) -> Option<(String, String)> {
    lines.lines().rev().find_map(|line| {
        let mut part = line.split('\t'); // words, id, song
        if part.next()? != key { return None; } // another request
        Some((part.next()?.to_string(), part.next()?.to_string()))
    })
}

// The words for Spotify's search link: Spotify shows %20 as a + sign, so a non-breaking space (%C2%A0) is sent instead.
pub fn search_words(query: &str) -> String {
    encode(&plain_words(query)).replace("%20", "%C2%A0")
}

// Play a song, artist or playlist in the Spotify app.
pub fn spotify_play(query: &str) -> Result<String, String> {
    let plain = plain_words(query); // real spaces
    let query = plain.as_str();
    let key = words_of(query).join(" "); // the same request, however it is written
    let saved = std::fs::read_to_string(ids_file()).unwrap_or_default(); // the songs played before
    let known = known_track(&saved, &key); // played before: no searching at all
    let (id, song) = known.clone().or_else(|| find_track(query)).unwrap_or_default(); // empty = the script reads it from Spotify
    let words = search_words(query); // safe for the address, shown with real spaces
    let out = powershell(include_str!("spotify_play.ps1"), &[("ISLET_QUERY", &words), ("ISLET_WORDS", query), ("ISLET_TRACK", &id), ("ISLET_SONG", &song)])?; // the script is built into the program
    let text = String::from_utf8_lossy(&out.stdout).into_owned(); // what the script said
    if let Some(found) = text.lines().find_map(|line| line.trim().strip_prefix("ID\t")) { // the direct link worked
        if known.map_or(true, |(old, _)| !found.starts_with(&old)) { // not remembered yet
            let file = ids_file(); // where to keep it
            if let Some(folder) = file.parent() { let _ = std::fs::create_dir_all(folder); } // make the folder
            let _ = std::fs::write(file, format!("{saved}{key}\t{found}\n")); // add the line
        }
    }
    let said = text.lines().next().unwrap_or("").trim().to_string(); // the first line is the sentence
    if out.status.success() { Ok(said) } else { Err("Could not start the song in Spotify.".to_string()) }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn remembers_songs() { assert_eq!(known_track("a b\tOLD\tS\na b\tNEW\tS\n", "a b"), Some(("NEW".into(), "S".into()))); assert_eq!(known_track("a b\tOLD\tS\n", "a"), None); } // the newest line wins
    #[test]
    fn spotify_search_has_no_plus() { assert_eq!(search_words("a+b"), "a%C2%A0b"); } // spaces go as non-breaking spaces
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
    fn live_track() { println!("FOUND {:?} {:?}", find_track("Hate That I Made You Love Me"), find_track("blinding lights the weeknd")); }
    #[test]
    fn picks_from_lines() {
        let lines = "AAA\tSong - song and lyrics by Someone Else | Spotify\nBBB\thate that i made you love me - Song, Lyrics, and Music Video by Ariana Grande | Spotify"; // a tiny fake answer
        assert_eq!(pick_line(lines, "Hate That I Made You Love Me"), Some(("BBB".to_string(), "hate that i made you love me".to_string())));
    }
    #[test]
    fn reads_first_video() {
        let page = r#"x"videoRenderer":{"videoId":"abcdefghijk","title":{"runs":[{"text":"Song"}]}"#; // a tiny fake page
        assert_eq!(first_video(page), Some(("abcdefghijk".to_string(), "Song".to_string())));
        assert_eq!(first_video("nothing"), None);
    }
}
