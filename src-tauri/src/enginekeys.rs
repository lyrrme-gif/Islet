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

// The most keys one provider may hold.
const MAX_KEYS: u32 = 10;

// The name of a key's place in the file: the first is "groq", then "groq#2", "groq#3" ... (so a file from before still works).
fn slot_name(provider: &str, slot: u32) -> String {
    if slot == 1 { provider.to_string() } else { format!("{provider}#{slot}") }
}

// Save one more key inside a given folder, in the first free place. Split from the command so the tests can use a temporary folder.
fn add_in(dir: &Path, provider: &str, key: &str) -> Result<(), String> {
    // Only the known providers.
    if !PROVIDERS.contains(&provider) {
        return Err("Unknown provider.".to_string());
    }
    // A pasted key often carries a stray space or newline.
    let key = key.trim();
    // Nothing to save.
    if key.is_empty() {
        return Err("Paste a key first.".to_string());
    }
    // Too long = not a key.
    if key.len() > MAX_KEY_LEN {
        return Err("That key is too long.".to_string());
    }
    // The same key twice would be a useless spare.
    if keys_in(dir, provider).iter().any(|(_, saved)| saved == key) {
        return Err("That key is already saved.".to_string());
    }
    // One thread at a time (a poisoned lock still works: we only guard the file).
    let _guard = FILE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    // The keys saved so far.
    let mut map = read_map(dir);
    // The first free place.
    let slot = (1..=MAX_KEYS).find(|slot| !map.contains_key(&slot_name(provider, *slot))).ok_or_else(|| "Too many keys. Remove one first.".to_string())?;
    // Lock the key and store it as text.
    map.insert(slot_name(provider, slot), STANDARD.encode(protect(key.as_bytes())?));
    // Save the file.
    write_map(dir, &map)
}

// Delete the key in one place; the others stay.
fn remove_in(dir: &Path, provider: &str, slot: u32) -> Result<(), String> {
    // Only the known providers.
    if !PROVIDERS.contains(&provider) {
        return Err("Unknown provider.".to_string());
    }
    // One thread at a time.
    let _guard = FILE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let mut map = read_map(dir);
    map.remove(&slot_name(provider, slot));
    write_map(dir, &map)
}

// Every key of a provider inside a given folder, with its place, in order. A key that cannot be unlocked here is left out.
fn keys_in(dir: &Path, provider: &str) -> Vec<(u32, String)> {
    // One thread at a time.
    let _guard = FILE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let map = read_map(dir);
    (1..=MAX_KEYS)
        .filter_map(|slot| {
            // Back to bytes, then unlock, then to text.
            let locked = STANDARD.decode(map.get(&slot_name(provider, slot))?).ok()?;
            Some((slot, String::from_utf8(unprotect(&locked).ok()?).ok()?))
        })
        .collect()
}

// FOR THE ENGINE ONLY (Rust side): all keys of a provider, the first one first. Never given to the page.
pub fn get_keys(provider: &str) -> Vec<String> {
    folder().map(|dir| keys_in(&dir, provider).into_iter().map(|(_, key)| key).collect()).unwrap_or_default()
}

// FOR THE ENGINE ONLY: the first key of a provider, or None when it has none.
pub fn get_key(provider: &str) -> Option<String> {
    get_keys(provider).into_iter().next()
}

// The page saves one more key. It goes straight into the locked file and is not kept anywhere else.
#[tauri::command]
pub fn engine_key_add(provider: String, key: String) -> Result<(), String> {
    // Our folder (error when there is none).
    let dir = folder().ok_or_else(|| "No AppData folder.".to_string())?;
    add_in(&dir, &provider, &key)
}

// The page deletes one saved key.
#[tauri::command]
pub fn engine_key_remove(provider: String, slot: u32) -> Result<(), String> {
    let dir = folder().ok_or_else(|| "No AppData folder.".to_string())?;
    remove_in(&dir, &provider, slot)
}

// What the page may see of a key: its place and its last 4 characters (none for a very short one), to tell keys apart.
fn label(slot: u32, key: &str) -> (u32, String) {
    let count = key.chars().count();
    let end = if count > 8 { key.chars().skip(count - 4).collect() } else { String::new() };
    (slot, end)
}

// The page asks which keys each provider has: never a whole key.
#[tauri::command]
pub fn engine_key_status() -> BTreeMap<String, Vec<(u32, String)>> {
    PROVIDERS.iter().map(|name| (name.to_string(), folder().map(|dir| keys_in(&dir, name).iter().map(|(slot, key)| label(*slot, key)).collect()).unwrap_or_default())).collect()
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

    // Several keys can be saved and one deleted; the file never holds a plain key.
    #[test]
    fn add_read_remove() {
        // A fresh folder.
        let dir = temp_dir("save");
        assert!(keys_in(&dir, "openai").is_empty());
        // Two keys, the first with stray spaces that must be trimmed.
        add_in(&dir, "openai", "  sk-first-1111  ").unwrap();
        add_in(&dir, "openai", "sk-second-2222").unwrap();
        // The same key again is refused.
        assert!(add_in(&dir, "openai", "sk-second-2222").is_err());
        assert_eq!(keys_in(&dir, "openai"), vec![(1, "sk-first-1111".to_string()), (2, "sk-second-2222".to_string())]);
        // Only the end of a key is shown.
        assert_eq!(label(2, "sk-second-2222"), (2, "2222".to_string()));
        // The file on disk does not contain a plain key.
        let file = std::fs::read_to_string(dir.join("engine-keys.json")).unwrap();
        assert!(!file.contains("sk-first"));
        // Another provider stays empty.
        assert!(keys_in(&dir, "groq").is_empty());
        // Delete the first: the second stays, and the free place is used again.
        remove_in(&dir, "openai", 1).unwrap();
        assert_eq!(keys_in(&dir, "openai"), vec![(2, "sk-second-2222".to_string())]);
        add_in(&dir, "openai", "sk-third-3333").unwrap();
        assert_eq!(keys_in(&dir, "openai")[0].0, 1);
        // Tidy up.
        let _ = std::fs::remove_dir_all(&dir);
    }

    // Unknown providers and too-long keys are refused.
    #[test]
    fn refuses_bad_input() {
        // A fresh folder.
        let dir = temp_dir("bad");
        // A provider we do not know.
        assert!(add_in(&dir, "evil", "x").is_err());
        // A key that is far too long.
        assert!(add_in(&dir, "openai", &"a".repeat(MAX_KEY_LEN + 1)).is_err());
        // Tidy up.
        let _ = std::fs::remove_dir_all(&dir);
    }
}
