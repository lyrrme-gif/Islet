// record.rs: the Rust side of the Record tab. The tab itself talks to OBS Studio from the page (WebSocket), so Rust only does the things a web page cannot: look into the recordings folder, open a recording or show it in Explorer, open the folder, and start OBS when it is not running.

// Raw arguments for Explorer ("/select,path" must reach it unchanged).
use std::os::windows::process::CommandExt;
// Paths and folders.
use std::path::{Path, PathBuf};

// The file endings we count as recordings (what OBS can save).
const VIDEO_ENDINGS: [&str; 7] = ["mkv", "mp4", "mov", "flv", "ts", "webm", "m4v"];
// Never send more than this many recordings to the page (the newest ones).
const LIST_MAX: usize = 40;

// One recording, as the page sees it.
#[derive(serde::Serialize, Debug, PartialEq)]
pub struct Rec {
    // The file name with its ending ("2026-12-11 20-01-33.mkv").
    pub name: String,
    // Size in bytes.
    pub size: u64,
    // Last change, in seconds since 1970 (for "newest first" and the date text).
    pub mtime: u64,
}

// Is this file name a video we show? (Looks at the ending only, upper or lower case.)
fn is_video(name: &str) -> bool {
    // The part after the last dot, in small letters.
    match name.rsplit_once('.') {
        Some((_, ending)) => VIDEO_ENDINGS.contains(&ending.to_ascii_lowercase().as_str()),
        None => false,
    }
}

// Is this a plain file name (no folder parts)? The page must never be able to reach outside the recordings folder.
fn is_plain_name(name: &str) -> bool {
    !name.is_empty() && name != "." && name != ".." && !name.contains(['/', '\\', ':'])
}

// Read the folder and give back the newest recordings first.
fn list_folder(folder: &Path) -> Result<Vec<Rec>, String> {
    // Read the folder; a missing folder is a clear message, not a crash.
    let entries = std::fs::read_dir(folder).map_err(|_| "That folder does not exist.".to_string())?;
    let mut out: Vec<Rec> = Vec::new();
    for entry in entries.flatten() {
        // Only files with a video ending.
        let name = entry.file_name().to_string_lossy().to_string();
        if !is_video(&name) {
            continue;
        }
        let Ok(meta) = entry.metadata() else { continue };
        if !meta.is_file() {
            continue;
        }
        // The change time as plain seconds (0 if Windows does not say).
        let mtime = meta
            .modified()
            .ok()
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|d| d.as_secs())
            .unwrap_or(0);
        out.push(Rec { name, size: meta.len(), mtime });
    }
    // Newest first, then only the newest few.
    out.sort_by(|a, b| b.mtime.cmp(&a.mtime));
    out.truncate(LIST_MAX);
    Ok(out)
}

// The page asks for the recordings in a folder.
#[tauri::command]
pub fn record_list(folder: String) -> Result<Vec<Rec>, String> {
    list_folder(Path::new(&folder))
}

// The page asks to open a recording ("open") or show it in Explorer ("reveal").
#[tauri::command]
pub fn record_action(folder: String, name: String, action: String) -> Result<String, String> {
    // Only a plain file name inside the folder.
    if !is_plain_name(&name) {
        return Err("Not a recording.".to_string());
    }
    let path: PathBuf = Path::new(&folder).join(&name);
    if !path.is_file() {
        return Err("That file is gone.".to_string());
    }
    let text = path.to_string_lossy().to_string();
    if action == "reveal" {
        // Explorer with the file selected.
        std::process::Command::new("explorer")
            .raw_arg(format!("/select,\"{}\"", text))
            .spawn()
            .map(|_| "Shown in Explorer.".to_string())
            .map_err(|e| e.to_string())
    } else {
        // The normal video program.
        std::process::Command::new("explorer")
            .arg(&text)
            .spawn()
            .map(|_| "Opened.".to_string())
            .map_err(|e| e.to_string())
    }
}

// The page asks to open the recordings folder itself.
#[tauri::command]
pub fn record_open_folder(folder: String) -> Result<String, String> {
    if !Path::new(&folder).is_dir() {
        return Err("That folder does not exist.".to_string());
    }
    std::process::Command::new("explorer")
        .arg(&folder)
        .spawn()
        .map(|_| "Opened.".to_string())
        .map_err(|e| e.to_string())
}

// Where OBS usually lives. Looked up in the Program Files folders of this PC.
fn find_obs() -> Option<PathBuf> {
    // The two Program Files folders Windows tells programs about.
    let roots = [std::env::var("ProgramFiles").ok(), std::env::var("ProgramFiles(x86)").ok()];
    for root in roots.into_iter().flatten() {
        let exe = Path::new(&root).join("obs-studio").join("bin").join("64bit").join("obs64.exe");
        if exe.is_file() {
            return Some(exe);
        }
    }
    None
}

// The page asks to start OBS (it is not running). OBS must start inside its own folder, or it cannot find its files.
#[tauri::command]
pub fn record_launch_obs() -> Result<String, String> {
    let Some(exe) = find_obs() else {
        return Err("OBS Studio was not found in Program Files. Start it yourself.".to_string());
    };
    // The folder the program sits in.
    let dir = exe.parent().map(|p| p.to_path_buf()).unwrap_or_default();
    std::process::Command::new(&exe)
        .current_dir(dir)
        .spawn()
        .map(|_| "Starting OBS...".to_string())
        .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    // Video endings are found whatever the letter case; other files are not.
    #[test]
    fn video_endings() {
        assert!(is_video("a.mkv"));
        assert!(is_video("B.MP4"));
        assert!(!is_video("notes.txt"));
        assert!(!is_video("mkv"));
    }

    // Only plain names pass: nothing that could climb out of the folder.
    #[test]
    fn plain_names() {
        assert!(is_plain_name("2026-12-11 20-01-33.mkv"));
        assert!(!is_plain_name("..\\x.mkv"));
        assert!(!is_plain_name("a/b.mkv"));
        assert!(!is_plain_name("C:x.mkv"));
        assert!(!is_plain_name(""));
        assert!(!is_plain_name(".."));
    }

    // A temporary folder with two videos and a text file lists the videos, newest first.
    #[test]
    fn lists_only_videos() {
        let dir = std::env::temp_dir().join("lyrrs_record_test");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("a.mkv"), b"12").unwrap();
        std::fs::write(dir.join("b.mp4"), b"123").unwrap();
        std::fs::write(dir.join("c.txt"), b"x").unwrap();
        let list = list_folder(&dir).unwrap();
        assert_eq!(list.len(), 2);
        assert!(list.iter().all(|r| r.name != "c.txt"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    // A folder that does not exist gives an error, not a crash.
    #[test]
    fn missing_folder() {
        assert!(list_folder(Path::new("C:\\no\\such\\folder\\here")).is_err());
    }
}
