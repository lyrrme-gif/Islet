// The private model that runs on this computer, ported from app/on-device.js (MIT). The model is
// downloaded once, when someone chooses it. Not used by the engine yet.
// Left out: running the download in the background (the caller uses its own thread).

use crate::skydownload::{download, free_space, web, Item, Why}; // the checked download
use crate::skywhisper::{open, Launch, Server}; // starting a packaged server
use std::path::{Path, PathBuf}; // folders
use std::time::Duration; // time limits

pub const PROGRAM: &str = "llama-server.exe"; // the program the package brings
pub const ID: &str = "qwen3-vl-2b"; // the model's name
const SOURCE: &str = "https://huggingface.co/Qwen/Qwen3-VL-2B-Instruct-GGUF/resolve/52d6c8ffea26cc873ac5ad116f8631268d7eb503/";

// The model's two files: name, exact size, SHA-256.
const FILES: [(&str, u64, &str); 2] = [
    ("Qwen3VL-2B-Instruct-Q4_K_M.gguf", 1_107_409_952, "089d75c52f4b7ffc56ba998ffc50aae89fcafc755f9e7208aacca281dca6c2ae"),
    ("mmproj-Qwen3VL-2B-Instruct-F16.gguf", 819_394_848, "c3d5afbef5287953acd57b4043d2269456e5761a4eaccb3b71b062996970aea5"),
];
pub const TOTAL: u64 = FILES[0].1 + FILES[1].1; // bytes to fetch
const NEEDS_STORAGE: f64 = 3.0; // free space wanted, in GB

fn size(path: &Path) -> u64 {
    std::fs::metadata(path).map_or(0, |m| m.len())
}

/// Bytes of finished files, and of everything saved so far.
pub fn saved(folder: &Path) -> (u64, u64) {
    let (mut finished, mut partial) = (0, 0);
    for (name, wanted, _) in FILES {
        if size(&folder.join(name)) == wanted {
            finished += wanted; // it was checked before it got this name
        } else {
            let bytes = size(&folder.join(format!("{name}.part")));
            if bytes <= wanted {
                partial += bytes;
            }
        }
    }
    (finished, finished + partial)
}

/// Is the whole model here?
pub fn complete(folder: &Path) -> bool {
    saved(folder).0 == TOTAL
}

/// Free space still needed in GB, one decimal. A half file gets no credit.
pub fn storage_needed(finished: u64) -> f64 {
    ((NEEDS_STORAGE * 1e9 - finished as f64) / 1e8).ceil() / 10.0
}

/// Free space in GB on the disk of the folder (or of its nearest folder that exists).
pub fn free_gb(folder: &Path) -> f64 {
    let there: PathBuf = folder.ancestors().find(|f| f.exists()).unwrap_or(folder).to_path_buf();
    free_space(&there).map_or(0.0, |bytes| bytes as f64 / 1e9)
}

/// Download what is missing. `progress` gets the bytes done out of TOTAL.
pub fn fetch(folder: &Path, mut progress: impl FnMut(u64), stopped: impl Fn() -> bool) -> Result<(), Why> {
    let mut before = 0;
    for (name, wanted, digest) in FILES {
        let url = format!("{SOURCE}{name}");
        let item = Item { url: &url, size: wanted, sha512: false, digest, base64: false };
        let wait = |ms| std::thread::sleep(Duration::from_millis(ms));
        download(&item, &folder.join(name), web, |done, _| progress(before + done), &stopped, wait).map_err(|t| t.why)?;
        before += wanted;
    }
    Ok(())
}

// The words the server is started with. Paths stay relative: other letters can break it.
fn arguments(port: u16, prefix: &str) -> Vec<String> {
    ["--host", "127.0.0.1", "--port", &port.to_string(), "--api-prefix", prefix, "--model", FILES[0].0, "--mmproj", FILES[1].0,
        "--ctx-size", "8192", "--parallel", "1", "--offline", "--no-webui", "--jinja"]
        .map(str::to_string)
        .to_vec()
}

/// Start the model. `programs` holds llama-server, `models` the downloaded files.
pub fn start(programs: &Path, models: &Path, stopped: impl Fn() -> bool) -> Result<Server, &'static str> {
    let program = programs.join(PROGRAM);
    if !program.is_file() {
        return Err("The local model isn't part of this version of Islet.");
    }
    if !complete(models) {
        return Err("The local model isn't here yet. Download it in Settings.");
    }
    let launch = Launch { program, folder: models, limit: Duration::from_secs(120), speech: false };
    open(&launch, arguments, &stopped).map_err(|_| "The local model couldn't start.")
}

#[cfg(test)] // only built for tests; nothing is downloaded or started
mod tests {
    use super::*; // the code above

    #[test]
    fn counts_what_is_saved() {
        let folder = std::env::temp_dir().join(format!("islet-model-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join(format!("{}.part", FILES[0].0)), b"abc").unwrap();
        assert_eq!(saved(&folder), (0, 3));
        assert!(!complete(&folder));
        assert_eq!(storage_needed(0), 3.0);
        assert_eq!(storage_needed(FILES[0].1), 1.9);
        assert!(free_gb(&folder.join("not-yet")) > 0.0);
        assert!(start(&folder, &folder, || false).is_err());
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn starts_offline_with_a_secret_path() {
        let words = arguments(5, "/secret");
        assert!(words.windows(2).any(|w| w == ["--api-prefix", "/secret"]));
        assert!(words.contains(&"--offline".to_string()));
    }
}
