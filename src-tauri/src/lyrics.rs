// lyrics.rs: finds the words of the song that is playing (the lyrics) on the internet and sends them to the page.
// Step M5b: only LRCLIB (lrclib.net: free, no account, no key). NetEase, Apple and Kugou are added in the next steps.
// The page calls the command lyrics_get when the song it shows changes; the answer comes back a moment later as the event "lyrics".
// Every answer is also saved on disk, so a song is only searched for once (even after a restart).

// Mutex = a lock so two threads never change the same thing at once; MutexGuard = the "I hold the lock" ticket; OnceLock = a value made the first time it is needed.
use std::sync::{Mutex, MutexGuard, OnceLock};
// HashMap = a lookup table (key -> value); HashSet = a list without doubles.
use std::collections::{HashMap, HashSet};
// PathBuf = a file path we can build piece by piece.
use std::path::PathBuf;
// Duration = a length of time; Instant = a moment on the computer's clock; SystemTime + UNIX_EPOCH = today's date as seconds since 1970.
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
// Serialize / Deserialize: turn our structs into JSON (for the page and the disk) and back.
use serde::{Deserialize, Serialize};
// Value = any JSON at all (we read the services' answers without describing every field).
use serde_json::Value;
// AppHandle = our running app (needed to send events); Emitter = gives the app its .emit() function.
use tauri::{AppHandle, Emitter};

// The address of LRCLIB's web service.
const LRCLIB: &str = "https://lrclib.net/api";
// How we introduce ourselves to the services (LRCLIB asks apps to say who they are).
const USER_AGENT: &str = "Lyrrs-Notch/0.1 (personal desktop island)";
// How long one web call may take before we give up on it, in seconds.
const TIMEOUT_S: u64 = 8;
// A song that NO service had is searched again after this many seconds (3 days): lyrics get added to the services over time.
const MISS_RETRY_S: u64 = 3 * 24 * 3600;
// When LRCLIB keeps failing, we leave it alone for this long, so every song does not wait on dead retries.
const LRCLIB_PAUSE: Duration = Duration::from_secs(60);

// One word with its own time. LRCLIB never has these; they come from the word-by-word sources (step M5d).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Word {
    // When the word starts, in milliseconds from the start of the song.
    pub t: i64,
    // How long the word is sung, in milliseconds.
    pub d: i64,
    // The word itself (it keeps its own space at the end, so joined words read right).
    pub text: String,
}

// One line of the lyrics.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Line {
    // When the line starts, in milliseconds from the start of the song.
    pub t: i64,
    // The whole line as text (can be empty: an empty line = a pause with no singing).
    pub text: String,
    // The words with their own times, when a source has them. "default" = missing in a saved file is fine; "skip" = not sent when there are none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub words: Option<Vec<Word>>,
}

// Everything we know about one song's lyrics. "Default" = an empty answer ("not found").
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Lyrics {
    // true = a service had this song.
    pub found: bool,
    // true = the service says the song has no singing at all.
    pub instrumental: bool,
    // The time-synced lines (empty when the service only has plain text).
    pub lines: Vec<Line>,
    // The plain text without times (used only when there are no synced lines).
    pub plain: String,
    // true = the lines carry word-by-word times.
    pub word_timed: bool,
    // Which service the lyrics came from ("lrclib", later also "netease", "apple", "kugou").
    pub source: String,
}

// What the page receives in the event "lyrics".
#[derive(Clone, Serialize)]
struct LyricsEvent {
    // The page's own name for the song (it sent it with lyrics_get), so it knows which song this answer belongs to.
    key: String,
    // The lyrics themselves. "flatten" = their fields sit directly in this message (found, lines, ...) instead of one level deeper.
    #[serde(flatten)]
    lyrics: Lyrics,
    // true = more is coming for this song (word timing still being searched; used from step M5d on).
    pending: bool,
    // true = we could not reach the services (no internet?), so "not found" is not final: the page may ask again later.
    error: bool,
}

// How a song is kept on disk: the lyrics plus the moment they were saved.
#[derive(Serialize, Deserialize)]
struct Saved {
    // When it was saved, in seconds since 1970 (so a "not found" can expire after MISS_RETRY_S).
    saved_at: u64,
    // The lyrics (or an empty "not found").
    lyrics: Lyrics,
}

// Why a web call gave nothing.
enum FetchError {
    // The service answered "I do not have that" (HTTP 404): a normal miss.
    NotFound,
    // The service could not be reached or kept erroring: a failure, the text says why.
    Down(String),
}

