// Search results for the island cards: YouTube, the web, and movies / series (TMDB).
use crate::engineapi::agent; // the shared web client
use crate::enginemedia::{encode, powershell}; // safe addresses, hidden PowerShell
use serde_json::{json, Value}; // JSON values

// One result: title, small second line, picture address (may be empty), page to open.
fn card(title: &str, line: String, image: String, url: String) -> Value { json!({"title": title, "line": line, "image": image, "url": url}) }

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

// Movies and series from TMDB, with the user's own key.
fn movies(query: &str) -> Option<Vec<Value>> {
    let key = crate::enginekeys::get_key("tmdb")?;
    let text = agent().get(&format!("https://api.themoviedb.org/3/search/multi?api_key={}&query={}", encode(&key), encode(query)))
        .timeout(std::time::Duration::from_secs(8)).call().ok()?.into_string().ok()?;
    let v: Value = serde_json::from_str(&text).ok()?;
    Some(v["results"].as_array()?.iter().filter_map(|r| {
        let kind = r["media_type"].as_str().filter(|k| *k != "person")?; // movie or tv only
        let title = r["title"].as_str().or_else(|| r["name"].as_str())?;
        let year: String = r["release_date"].as_str().or_else(|| r["first_air_date"].as_str()).unwrap_or("").chars().take(4).collect();
        let line = format!("{} · {year} · ★ {:.1}", if kind == "tv" { "Series" } else { "Movie" }, r["vote_average"].as_f64().unwrap_or(0.0));
        let image = r["poster_path"].as_str().map_or(String::new(), |p| format!("https://image.tmdb.org/t/p/w154{p}"));
        Some(card(title, line, image, format!("https://www.themoviedb.org/{kind}/{}", r["id"])))
    }).take(4).collect())
}

// The web: DuckDuckGo's plain page (Google has no free way to read its results).
fn web(query: &str) -> Option<Vec<Value>> {
    let script = "[Console]::OutputEncoding = [Text.Encoding]::UTF8; $ProgressPreference = 'SilentlyContinue'; (Invoke-WebRequest -UseBasicParsing -Method Post -Uri 'https://html.duckduckgo.com/html/' -Body @{q=$env:ISLET_WORDS} -UserAgent 'Mozilla/5.0 (Windows NT 10.0; Win64; x64)' -TimeoutSec 8).Content";
    let page = String::from_utf8_lossy(&powershell(script, &[("ISLET_WORDS", query)]).ok()?.stdout).into_owned();
    Some(page.split("class=\"result__a\"").skip(1).filter_map(|piece| {
        let url = piece.split_once("href=\"")?.1.split('"').next()?;
        if !url.starts_with("http") || url.contains("duckduckgo.com") { return None; } // adverts
        let title = piece.split_once('>')?.1.split("</a>").next()?.replace("&#x27;", "'").replace("&quot;", "\"").replace("&amp;", "&");
        let host = url.split('/').nth(2).unwrap_or("").trim_start_matches("www.");
        Some(card(&title, host.to_string(), String::new(), url.replace("&amp;", "&"))) // undo the web escape in the address
    }).take(4).collect())
}

// The page asks for cards. Runs off the main thread, so the island keeps moving.
#[tauri::command(async)]
pub fn search_cards(kind: String, query: String) -> Result<Vec<Value>, String> {
    let found = match kind.as_str() { "youtube" => youtube(&query), "movies" => movies(&query), _ => web(&query) };
    found.filter(|f| !f.is_empty()).ok_or_else(|| if kind == "movies" && crate::enginekeys::get_key("tmdb").is_none() {
        "Add a TMDB key in Settings > Engine first.".into() } else { "No results, or the search was blocked.".into() })
}