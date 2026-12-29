// Search results for the island cards: YouTube, the web, and movies / series (TMDB).
use crate::engineapi::agent; // the shared web client
use crate::enginemedia::{encode, powershell}; // safe addresses, hidden PowerShell
use serde_json::{json, Value}; // JSON values

// One result: title, small second line, picture address (may be empty), page to open. Some kinds add more words to it.
fn card(title: &str, line: String, image: String, url: String) -> Value { json!({"title": title, "line": line, "image": image, "url": url}) }

// The small picture of a website (the same icon service the music pill uses for YouTube).
fn site_picture(host: &str) -> String { format!("https://www.google.com/s2/favicons?domain={}&sz=64", encode(host)) }

// Web text to plain text: drop the tags, then undo the common escapes.
fn plain(html: &str) -> String {
    let mut inside = false; // are we between < and > ?
    let text: String = html.chars().filter(|&c| { if c == '<' { inside = true; } let keep = !inside; if c == '>' { inside = false; } keep }).collect();
    text.replace("&#x27;", "'").replace("&quot;", "\"").replace("&lt;", "<").replace("&gt;", ">").replace("&amp;", "&").trim().to_string() // "&amp;" last, so nothing is undone twice
}

// YouTube: read the videos out of the results page's data.
fn youtube(query: &str) -> Option<Vec<Value>> {
    let page = agent().get(&format!("https://www.youtube.com/results?hl=en&search_query={}", encode(query)))
        .set("Cookie", "CONSENT=YES+1").timeout(std::time::Duration::from_secs(8)).call().ok()?.into_string().ok()?;
    Some(page.split("\"videoRenderer\":").skip(1).filter_map(|piece| {
        let v: Value = serde_json::Deserializer::from_str(piece).into_iter().next()?.ok()?; // one video's data
        let id = v["videoId"].as_str()?;
        let line = format!("{} · {}", v["ownerText"]["runs"][0]["text"].as_str().unwrap_or(""), v["lengthText"]["simpleText"].as_str().unwrap_or("live"));
        Some(card(v["title"]["runs"][0]["text"].as_str()?, line, format!("https://i.ytimg.com/vi/{id}/mqdefault.jpg"), format!("https://www.youtube.com/watch?v={id}")))
    }).take(4).collect())
}

// Get one TMDB address as JSON. None = no answer.
fn tmdb(address: String) -> Option<Value> {
    let text = agent().get(&address).timeout(std::time::Duration::from_secs(8)).call().ok()?.into_string().ok()?;
    serde_json::from_str(&text).ok()
}

// The two-letter country Windows is set to (streaming services differ per country). Asked once.
fn country() -> &'static str {
    static COUNTRY: std::sync::OnceLock<String> = std::sync::OnceLock::new(); // the remembered answer
    COUNTRY.get_or_init(|| {
        let out = powershell("(Get-ItemProperty 'HKCU:\\Control Panel\\International\\Geo').Name", &[]); // Windows keeps it here
        let name = out.map(|o| String::from_utf8_lossy(&o.stdout).trim().to_uppercase()).unwrap_or_default();
        if name.len() == 2 { name } else { "US".into() } // unknown: use the US list
    })
}

// Where a button of a streaming service leads: that service's own search for the title. A service not listed here gets the "where to watch" page.
fn service_link(name: &str, title: &str, other: &str) -> String {
    let lower = name.to_lowercase(); // compare without capitals
    let words = encode(title); // safe inside an address
    let known = [
        ("netflix", "https://www.netflix.com/search?q="),
        ("crunchyroll", "https://www.crunchyroll.com/search?q="),
        ("prime video", "https://www.primevideo.com/search?phrase="),
        ("apple tv", "https://tv.apple.com/search?term="),
        ("youtube", "https://www.youtube.com/results?search_query="),
    ];
    known.iter().find(|(key, _)| lower.contains(key)).map_or_else(|| other.to_string(), |(_, start)| format!("{start}{words}"))
}

// The services that show this title in the user's country (TMDB gets this list from JustWatch).
fn services(key: &str, kind: &str, id: &Value, title: &str) -> Vec<Value> {
    let Some(v) = tmdb(format!("https://api.themoviedb.org/3/{kind}/{id}/watch/providers?api_key={}", encode(key))) else { return Vec::new() };
    let here = &v["results"][country()]; // this country's part
    let link = here["link"].as_str().unwrap_or(""); // the general "where to watch" page
    let mut list: Vec<Value> = Vec::new();
    for entry in ["flatrate", "free", "ads"].iter().filter_map(|way| here[*way].as_array()).flatten() { // included in a plan, free, or free with adverts
        let Some(name) = entry["provider_name"].as_str() else { continue };
        if name.contains("Channel") || name.contains("with Ads") || list.iter().any(|s| s["name"] == name) { continue } // skip the double entries
        let logo = entry["logo_path"].as_str().map_or(String::new(), |p| format!("https://image.tmdb.org/t/p/w92{p}"));
        list.push(json!({"name": name, "logo": logo, "url": service_link(name, title, link)}));
    }
    list.truncate(3); // three buttons fit on the card
    list
}