// Takes a lock even when another thread crashed while holding it (the data inside is still usable for us).
fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    // "into_inner" = take the data out of the "a thread crashed" warning and keep going.
    mutex.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

// The one web client we reuse for every call (it keeps connections open, so the next call is faster).
fn agent() -> &'static ureq::Agent {
    // Made the first time it is needed, then kept for the whole run.
    static AGENT: OnceLock<ureq::Agent> = OnceLock::new();
    // Build it: a time limit per call, and our name.
    AGENT.get_or_init(|| ureq::AgentBuilder::new().timeout(Duration::from_secs(TIMEOUT_S)).user_agent(USER_AGENT).build())
}

// Lyrics we already have in this run: song id -> lyrics. Asking again for the same song costs nothing.
fn memory() -> &'static Mutex<HashMap<String, Lyrics>> {
    // Made empty the first time, then kept.
    static MEMORY: OnceLock<Mutex<HashMap<String, Lyrics>>> = OnceLock::new();
    // Hand it out.
    MEMORY.get_or_init(|| Mutex::new(HashMap::new()))
}

// Songs being searched right now (song ids), so the same song is never searched twice at the same time.
fn in_flight() -> &'static Mutex<HashSet<String>> {
    // Made empty the first time, then kept.
    static IN_FLIGHT: OnceLock<Mutex<HashSet<String>>> = OnceLock::new();
    // Hand it out.
    IN_FLIGHT.get_or_init(|| Mutex::new(HashSet::new()))
}

// Until when LRCLIB is left alone after it kept failing (None = it is fine).
fn lrclib_paused() -> &'static Mutex<Option<Instant>> {
    // Starts as "fine".
    static PAUSED: OnceLock<Mutex<Option<Instant>>> = OnceLock::new();
    // Hand it out.
    PAUSED.get_or_init(|| Mutex::new(None))
}

