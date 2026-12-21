// enginekeys.rs: the SAFE PLACE for the engine's API keys (OpenRouter, Groq, Gemini, OpenAI, Claude).
// Why it exists (task 103, step E1): a key is a password for a paid account. The page keeps its settings in the browser storage, which also goes into backup.json, so a key must NEVER live there. Rust keeps the keys instead.
// How it is kept safe: every key is locked with Windows DPAPI (CryptProtectData). Only THIS Windows user on THIS PC can unlock it, so a copied file is useless to anyone else.
// The file is %APPDATA%\Islet\engine-keys.json: { "openai": "<locked key as base64 text>", ... }. The page can only ask "is a key set?" (engine_key_status). It can never read a key back.

// A sorted list of name -> value pairs (the file's shape, and the answer of engine_key_status).
use std::collections::BTreeMap;
// Paths and folders.
use std::path::{Path, PathBuf};
// A lock so two threads never write the file at the same moment.
use std::sync::Mutex;
// Base64 turns the locked bytes into text we can put into a JSON file.
use base64::engine::general_purpose::STANDARD;
use base64::Engine;
// The Windows pieces: free the memory DPAPI hands back, and the lock / unlock functions with their "box of bytes" type.
use windows::Win32::Foundation::{LocalFree, HLOCAL};
use windows::Win32::Security::Cryptography::{CryptProtectData, CryptUnprotectData, CRYPT_INTEGER_BLOB};
// w! writes a Windows text (UTF-16) at build time: the label DPAPI stores next to the locked data.
use windows::core::w;

// The providers the engine knows. Anything else is refused, so the file can only ever hold these names.
pub const PROVIDERS: [&str; 6] = ["openrouter", "groq", "gemini", "openai", "claude", "tmdb"];
// The longest key we accept (real keys are about 50 to 200 characters). Stops a runaway paste.
const MAX_KEY_LEN: usize = 500;
// A fixed extra secret mixed into the lock ("entropy"). Another program on this PC that also uses DPAPI cannot unlock our keys without knowing it.
const ENTROPY: &[u8] = b"islet-engine-keys-v1";
// Only one thread touches the file at a time.
static FILE_LOCK: Mutex<()> = Mutex::new(());

// Our folder: %APPDATA%\Islet (None = this PC has no AppData folder). Same folder backup.rs uses.
fn folder() -> Option<PathBuf> {
    // The user's AppData folder.
    let base = std::env::var_os("APPDATA")?;
    // Our own folder inside it.
    Some(PathBuf::from(base).join("Islet"))
}

// Lock some bytes with DPAPI. Gives the locked bytes back, or a short error text.
fn protect(plain: &[u8]) -> Result<Vec<u8>, String> {
    // The bytes to lock, as the "box" Windows wants: a size and a place in memory.
    let input = CRYPT_INTEGER_BLOB { cbData: plain.len() as u32, pbData: plain.as_ptr() as *mut u8 };
    // The extra secret, in the same kind of box.
    let entropy = CRYPT_INTEGER_BLOB { cbData: ENTROPY.len() as u32, pbData: ENTROPY.as_ptr() as *mut u8 };
    // An empty box that Windows fills with the locked bytes.
    let mut output = CRYPT_INTEGER_BLOB { cbData: 0, pbData: std::ptr::null_mut() };
    // Ask Windows to lock the data (unsafe = we call a raw Windows function and promise the boxes are valid).
    unsafe { CryptProtectData(&input, w!("islet engine key"), Some(&entropy), None, None, 0, &mut output) }.map_err(|e| e.to_string())?;
    // Copy the locked bytes out of the memory Windows gave us.
    let locked = unsafe { std::slice::from_raw_parts(output.pbData, output.cbData as usize) }.to_vec();
    // Give that memory back to Windows (we own it and must free it).
    unsafe { LocalFree(Some(HLOCAL(output.pbData as *mut _))) };
    // Done.
    Ok(locked)
}

// Unlock bytes that protect() locked. Fails (error text) when they were locked by another user or another PC, or are damaged.
fn unprotect(locked: &[u8]) -> Result<Vec<u8>, String> {
    // The locked bytes in a box.
    let input = CRYPT_INTEGER_BLOB { cbData: locked.len() as u32, pbData: locked.as_ptr() as *mut u8 };
    // The same extra secret as when locking.
    let entropy = CRYPT_INTEGER_BLOB { cbData: ENTROPY.len() as u32, pbData: ENTROPY.as_ptr() as *mut u8 };
    // An empty box for the result.
    let mut output = CRYPT_INTEGER_BLOB { cbData: 0, pbData: std::ptr::null_mut() };
    // Ask Windows to unlock (we do not need the label back, so None).
    unsafe { CryptUnprotectData(&input, None, Some(&entropy), None, None, 0, &mut output) }.map_err(|e| e.to_string())?;
    // Copy the plain bytes out.
    let plain = unsafe { std::slice::from_raw_parts(output.pbData, output.cbData as usize) }.to_vec();
    // Give Windows its memory back.
    unsafe { LocalFree(Some(HLOCAL(output.pbData as *mut _))) };
    // Done.
    Ok(plain)
}

// Read the file into a map provider -> locked key (base64). A missing or broken file = an empty map (no keys yet).
fn read_map(dir: &Path) -> BTreeMap<String, String> {
    // Read the text (empty when the file is missing).
    let text = std::fs::read_to_string(dir.join("engine-keys.json")).unwrap_or_default();
    // Turn it into the map (empty when it is not valid JSON).
    serde_json::from_str(&text).unwrap_or_default()
}

