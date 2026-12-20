// appvolume.rs: THE VOLUME OF ONE APP (task 139, P10). Windows gives every program that makes sound its own "audio session" with its own volume slider and mute switch (the Volume Mixer). This file finds the sessions of the app the user named ("Spotify", "Chrome") and sets, changes or mutes them. The page tool app_volume (src/engineTools/appvolume.ts) calls the command app_volume_control below. Windows only.

// "Interface" lets us ask a Windows object for another face of itself (a session control -> its detailed control).
use windows::core::{Interface, PWSTR};
// Closing the handle of a program we looked at.
use windows::Win32::Foundation::CloseHandle;
// The audio parts: the device list, the default speaker, and the session interfaces (manager, one session, its volume).
use windows::Win32::Media::Audio::{eConsole, eRender, IAudioSessionControl2, IAudioSessionManager2, IMMDeviceEnumerator, ISimpleAudioVolume, MMDeviceEnumerator};
// Starting COM (the system audio talks through) and creating an object from it.
use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CLSCTX_ALL, COINIT_MULTITHREADED};
// Opening a running program just enough to read its file name.
use windows::Win32::System::Threading::{OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION};

// One program that has an audio session: its display name and the volume control of that session.
struct Session {
    // The program's name without ".exe", first letter big ("Spotify").
    name: String,
    // The program's file name in small letters without ".exe" ("spotify"), used for matching.
    stem: String,
    // The volume slider and mute switch of this session.
    volume: ISimpleAudioVolume,
}

// What the command tells the page: a sentence for the model, the app it touched and the numbers now.
#[derive(serde::Serialize)]
pub struct AppVolumeResult {
    // True when something was done (or read).
    pub ok: bool,
    // One short sentence for the model.
    pub text: String,
    // The name of the app shown on the chip ("Spotify"). Empty when no app was touched.
    pub app: String,
    // The volume now in percent (0 to 100), or -1 when unknown.
    pub percent: i32,
    // True when the app is muted now.
    pub muted: bool,
    // The volume and mute switch BEFORE the change, so "undo that" can put them back (-1 = unknown).
    pub prev_percent: i32,
    pub prev_muted: bool,
}

// A failure result with a plain sentence.
fn fail(text: impl Into<String>) -> AppVolumeResult {
    AppVolumeResult { ok: false, text: text.into(), app: String::new(), percent: -1, muted: false, prev_percent: -1, prev_muted: false }
}

// Lower-case the words and keep only letters and digits, so "Google Chrome", "google-chrome" and "chrome" compare fairly.
fn squash(text: &str) -> String {
    text.chars().filter(|c| c.is_alphanumeric()).flat_map(|c| c.to_lowercase()).collect()
}

// Words people say that are not the program's file name.
fn alias(query: &str) -> String {
    match query {
        // Edge's program is called msedge.
        "edge" | "microsoftedge" => "msedge".to_string(),
        // Google Chrome is just chrome.exe.
        "googlechrome" => "chrome".to_string(),
        // Anything else is used as said.
        other => other.to_string(),
    }
}

// Does the program (its squashed file name) match what the user said (already squashed and aliased)? A match is "one contains the other", with at least 3 letters so "a" does not match everything.
fn matches(query: &str, stem: &str) -> bool {
    // Too short to be a real name.
    if query.len() < 3 || stem.is_empty() {
        return false;
    }
    // "spotif" matches "spotify" and "spotifyhelper" matches "spotify".
    stem.contains(query) || query.contains(stem)
}

// Turn a path like C:\Apps\Spotify.exe into ("Spotify", "spotify").
fn names_from_path(path: &str) -> (String, String) {
    // The file name without its folder and without ".exe".
    let stem = std::path::Path::new(path).file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
    // First letter big for showing.
    let mut letters = stem.chars();
    let shown = match letters.next() {
        Some(first) => first.to_uppercase().collect::<String>() + letters.as_str(),
        None => String::new(),
    };
    (shown, squash(&stem))
}

// The file path of a running program, or empty when Windows does not let us look.
fn path_of(process_id: u32) -> String {
    // Talking to Windows: Rust cannot check it.
    unsafe {
        // Open the program just enough to read its file name.
        let Ok(process) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, process_id) else {
            return String::new();
        };
        // A box for the path and its length.
        let mut buffer = [0u16; 520];
        let mut length = buffer.len() as u32;
        // Ask for the path.
        let asked = QueryFullProcessImageNameW(process, PROCESS_NAME_WIN32, PWSTR(buffer.as_mut_ptr()), &mut length);
        // Close the program again.
        let _ = CloseHandle(process);
        // Failed: no path.
        if asked.is_err() {
            return String::new();
        }
        // The path as text.
        String::from_utf16_lossy(&buffer[..length as usize])
    }
}

// All audio sessions of the default speaker that belong to a real program (the "system sounds" session has no program and is left out).
fn sessions() -> Result<Vec<Session>, String> {
    // Everything here talks to Windows.
    unsafe {
        // Start COM on this thread (an answer "already started" is fine and ignored).
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        // The list of audio devices.
        let enumerator: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).map_err(|e| e.to_string())?;
        // The default speaker.
        let device = enumerator.GetDefaultAudioEndpoint(eRender, eConsole).map_err(|e| e.to_string())?;
        // Its session manager (the Volume Mixer's list).
        let manager: IAudioSessionManager2 = device.Activate(CLSCTX_ALL, None).map_err(|e| e.to_string())?;
        // The list of sessions and how many there are.
        let list = manager.GetSessionEnumerator().map_err(|e| e.to_string())?;
        let count = list.GetCount().map_err(|e| e.to_string())?;
        // Collect the sessions.
        let mut out = Vec::new();
        for index in 0..count {
            // One session; skip it when Windows will not hand it over.
            let Ok(control) = list.GetSession(index) else { continue };
            // Its detailed face (knows the program number) and its volume face.
            let Ok(detail) = control.cast::<IAudioSessionControl2>() else { continue };
            let Ok(volume) = control.cast::<ISimpleAudioVolume>() else { continue };
            // The program number; 0 = the system sounds session, which has no program.
            let process_id = detail.GetProcessId().unwrap_or(0);
            if process_id == 0 {
                continue;
            }
            // The program's name from its file path.
            let path = path_of(process_id);
            if path.is_empty() {
                continue;
            }
            let (name, stem) = names_from_path(&path);
            out.push(Session { name, stem, volume });
        }
        Ok(out)
    }
}