// Seconds since 1970 right now (0 if the clock is broken).
fn now_s() -> u64 {
    // The time since 1970, in whole seconds.
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

// One time stamp "mm:ss", "mm:ss.xx" or "mm:ss:xx" (the inside of "[01:23.45]") -> milliseconds. None = not a time stamp (for example "[ar:Artist]").
pub fn parse_stamp(stamp: &str) -> Option<i64> {
    // Split the minutes from the rest at the first ":".
    let (minutes, rest) = stamp.split_once(':')?;
    // The seconds end at a "." or a second ":"; what follows is the fraction of a second.
    let (seconds, fraction) = match rest.find(['.', ':']) {
        // There is a fraction: the part before it and the part after it.
        Some(i) => (&rest[..i], &rest[i + 1..]),
        // No fraction: all of it is seconds.
        None => (rest, ""),
    };
    // Minutes: 1 to 3 digits, nothing else.
    if minutes.is_empty() || minutes.len() > 3 || !minutes.bytes().all(|b| b.is_ascii_digit()) {
        // Not a time stamp.
        return None;
    }
    // Seconds: exactly 2 digits.
    if seconds.len() != 2 || !seconds.bytes().all(|b| b.is_ascii_digit()) {
        // Not a time stamp.
        return None;
    }
    // Fraction: 0 to 3 digits.
    if fraction.len() > 3 || !fraction.bytes().all(|b| b.is_ascii_digit()) {
        // Not a time stamp.
        return None;
    }
    // The fraction as milliseconds: ".4" = 400, ".45" = 450, ".456" = 456 (pad with zeros on the right to 3 digits).
    let millis: i64 = format!("{:0<3}", fraction).parse().ok()?;
    // Put it together: minutes and seconds turned into milliseconds, plus the fraction.
    Some(minutes.parse::<i64>().ok()? * 60_000 + seconds.parse::<i64>().ok()? * 1000 + millis)
}

// LRC text ("[01:23.45] words" per line) -> lines sorted by time. A line with two stamps (a repeated chorus) becomes two lines. Never fails.
pub fn parse_lrc(text: &str) -> Vec<Line> {
    // The lines we find.
    let mut out = Vec::new();
    // Go through the text one line at a time.
    for raw in text.lines() {
        // What is left of the line after the stamps we have read.
        let mut rest = raw.trim();
        // The time stamps at the front of this line.
        let mut stamps = Vec::new();
        // Read "[...]" blocks at the front for as long as they are time stamps.
        while rest.starts_with('[') {
            // Where the block closes; no "]" = not a stamp, stop.
            let Some(end) = rest.find(']') else { break };
            // Is the inside a time stamp?
            match parse_stamp(&rest[1..end]) {
                // Yes: keep it and move past the block.
                Some(ms) => {
                    // Keep the time.
                    stamps.push(ms);
                    // Skip the block.
                    rest = &rest[end + 1..];
                }
                // No (a tag like "[ar:Artist]"): stop reading blocks.
                None => break,
            }
        }
        // The sung words after the stamps.
        let words = rest.trim();
        // One line per stamp (a line with no stamp at all is skipped: it is a tag or plain text).
        for ms in stamps {
            // Add it.
            out.push(Line { t: ms, text: words.to_string(), words: None });
        }
    }
    // Sort by time ("stable": two lines at the same time keep their order).
    out.sort_by_key(|line| line.t);
    // Done.
    out
}

// "Song (feat. X)" / "Song [Live]" / "Song - Remastered 2011" -> "Song", for the looser search. Never returns an empty text.
pub fn clean_title(title: &str) -> String {
    // The title without the parts in brackets.
    let mut out = String::new();
    // How many brackets we are inside right now (0 = outside).
    let mut depth = 0;
    // Look at each letter.
    for ch in title.chars() {
        // Decide what to do with it.
        match ch {
            // An opening bracket: we are now inside one.
            '(' | '[' => depth += 1,
            // A closing bracket: one level less.
            ')' | ']' if depth > 0 => depth -= 1,
            // Outside every bracket: keep the letter.
            _ if depth == 0 => out.push(ch),
            // Inside a bracket: drop it.
            _ => {}
        }
    }
    // Cut off everything from " - " on (" - Remastered 2011", " - Radio Edit").
    if let Some(i) = out.find(" - ") {
        // Keep only what comes before it.
        out.truncate(i);
    }
    // Squeeze double spaces into one and trim the ends.
    let cleaned = out.split_whitespace().collect::<Vec<_>>().join(" ");
    // If nothing is left (the whole title was in brackets), use the original title.
    if cleaned.is_empty() { title.trim().to_string() } else { cleaned }
}

// One LRCLIB record (its JSON) -> our Lyrics.
fn shape(record: &Value) -> Lyrics {
    // LRCLIB says "no singing at all".
    if record.get("instrumental").and_then(Value::as_bool) == Some(true) {
        // Found, and instrumental.
        return Lyrics { found: true, instrumental: true, source: "lrclib".into(), ..Default::default() };
    }
    // The time-synced lines (empty text when LRCLIB has none).
    let lines = parse_lrc(record.get("syncedLyrics").and_then(Value::as_str).unwrap_or(""));
    // The plain text.
    let plain = record.get("plainLyrics").and_then(Value::as_str).unwrap_or("").trim().to_string();
    // Neither: this record is useless.
    if lines.is_empty() && plain.is_empty() {
        // Not found.
        return Lyrics::default();
    }
    // Found: lines and / or plain text.
    Lyrics { found: true, lines, plain, source: "lrclib".into(), ..Default::default() }
}

// Calls LRCLIB ("get" or "search") and reads its JSON answer. Busy answers are tried 3 times; still failing = LRCLIB is paused for a minute.
fn lrclib_json(path: &str, params: &[(&str, String)]) -> Result<Value, FetchError> {
    // Still in the pause after earlier failures: do not even try.
    if let Some(until) = *lock(lrclib_paused()) {
        // The pause is not over yet.
        if Instant::now() < until {
            // Report it as a failure (not as "no lyrics").
            return Err(FetchError::Down("LRCLIB is paused after failing".into()));
        }
    }
    // The last error, for the message if every try fails.
    let mut last = String::new();
    // Up to 3 tries.
    for attempt in 0..3u64 {
        // The request: the address plus the search values (ureq writes them into the address safely, accents included).
        let mut request = agent().get(&format!("{LRCLIB}/{path}"));
        // Add each value.
        for (name, value) in params {
            // "?track_name=...&artist_name=..."
            request = request.query(name, value);
        }
        // Send it and look at the answer.
        match request.call() {
            // It answered: read the text and turn it into JSON.
            Ok(response) => {
                // The whole answer as text.
                let text = response.into_string().map_err(|e| FetchError::Down(e.to_string()))?;
                // Text -> JSON (a broken answer counts as a failure).
                return serde_json::from_str(&text).map_err(|e| FetchError::Down(e.to_string()));
            }
            // 404 = LRCLIB does not have this song: a normal miss, no retry.
            Err(ureq::Error::Status(404, _)) => return Err(FetchError::NotFound),
            // 429 (too many calls) or 5xx (server trouble): busy, try again.
            Err(ureq::Error::Status(code, _)) if code == 429 || code >= 500 => last = format!("HTTP {code}"),
            // Any other error code: something is wrong with our call; no point retrying.
            Err(ureq::Error::Status(code, _)) => return Err(FetchError::Down(format!("HTTP {code}"))),
            // No answer at all (no internet, timeout): try again.
            Err(other) => last = other.to_string(),
        }
        // Wait a bit before the next try (0.5 s, then 1 s).
        if attempt < 2 {
            // Sleep this thread (only the lyrics thread waits, never the island).
            std::thread::sleep(Duration::from_millis(500 * (attempt + 1)));
        }
    }
    // Every try failed: leave LRCLIB alone for a minute.
    *lock(lrclib_paused()) = Some(Instant::now() + LRCLIB_PAUSE);
    // Report the failure.
    Err(FetchError::Down(last))
}

// Asks LRCLIB for a song: first the exact match, then a looser search. Ok = an answer (found or not); Err = LRCLIB could not be reached.
pub fn lrclib_lookup(title: &str, artist: &str, album: &str, duration_s: Option<i64>) -> Result<Lyrics, String> {
    // 1) The exact match: title + artist (+ album and length when we know them).
    let mut params = vec![("track_name", title.to_string()), ("artist_name", artist.to_string())];
    // The album, when the player told us.
    if !album.is_empty() {
        // Add it.
        params.push(("album_name", album.to_string()));
    }
    // The length in seconds, when the player told us.
    if let Some(seconds) = duration_s {
        // Add it.
        params.push(("duration", seconds.to_string()));
    }
    // Ask.
    let mut result = match lrclib_json("get", &params) {
        // An answer: read it.
        Ok(record) => shape(&record),
        // "Do not have it": go on to the search.
        Err(FetchError::NotFound) => Lyrics::default(),
        // Could not reach LRCLIB: give up now (the caller does not save a failure).
        Err(FetchError::Down(why)) => return Err(why),
    };
    // 2) Nothing, or only plain text: a looser search (handles "- Remastered", "(feat. ...)", a different album).
    if !result.found || (result.lines.is_empty() && !result.instrumental) {
        // Search with the cleaned title and the artist.
        let search = [("track_name", clean_title(title)), ("artist_name", artist.to_string())];
        // Ask.
        match lrclib_json("search", &search) {
            // A list of possible songs.
            Ok(Value::Array(hits)) => {
                // The best one so far.
                let mut best: Option<Lyrics> = None;
                // Look at each.
                for hit in &hits {
                    // A known length that is more than 6 s off = another version of the song: skip it.
                    if let (Some(want), Some(got)) = (duration_s, hit.get("duration").and_then(Value::as_f64)) {
                        // Too far off.
                        if (got - want as f64).abs() > 6.0 {
                            // Skip.
                            continue;
                        }
                    }
                    // Read it.
                    let shaped = shape(hit);
                    // Nothing in it: skip.
                    if !shaped.found {
                        // Skip.
                        continue;
                    }
                    // Synced lines = the best kind: take it and stop looking.
                    if !shaped.lines.is_empty() {
                        // Take it.
                        best = Some(shaped);
                        // Stop.
                        break;
                    }
                    // Plain text only: keep the first one, in case nothing better comes.
                    if best.is_none() {
                        // Keep it.
                        best = Some(shaped);
                    }
                }
                // Use the search's best when we had nothing, or when it has synced lines.
                if let Some(better) = best {
                    // Better than what we have?
                    if !result.found || !better.lines.is_empty() {
                        // Use it.
                        result = better;
                    }
                }
            }
            // Not a list, or "not found": keep what step 1 gave.
            Ok(_) | Err(FetchError::NotFound) => {}
            // Could not reach LRCLIB: a failure only if step 1 found nothing either.
            Err(FetchError::Down(why)) => {
                // Nothing at all: report the failure.
                if !result.found {
                    // Failure.
                    return Err(why);
                }
            }
        }
    }
    // The answer (found or not).
    Ok(result)
}

// A short fixed name for a song, used as its file name on disk: FNV-1a hash of "title|artist" in lower case, as 16 hex digits.
// Written by hand on purpose: Rust's own hasher may give other numbers in a future version, and the saved files must keep their names.
pub fn song_id(title: &str, artist: &str) -> String {
    // The text we hash: lower case, trimmed. (No length: players report it a second apart, and the album is often empty.)
    let text = format!("{}|{}", title.trim().to_lowercase(), artist.trim().to_lowercase());
    // FNV-1a starting value.
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    // Mix in each byte.
    for byte in text.bytes() {
        // XOR the byte in.
        hash ^= byte as u64;
        // Multiply by the FNV prime (wrapping = let it overflow, that is part of the recipe).
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    // As 16 hex digits.
    format!("{hash:016x}")
}

// The folder where lyrics are saved: %APPDATA%\Lyrrs-Notch\lyrics (made if missing). None = no AppData folder.
fn store_dir() -> Option<PathBuf> {
    // The user's AppData folder.
    let base = std::env::var_os("APPDATA")?;
    // Our lyrics folder inside it.
    let dir = PathBuf::from(base).join("Lyrrs-Notch").join("lyrics");
    // Make sure it exists.
    std::fs::create_dir_all(&dir).ok()?;
    // Hand it out.
    Some(dir)
}

// Reads a saved song. None = never saved, unreadable, or a "not found" older than MISS_RETRY_S (search again).
fn load_saved(id: &str) -> Option<Lyrics> {
    // Read the file's text.
    let text = std::fs::read_to_string(store_dir()?.join(format!("{id}.json"))).ok()?;
    // Text -> our struct.
    let saved: Saved = serde_json::from_str(&text).ok()?;
    // An old "not found": time to look again.
    if !saved.lyrics.found && now_s().saturating_sub(saved.saved_at) > MISS_RETRY_S {
        // Treat it as not saved.
        return None;
    }
    // The saved lyrics.
    Some(saved.lyrics)
}

// Saves a song's lyrics (or its "not found") to disk. A failure to save is ignored: it only means we search again next time.
fn save(id: &str, lyrics: &Lyrics) {
    // The folder (or give up quietly).
    let Some(dir) = store_dir() else { return };
    // The struct with today's date -> JSON text.
    let Ok(text) = serde_json::to_string(&Saved { saved_at: now_s(), lyrics: lyrics.clone() }) else { return };
    // Write the file.
    let _ = std::fs::write(dir.join(format!("{id}.json")), text);
}

// Sends one answer to the page as the event "lyrics".
fn send(app: &AppHandle, key: &str, lyrics: Lyrics, pending: bool, error: bool) {
    // Send it (a failure here only means the page is closed).
    let _ = app.emit("lyrics", LyricsEvent { key: key.to_string(), lyrics, pending, error });
}

// The command the page calls when the song it shows changes. It returns at once; the answer comes as the event "lyrics" with the same key.
#[tauri::command]
pub fn lyrics_get(app: AppHandle, key: String, title: String, artist: String, album: String, duration_ms: i64) {
    // Trim the texts the player gave us.
    let (title, artist, album) = (title.trim().to_string(), artist.trim().to_string(), album.trim().to_string());
    // No title or no artist: nothing to search for.
    if title.is_empty() || artist.is_empty() {
        // Answer "not found" right away.
        send(&app, &key, Lyrics::default(), false, false);
        // Done.
        return;
    }
    // The length in whole seconds (rounded), when the player knows it.
    let duration_s = if duration_ms > 0 { Some((duration_ms + 500) / 1000) } else { None };
    // The song's fixed name.
    let id = song_id(&title, &artist);
    // Already found in this run: answer at once.
    if let Some(hit) = lock(memory()).get(&id).cloned() {
        // Send it.
        send(&app, &key, hit, false, false);
        // Done.
        return;
    }
    // Already being searched: its answer will be sent when it is ready.
    if !lock(in_flight()).insert(id.clone()) {
        // Nothing more to do.
        return;
    }
    // Search on a thread of its own, so the island never waits for the internet.
    std::thread::spawn(move || {
        // Saved on disk from before? Otherwise ask LRCLIB (and save what it says).
        let answer = match load_saved(&id) {
            // Saved: use it, no internet needed.
            Some(saved) => Ok(saved),
            // Not saved: ask.
            None => lrclib_lookup(&title, &artist, &album, duration_s).inspect(|found| save(&id, found)),
        };
        // No longer being searched.
        lock(in_flight()).remove(&id);
        // Tell the page.
        match answer {
            // An answer (found or not): remember it for this run and send it.
            Ok(lyrics) => {
                // Remember.
                lock(memory()).insert(id, lyrics.clone());
                // Send.
                send(&app, &key, lyrics, false, false);
            }
            // LRCLIB could not be reached: not saved, not remembered (the next ask tries again); the page is told it was an error.
            Err(why) => {
                // Write the reason to the console (seen when the app runs from a terminal).
                eprintln!("lyrics: LRCLIB failed for {artist} - {title}: {why}");
                // Send "not found, but because of an error".
                send(&app, &key, Lyrics::default(), false, true);
            }
        }
    });
}

// Tests: run with "cargo test lyrics". They need no internet, except the one marked "ignore".
#[cfg(test)]
mod tests {
    // Use everything from the file above.
    use super::*;

    // Every stamp shape LRC files use.
    #[test]
    fn stamps() {
        // Minutes and seconds only.
        assert_eq!(parse_stamp("01:23"), Some(83_000));
        // Hundredths of a second.
        assert_eq!(parse_stamp("01:23.45"), Some(83_450));
        // Thousandths, with ":" instead of ".".
        assert_eq!(parse_stamp("00:05:123"), Some(5_123));
        // One digit after the point = tenths.
        assert_eq!(parse_stamp("10:00.4"), Some(600_400));
        // A tag, not a stamp.
        assert_eq!(parse_stamp("ar:Someone"), None);
        // One-digit seconds are not valid.
        assert_eq!(parse_stamp("1:2"), None);
    }

    // A small LRC text: tags skipped, a two-stamp line doubled, an empty line kept, everything sorted.
    #[test]
    fn lrc() {
        // The text.
        let text = "[ar:Someone]\n[00:10.00]Hello\n[00:05.50][00:20.00]Chorus line\n[00:15.00]\nno stamp here";
        // Read it.
        let lines = parse_lrc(text);
        // The times, in order.
        assert_eq!(lines.iter().map(|l| l.t).collect::<Vec<_>>(), vec![5_500, 10_000, 15_000, 20_000]);
        // The texts, in the same order.
        assert_eq!(lines.iter().map(|l| l.text.as_str()).collect::<Vec<_>>(), vec!["Chorus line", "Hello", "", "Chorus line"]);
    }

    // Titles cleaned for the looser search.
    #[test]
    fn titles() {
        // Brackets and " - " go.
        assert_eq!(clean_title("Song (feat. X) [Live] - Remastered 2011"), "Song");
        // A plain title stays.
        assert_eq!(clean_title("Blinding Lights"), "Blinding Lights");
        // All in brackets: the original stays.
        assert_eq!(clean_title("(Intro)"), "(Intro)");
    }

    // LRCLIB records -> Lyrics.
    #[test]
    fn shapes() {
        // Instrumental.
        let instrumental = shape(&serde_json::json!({"instrumental": true}));
        // Found, instrumental, no lines.
        assert!(instrumental.found && instrumental.instrumental && instrumental.lines.is_empty());
        // Synced lines.
        let synced = shape(&serde_json::json!({"syncedLyrics": "[00:01.00]a\n[00:02.00]b", "plainLyrics": "a\nb"}));
        // Two lines from lrclib.
        assert!(synced.found && synced.lines.len() == 2 && synced.source == "lrclib");
        // Empty record.
        assert!(!shape(&serde_json::json!({"syncedLyrics": null, "plainLyrics": ""})).found);
    }

    // The song id never changes, and ignores capitals and outer spaces.
    #[test]
    fn ids() {
        // Same song, written differently.
        assert_eq!(song_id(" Song ", "ARTIST"), song_id("song", "artist"));
        // Always 16 hex digits.
        assert_eq!(song_id("a", "b").len(), 16);
        // Different songs, different ids.
        assert_ne!(song_id("a", "b"), song_id("b", "a"));
    }

    // Real call to LRCLIB (needs the internet): cargo test live_lrclib -- --ignored --nocapture
    #[test]
    #[ignore]
    fn live_lrclib() {
        // A well-known song.
        let found = lrclib_lookup("Blinding Lights", "The Weeknd", "", Some(200)).expect("LRCLIB reachable");
        // Show what came back.
        println!("found={} lines={} first={:?}", found.found, found.lines.len(), found.lines.first());
        // It must have synced lines.
        assert!(found.found && found.lines.len() > 10);
    }
}