// When no service is known: buttons that just search the big ones.
fn search_on(title: &str) -> Vec<Value> {
    [("Netflix", "netflix.com"), ("Prime Video", "primevideo.com"), ("Crunchyroll", "crunchyroll.com")].iter()
        .map(|(name, host)| json!({"name": name, "logo": site_picture(host), "url": service_link(name, title, "")})).collect()
}

// Movies and series from TMDB, with the user's own key.
fn movies(query: &str) -> Option<Vec<Value>> {
    let key = crate::enginekeys::get_key("tmdb")?;
    let v = tmdb(format!("https://api.themoviedb.org/3/search/multi?api_key={}&query={}", encode(&key), encode(query)))?;
    let found: Vec<&Value> = v["results"].as_array()?.iter().filter(|r| matches!(r["media_type"].as_str(), Some("movie" | "tv"))).take(4).collect(); // no people
    Some(std::thread::scope(|scope| { // ask for the four service lists at the same time
        let jobs: Vec<_> = found.iter().map(|r| {
            let key = &key;
            scope.spawn(move || {
                let kind = r["media_type"].as_str()?;
                let title = r["title"].as_str().or_else(|| r["name"].as_str())?;
                let year: String = r["release_date"].as_str().or_else(|| r["first_air_date"].as_str()).unwrap_or("").chars().take(4).collect();
                let line = format!("{} · {year} · ★ {:.1}", if kind == "tv" { "Series" } else { "Movie" }, r["vote_average"].as_f64().unwrap_or(0.0));
                let image = r["poster_path"].as_str().map_or(String::new(), |p| format!("https://image.tmdb.org/t/p/w342{p}"));
                let mut out = card(title, line, image, format!("https://www.themoviedb.org/{kind}/{}", r["id"]));
                let known = services(key, kind, &r["id"], title);
                out["snippet"] = json!(r["overview"].as_str().unwrap_or("")); // what it is about
                out["found"] = json!(!known.is_empty()); // true = these really show it here
                out["services"] = json!(if known.is_empty() { search_on(title) } else { known });
                Some(out)
            })
        }).collect();
        jobs.into_iter().filter_map(|job| job.join().ok().flatten()).collect() // keep TMDB's order
    }))
}

// The web: DuckDuckGo's plain page (Google has no free way to read its results).
fn web(query: &str) -> Option<Vec<Value>> {
    let script = "[Console]::OutputEncoding = [Text.Encoding]::UTF8; $ProgressPreference = 'SilentlyContinue'; (Invoke-WebRequest -UseBasicParsing -Method Post -Uri 'https://html.duckduckgo.com/html/' -Body @{q=$env:ISLET_WORDS} -UserAgent 'Mozilla/5.0 (Windows NT 10.0; Win64; x64)' -TimeoutSec 8).Content";
    let page = String::from_utf8_lossy(&powershell(script, &[("ISLET_WORDS", query)]).ok()?.stdout).into_owned();
    Some(page.split("class=\"result__a\"").skip(1).filter_map(|piece| {
        let url = piece.split_once("href=\"")?.1.split('"').next()?;
        if !url.starts_with("http") || url.contains("duckduckgo.com") { return None; } // adverts
        let title = plain(piece.split_once('>')?.1.split("</a>").next()?);
        let host = url.split('/').nth(2).unwrap_or("").trim_start_matches("www.");
        let mut out = card(&title, host.to_string(), site_picture(host), url.replace("&amp;", "&")); // undo the web escape in the address
        let words = piece.split_once("class=\"result__snippet\"").and_then(|(_, rest)| rest.split_once('>')).and_then(|(_, rest)| rest.split("</a>").next()); // the short text under the result
        out["snippet"] = json!(words.map(plain).unwrap_or_default());
        Some(out)
    }).take(4).collect())
}

// The page asks for cards. Runs off the main thread, so the island keeps moving.
#[tauri::command(async)]
pub fn search_cards(kind: String, query: String) -> Result<Vec<Value>, String> {
    let found = match kind.as_str() { "youtube" => youtube(&query), "movies" => movies(&query), _ => web(&query) };
    found.filter(|f| !f.is_empty()).ok_or_else(|| if kind == "movies" && crate::enginekeys::get_key("tmdb").is_none() {
        "Add a TMDB key in Settings > Engine first.".into() } else { "No results, or the search was blocked.".into() })
}

// Tests. Run them with: cargo test searchcards (in the src-tauri folder).
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn web_text_becomes_plain() {
        assert_eq!(plain("<b>Tom</b> &amp; Jerry&#x27;s"), "Tom & Jerry's");
    }

    #[test]
    fn service_buttons_search_the_title() {
        assert_eq!(service_link("Netflix", "Up", "x"), format!("https://www.netflix.com/search?q={}", encode("Up")));
        assert_eq!(service_link("Some Local TV", "Up", "https://where"), "https://where");
    }
}