// Read the volume (percent) and the mute switch of one session.
fn read(session: &Session) -> (i32, bool) {
    // Talking to Windows.
    unsafe {
        // 0.0 to 1.0 turned into 0 to 100; -1 when unreadable.
        let percent = session.volume.GetMasterVolume().map(|v| (v * 100.0).round() as i32).unwrap_or(-1);
        // The mute switch (false when unreadable).
        let muted = session.volume.GetMute().map(|m| m.as_bool()).unwrap_or(false);
        (percent, muted)
    }
}

// The sorted, de-duplicated names of every app that has a session.
fn app_names(all: &[Session]) -> Vec<String> {
    let mut names: Vec<String> = all.iter().map(|s| s.name.clone()).collect();
    names.sort();
    names.dedup();
    names
}

// Do the work. app = what the user said ("spotify"); percent = set to this; change = move by this many percent; muted = Some(true / false) to mute / unmute. With no app it lists the apps that make sound.
pub fn control(app: &str, percent: Option<f64>, change: Option<f64>, muted: Option<bool>) -> AppVolumeResult {
    // Find the sessions.
    let all = match sessions() {
        Ok(all) => all,
        Err(error) => return fail(format!("Could not read the sound mixer: {error}")),
    };
    // What the user said, squashed and aliased.
    let query = alias(&squash(app));
    // No app named: tell which apps have a session.
    if query.is_empty() {
        let names = app_names(&all);
        let text = if names.is_empty() { "No app is making sound right now.".to_string() } else { format!("Apps with sound: {}.", names.join(", ")) };
        return AppVolumeResult { ok: true, text, app: String::new(), percent: -1, muted: false, prev_percent: -1, prev_muted: false };
    }
    // The sessions of the named app (one app can have many, like the tabs of a browser).
    let found: Vec<&Session> = all.iter().filter(|s| matches(&query, &s.stem)).collect();
    // Nothing matched: say which apps are available so the model can try again.
    if found.is_empty() {
        let names = app_names(&all);
        let known = if names.is_empty() { "none right now".to_string() } else { names.join(", ") };
        return fail(format!("{app} is not making sound at the moment. Apps with sound: {known}."));
    }
    // The shown name of the app.
    let shown = found[0].name.clone();
    // The first session's volume is the base for "change".
    let (base, base_muted) = read(found[0]);
    // The new volume, when one was asked for: an exact percent, or the old one moved by "change".
    let target: Option<f32> = match (percent, change) {
        (Some(p), _) => Some((p.clamp(0.0, 100.0) / 100.0) as f32),
        (None, Some(c)) if base >= 0 => Some(((base as f64 + c).clamp(0.0, 100.0) / 100.0) as f32),
        _ => None,
    };
    // Apply to every session of the app.
    for session in &found {
        // Talking to Windows (a null pointer = "no event context").
        unsafe {
            // A new volume.
            if let Some(level) = target {
                let _ = session.volume.SetMasterVolume(level, std::ptr::null());
                // Raising the volume of a muted app should be heard: unmute it unless the user asked to mute.
                if level > 0.0 && muted.is_none() {
                    let _ = session.volume.SetMute(false, std::ptr::null());
                }
            }
            // A mute or unmute.
            if let Some(m) = muted {
                let _ = session.volume.SetMute(m, std::ptr::null());
            }
        }
    }
    // Read the result back from Windows, so the sentence is the truth.
    let (now, is_muted) = read(found[0]);
    // The sentence for the model.
    let text = if target.is_none() && muted.is_none() {
        // Only a question.
        format!("{shown} is at {now}%{}.", if is_muted { " and muted" } else { "" })
    } else if is_muted {
        format!("{shown} is muted.")
    } else {
        format!("{shown} volume is now {now}%.")
    };
    AppVolumeResult { ok: true, text, app: shown, percent: now, muted: is_muted, prev_percent: base, prev_muted: base_muted }
}

// The command the page calls. It is a plain (not async) command, so Tauri runs it on its own thread and the page never waits on it.
#[tauri::command]
pub fn app_volume_control(app: String, percent: Option<f64>, change: Option<f64>, muted: Option<bool>) -> AppVolumeResult {
    control(&app, percent, change, muted)
}

#[cfg(test)]
mod tests {
    use super::*;

    // Names are compared the forgiving way.
    #[test]
    fn names_match_loosely() {
        assert!(matches("spotify", "spotify"));
        assert!(matches(&alias(&squash("Microsoft Edge")), "msedge"));
        assert!(matches(&alias(&squash("Google Chrome")), "chrome"));
        // Too short or unrelated names do not match.
        assert!(!matches("ab", "abc"));
        assert!(!matches("spotify", "chrome"));
        assert!(!matches("spotify", ""));
    }

    // A path becomes a shown name and a squashed stem.
    #[test]
    fn path_gives_names() {
        assert_eq!(names_from_path(r"C:\Apps\spotify.exe"), ("Spotify".to_string(), "spotify".to_string()));
        assert_eq!(names_from_path(""), (String::new(), String::new()));
    }
}
