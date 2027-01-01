// Fetching one pinned file, ported from app/download.js (MIT). Nothing is used until its
// checksum matches, and a stopped download carries on from the bytes already saved.
// Not used by the engine yet.

use crate::skycerts::{builder, untrusted}; // secure connections
use sha2::{Digest, Sha256, Sha512}; // checksums
use std::io::{Read, Seek, SeekFrom, Write}; // reading and writing files
use std::os::windows::ffi::OsStrExt; // a path as Windows text
use std::path::{Path, PathBuf}; // file places
use std::time::Duration; // waiting times
use windows::core::PCWSTR; // Windows text
use windows::Win32::Storage::FileSystem::GetDiskFreeSpaceExW; // free space on a disk

/// The file we want.
pub struct Item<'a> {
    pub url: &'a str,    // where it is
    pub size: u64,       // its exact size
    pub sha512: bool,    // false = SHA-256
    pub digest: &'a str, // the checksum
    pub base64: bool,    // false = written in hex
}

/// Why it did not arrive.
#[derive(Debug, PartialEq, Clone, Copy)]
pub enum Why {
    Space,       // the disk is too full
    Cancelled,   // the person stopped it
    Failed,      // the server said no
    Stopped,     // the connection broke
    Certificate, // the connection could not be trusted
    Changed,     // the file is not the one we pinned
}

/// `passing` is trouble that can be over in a moment.
#[derive(Debug, PartialEq)]
pub struct Trouble {
    pub why: Why,
    pub passing: bool,
}

fn trouble(why: Why) -> Trouble {
    Trouble { why, passing: why == Why::Stopped }
}

// A disk error: a full disk is worth saying so.
fn disk(error: std::io::Error) -> Trouble {
    trouble(if error.kind() == std::io::ErrorKind::StorageFull { Why::Space } else { Why::Failed })
}

/// The server's answer: its number, the final address and the bytes.
pub struct Answer {
    pub status: u16,
    pub url: String,
    pub body: Box<dyn Read>,
}

/// Ask over the web, from byte `from` on. Gives up when nothing arrives for half a minute.
pub fn web(url: &str, from: u64) -> Result<Answer, Trouble> {
    let agent = builder().timeout_connect(Duration::from_secs(30)).timeout_read(Duration::from_secs(30)).build();
    let mut request = agent.get(url);
    if from > 0 {
        request = request.set("Range", &format!("bytes={from}-"));
    }
    let response = match request.call() {
        Ok(response) | Err(ureq::Error::Status(_, response)) => response,
        Err(error) => return Err(trouble(if untrusted(&error.to_string()) { Why::Certificate } else { Why::Stopped })),
    };
    Ok(Answer { status: response.status(), url: response.get_url().to_string(), body: Box::new(response.into_reader()) })
}

// Bytes free for us where the file will be. None = Windows would not say.
pub fn free_space(folder: &Path) -> Option<u64> {
    let wide: Vec<u16> = folder.as_os_str().encode_wide().chain([0]).collect(); // ends with a zero
    let mut free = 0u64;
    // SAFETY: the text lives until the call ends and the number box is ours.
    unsafe { GetDiskFreeSpaceExW(PCWSTR(wide.as_ptr()), Some(&mut free), None, None) }.ok()?;
    Some(free)
}

// The half-downloaded file's name.
fn part_of(file: &Path) -> PathBuf {
    let mut name = file.as_os_str().to_os_string();
    name.push(".part");
    PathBuf::from(name)
}

fn size_of(path: &Path) -> u64 {
    std::fs::metadata(path).map_or(0, |m| m.len())
}

const PAUSES: [u64; 4] = [1000, 3000, 10000, 30000]; // milliseconds between tries

/// Fetch the file. A large one takes long enough for the Wi-Fi to drop or the computer to
/// sleep, so carry on by itself while more keeps arriving.
pub fn download(
    item: &Item,
    file: &Path,
    mut request: impl FnMut(&str, u64) -> Result<Answer, Trouble>,
    mut progress: impl FnMut(u64, u64),
    stopped: impl Fn() -> bool,
    mut wait: impl FnMut(u64),
) -> Result<(), Trouble> {
    let saved = || size_of(&part_of(file));
    let (mut from, mut arrived, mut tries) = (saved(), false, 0);
    loop {
        let error = match attempt(item, file, &mut request, &mut progress, &stopped) {
            Ok(()) => return Ok(()),
            Err(error) => error,
        };
        let now = saved();
        arrived |= now > from;
        // A connection that brings next to nothing does not count as working.
        if now.saturating_sub(from) > item.size / 1000 {
            from = now;
            tries = 0;
        }
        // If nothing arrived at all, say so at once.
        if !error.passing || !arrived || tries == PAUSES.len() {
            return Err(error);
        }
        wait(PAUSES[tries]);
        tries += 1;
        if stopped() {
            return Err(trouble(Why::Cancelled));
        }
    }
}