// Write the map safely: first into a temporary file, then rename it over the real one, so a crash never leaves half a file.
fn write_map(dir: &Path, map: &BTreeMap<String, String>) -> Result<(), String> {
    // Make sure our folder exists.
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    // The JSON text of the map.
    let text = serde_json::to_string_pretty(map).map_err(|e| e.to_string())?;
    // The temporary and the real file.
    let temp = dir.join("engine-keys.json.tmp");
    let real = dir.join("engine-keys.json");
    // Write the temporary file.
    std::fs::write(&temp, text).map_err(|e| e.to_string())?;
    // Rename it over the real one.
    std::fs::rename(&temp, &real).map_err(|e| e.to_string())
}

// Save one key (an empty key removes it) inside a given folder. Split from the command so the tests can use a temporary folder.
fn set_in(dir: &Path, provider: &str, key: &str) -> Result<(), String> {
    // Only the five known providers.
    if !PROVIDERS.contains(&provider) {
        return Err("Unknown provider.".to_string());
    }
    // A pasted key often carries a stray space or newline.
    let key = key.trim();
    // Too long = not a key.
    if key.len() > MAX_KEY_LEN {
        return Err("That key is too long.".to_string());
    }
    // One thread at a time (a poisoned lock still works: we only guard the file).
    let _guard = FILE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    // The keys saved so far.
    let mut map = read_map(dir);
    // Empty = remove this provider's key; otherwise lock it and store it as text.
    if key.is_empty() {
        map.remove(provider);
    } else {
        map.insert(provider.to_string(), STANDARD.encode(protect(key.as_bytes())?));
    }
    // Save the file.
    write_map(dir, &map)
}

// Read one key back inside a given folder (None = not set, or it cannot be unlocked here).
fn get_in(dir: &Path, provider: &str) -> Option<String> {
    // One thread at a time.
    let _guard = FILE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    // The locked text of this provider.
    let locked_text = read_map(dir).get(provider)?.clone();
    // Back to bytes, then unlock, then to text.
    let locked = STANDARD.decode(locked_text).ok()?;
    String::from_utf8(unprotect(&locked).ok()?).ok()
}

// FOR THE ENGINE ONLY (Rust side): the key of a provider, or None when it is not set. Never given to the page.
pub fn get_key(provider: &str) -> Option<String> {
    // Our folder, then the key in it.
    get_in(&folder()?, provider)
}

// The page saves a key (or removes it by sending an empty text). The key goes straight into the locked file and is not kept anywhere else.
#[tauri::command]
pub fn engine_key_set(provider: String, key: String) -> Result<(), String> {
    // Our folder (error when there is none).
    let dir = folder().ok_or_else(|| "No AppData folder.".to_string())?;
    // Save it.
    set_in(&dir, &provider, &key)
}

// The page asks which providers have a key. Gives provider -> true / false, never the key itself.
#[tauri::command]
pub fn engine_key_status() -> BTreeMap<String, bool> {
    // The keys that exist in the file (nothing when there is no folder).
    let saved = folder().map(|dir| read_map(&dir)).unwrap_or_default();
    // One entry per known provider: is there a locked key for it?
    PROVIDERS.iter().map(|name| (name.to_string(), saved.contains_key(*name))).collect()
}

#[cfg(test)]
mod tests {
    // Use everything above.
    use super::*;

    // A fresh empty folder for one test (so the real AppData is never touched and tests never meet each other).
    fn temp_dir(name: &str) -> PathBuf {
        // A folder inside the system temp folder, named by the test and the process.
        let dir = std::env::temp_dir().join(format!("islet-keys-{}-{}", name, std::process::id()));
        // Start clean.
        let _ = std::fs::remove_dir_all(&dir);
        // Hand it back (set_in creates it).
        dir
    }

    // Locking and unlocking gives back exactly what went in, and the locked bytes do not contain the key.
    #[test]
    fn dpapi_roundtrip() {
        // A fake key.
        let plain = b"sk-test-123456";
        // Lock it.
        let locked = protect(plain).unwrap();
        // The plain text must not be visible inside the locked bytes.
        assert!(!locked.windows(plain.len()).any(|w| w == plain));
        // Unlocking gives the same bytes.
        assert_eq!(unprotect(&locked).unwrap(), plain.to_vec());
    }

    // Saving, reading, the status map, replacing and removing a key all work, and the file never holds the plain key.
    #[test]
    fn save_read_remove() {
        // A fresh folder.
        let dir = temp_dir("save");
        // No key yet.
        assert_eq!(get_in(&dir, "openai"), None);
        // Save one (with stray spaces that must be trimmed).
        set_in(&dir, "openai", "  sk-abc  ").unwrap();
        // It comes back trimmed.
        assert_eq!(get_in(&dir, "openai").as_deref(), Some("sk-abc"));
        // The file on disk does not contain the plain key.
        let file = std::fs::read_to_string(dir.join("engine-keys.json")).unwrap();
        assert!(!file.contains("sk-abc"));
        // Another provider stays empty.
        assert_eq!(get_in(&dir, "groq"), None);
        // Replace the key.
        set_in(&dir, "openai", "sk-new").unwrap();
        assert_eq!(get_in(&dir, "openai").as_deref(), Some("sk-new"));
        // An empty text removes it.
        set_in(&dir, "openai", "").unwrap();
        assert_eq!(get_in(&dir, "openai"), None);
        // Tidy up.
        let _ = std::fs::remove_dir_all(&dir);
    }

    // Unknown providers and too-long keys are refused.
    #[test]
    fn refuses_bad_input() {
        // A fresh folder.
        let dir = temp_dir("bad");
        // A provider we do not know.
        assert!(set_in(&dir, "evil", "x").is_err());
        // A key that is far too long.
        assert!(set_in(&dir, "openai", &"a".repeat(MAX_KEY_LEN + 1)).is_err());
        // Tidy up.
        let _ = std::fs::remove_dir_all(&dir);
    }
}
