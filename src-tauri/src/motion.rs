// motion.rs: finds the MOVING COVER of a song: the short looping video Apple Music shows for some albums. No account and no key: the public iTunes search finds the album, the album's web page names the video, and the video's lists name one plain .mp4 file. The page asks with the command motion_get.

// A small map (name -> answer) to remember what was already looked up.
use std::collections::HashMap;
// A lock, so two lookups cannot change the map at the same time, and a box that is filled once.
use std::sync::{Mutex, OnceLock};
// The same web-call tool the lyrics use.
use crate::lyrics::agent;

// Apple's pages are made for browsers, so we introduce ourselves as one.
const BROWSER: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/140.0 Safari/537.36";
// The picture width we like: sharp enough for the card, light for the graphics chip.
const WANTED_WIDTH: i64 = 486;

// The answers of this run: song -> video address ("" = this song has none).
fn memory() -> &'static Mutex<HashMap<String, String>> {
    // Made the first time somebody asks.
    static MEMORY: OnceLock<Mutex<HashMap<String, String>>> = OnceLock::new();
    MEMORY.get_or_init(Default::default)
}

// Read one web page as text. None = it could not be fetched.
fn page(address: &str) -> Option<String> {
    agent().get(address).set("User-Agent", BROWSER).call().ok()?.into_string().ok()
}

// A name made easy to compare: without the parts in brackets, only letters and digits, all small.
fn plain(name: &str) -> String {
    // How many brackets are open right now.
    let mut open = 0;
    let mut out = String::new();
    for c in name.chars() {
        match c {
            '(' | '[' => open += 1,
            ')' | ']' => open -= 1,
            _ if open <= 0 && c.is_alphanumeric() => out.extend(c.to_lowercase()),
            _ => {}
        }
    }
    out
}

// The album pages that can belong to this song, best first. None = the search itself failed.
fn albums(artist: &str, title: &str, album: &str) -> Option<Vec<String>> {
    // Ask the public iTunes search.
    let text = agent()
        .get("https://itunes.apple.com/search")
        .query("media", "music")
        .query("entity", "song")
        .query("limit", "15")
        .query("term", &format!("{artist} {title}"))
        .call()
        .ok()?
        .into_string()
        .ok()?;
    let data: serde_json::Value = serde_json::from_str(&text).ok()?;
    // What we are looking for.
    let (want_artist, want_title, want_album) = (plain(artist), plain(title), plain(album));
    // Pages of the same album name go first, the others after them.
    let mut same = Vec::new();
    let mut other = Vec::new();
    for song in data["results"].as_array()? {
        let by = plain(song["artistName"].as_str().unwrap_or(""));
        // The song name must be the same and one artist name must hold the other, so we never show another song's video.
        if plain(song["trackName"].as_str().unwrap_or("")) != want_title || by.is_empty() || !(by.contains(&want_artist) || want_artist.contains(&by)) {
            continue;
        }
        // The album page, without the extras after the "?".
        let address = song["collectionViewUrl"].as_str().unwrap_or("").split('?').next().unwrap_or("").to_string();
        if address.is_empty() || same.contains(&address) || other.contains(&address) {
            continue;
        }
        if !want_album.is_empty() && plain(song["collectionName"].as_str().unwrap_or("")) == want_album {
            same.push(address);
        } else {
            other.push(address);
        }
    }
    same.append(&mut other);
    Some(same)
}

// The square video list named on an album page (None = this album has no moving cover).
fn video_list(html: &str) -> Option<&str> {
    // The part of the page about the square video.
    let part = &html[html.find("\"motionDetailSquare\"")?..];
    // Its "video" entry holds the address.
    let part = &part[part.find("\"video\":\"")? + 9..];
    let address = &part[..part.find('"')?];
    address.ends_with(".m3u8").then_some(address)
}

// From the main list, take the H.264 version whose width is nearest to the one we like.
fn pick(main_list: &str) -> Option<&str> {
    let lines: Vec<&str> = main_list.lines().collect();
    lines
        .windows(2)
        // Pairs of "facts about a version" + "its address".
        .filter(|pair| pair[0].starts_with("#EXT-X-STREAM-INF") && pair[0].contains("avc1"))
        .filter_map(|pair| {
            let width: i64 = pair[0].split("RESOLUTION=").nth(1)?.split('x').next()?.parse().ok()?;
            Some(((width - WANTED_WIDTH).abs(), pair[1]))
        })
        .min_by_key(|(distance, _)| *distance)
        .map(|(_, address)| address)
}

// The .mp4 file named in a version's list (all its pieces live in this one file).
fn file_address(list_address: &str, list: &str) -> Option<String> {
    let name = list.split("#EXT-X-MAP:URI=\"").nth(1)?.split('"').next()?;
    // A full address stays; a bare file name sits next to the list.
    if name.starts_with("https://") {
        return Some(name.to_string());
    }
    Some(format!("{}{name}", &list_address[..=list_address.rfind('/')?]))
}

// The whole search. None = something could not be fetched (try again another time); "" = there is no moving cover.
fn find(artist: &str, title: &str, album: &str) -> Option<String> {
    // Look at no more than three albums.
    for address in albums(artist, title, album)?.iter().take(3) {
        let html = page(address)?;
        let Some(main) = video_list(&html) else { continue };
        let main_list = page(main)?;
        let version = pick(&main_list)?;
        return file_address(version, &page(version)?);
    }
    Some(String::new())
}

// The command for the page: the address of the song's looping video, or "" when there is none.
#[tauri::command]
pub async fn motion_get(artist: String, title: String, album: String) -> String {
    // The web calls wait for their answers, so they run on their own thread and the window never freezes.
    tauri::async_runtime::spawn_blocking(move || {
        let key = format!("{artist}|{title}|{album}");
        // Already looked up: answer at once.
        if let Some(known) = memory().lock().ok().and_then(|map| map.get(&key).cloned()) {
            return known;
        }
        match find(&artist, &title, &album) {
            // A real answer (also "there is none") is remembered.
            Some(answer) => {
                if let Ok(mut map) = memory().lock() {
                    map.insert(key, answer.clone());
                }
                answer
            }
            // No internet or an odd page: not remembered.
            None => String::new(),
        }
    })
    .await
    .unwrap_or_default()
}

// A check that uses the real internet, run by hand only: cargo test motion -- --ignored --nocapture
#[cfg(test)]
mod tests {
    #[test]
    #[ignore]
    fn motion_live() {
        let found = super::find("The Weeknd", "Blinding Lights", "After Hours");
        println!("{found:?}");
        assert!(found.is_some_and(|address| address.ends_with(".mp4")));
    }
}