// One try.
fn attempt(
    item: &Item,
    file: &Path,
    request: &mut impl FnMut(&str, u64) -> Result<Answer, Trouble>,
    progress: &mut impl FnMut(u64, u64),
    stopped: &impl Fn() -> bool,
) -> Result<(), Trouble> {
    let check = || if stopped() { Err(trouble(Why::Cancelled)) } else { Ok(()) };
    check()?;
    let size = item.size;
    let part = part_of(file);
    let folder = file.parent().ok_or_else(|| trouble(Why::Failed))?;
    std::fs::create_dir_all(folder).map_err(disk)?;
    if file.exists() && size_of(file) == size {
        progress(size, size);
        return Ok(());
    }
    let mut have = size_of(&part);
    if have > size {
        std::fs::remove_file(&part).map_err(disk)?;
        have = 0;
    }
    // Leave 200 MB free.
    if free_space(folder).is_some_and(|free| free < size - have + 200_000_000) {
        return Err(trouble(Why::Space));
    }
    if have < size {
        let mut handle = std::fs::OpenOptions::new().create(true).write(true).truncate(false).open(&part).map_err(disk)?;
        let mut answer = request(item.url, have)?;
        check()?;
        if !answer.url.starts_with("https://") {
            return Err(trouble(Why::Failed));
        }
        if have > 0 && answer.status == 200 {
            have = 0; // it sent everything: write from the start
        } else if answer.status != if have > 0 { 206 } else { 200 } {
            let passing = answer.status >= 500 || answer.status == 429;
            return Err(Trouble { why: Why::Failed, passing });
        }
        handle.seek(SeekFrom::Start(have)).map_err(disk)?;
        progress(have, size);
        let mut chunk = vec![0u8; 64 * 1024];
        loop {
            let got = answer.body.read(&mut chunk);
            check()?;
            let got = got.map_err(|_| trouble(Why::Stopped))?;
            if got == 0 {
                break;
            }
            have += got as u64;
            if have > size {
                // Longer than pinned: corrupt. Never resume from it.
                drop(handle);
                let _ = std::fs::remove_file(&part);
                return Err(trouble(Why::Changed));
            }
            handle.write_all(&chunk[..got]).map_err(disk)?;
            progress(have, size);
        }
        if have < size {
            return Err(trouble(Why::Stopped));
        }
    } else {
        progress(size, size);
    }
    if !matches(item, &part, stopped)? {
        let _ = std::fs::remove_file(&part);
        return Err(trouble(Why::Changed));
    }
    // Only its size is checked from now on, so save it fully before it gets its name.
    std::fs::OpenOptions::new().write(true).open(&part).and_then(|f| f.sync_all()).map_err(disk)?;
    check()?;
    std::fs::rename(&part, file).map_err(disk)
}

// Is the checksum the pinned one?
fn matches(item: &Item, part: &Path, stopped: &impl Fn() -> bool) -> Result<bool, Trouble> {
    let mut file = std::fs::File::open(part).map_err(disk)?;
    let (mut short, mut long) = (Sha256::new(), Sha512::new());
    let mut chunk = vec![0u8; 64 * 1024];
    loop {
        if stopped() {
            return Err(trouble(Why::Cancelled));
        }
        let got = file.read(&mut chunk).map_err(disk)?;
        if got == 0 {
            break;
        }
        if item.sha512 { long.update(&chunk[..got]) } else { short.update(&chunk[..got]) }
    }
    let hash: Vec<u8> = if item.sha512 { long.finalize().to_vec() } else { short.finalize().to_vec() };
    let written = if item.base64 {
        use base64::Engine; // turns bytes into base64 text
        base64::engine::general_purpose::STANDARD.encode(&hash)
    } else {
        hash.iter().map(|b| format!("{b:02x}")).collect()
    };
    Ok(written == item.digest)
}

#[cfg(test)]
mod tests {
    use super::*; // the code above

    // The SHA-256 of "hello".
    const HELLO: &str = "2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824";

    fn answer(status: u16, body: &'static [u8]) -> Result<Answer, Trouble> {
        Ok(Answer { status, url: "https://x/f".into(), body: Box::new(body) })
    }

    // One test with its own folder: resume, then a wrong checksum.
    #[test]
    fn resumes_and_checks() {
        let folder = std::env::temp_dir().join(format!("islet-download-{}", std::process::id()));
        let file = folder.join("f");
        let item = Item { url: "https://x/f", size: 5, sha512: false, digest: HELLO, base64: false };
        let mut froms = Vec::new();
        let got = download(&item, &file, |_, from| {
            froms.push(from);
            if from == 0 { answer(200, b"hel") } else { answer(206, b"lo") }
        }, |_, _| {}, || false, |_| {});
        assert_eq!(got, Ok(()));
        assert_eq!(froms, [0, 3]);
        assert_eq!(std::fs::read(&file).unwrap(), b"hello");

        std::fs::remove_file(&file).unwrap();
        let got = download(&item, &file, |_, _| answer(200, b"jello"), |_, _| {}, || false, |_| {});
        assert_eq!(got, Err(trouble(Why::Changed)));
        assert!(!part_of(&file).exists());
        let _ = std::fs::remove_dir_all(&folder);
    }
}
