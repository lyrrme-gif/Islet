// Fetching Codex, OpenAI's program for the ChatGPT sign-in, ported from app/connector.js (MIT).
// Windows only. Not used by the engine yet: nothing is downloaded until something calls install.
// Left out: the Mac and Linux builds; sharing one install between two callers (the caller's job).

use crate::skydownload::{download, web, Item, Trouble, Why}; // the checked download
use std::io::{Read, Write}; // reading and writing bytes
use std::path::{Path, PathBuf}; // file places

pub const VERSION: &str = "0.178.0"; // the release we trust
const PROGRAM: &str = "codex.exe"; // the program itself
const HOST: &str = "codex-code-mode-host.exe"; // its helper for desktop tools

// The Windows builds: our name for the chip, OpenAI's name, exact size, SHA-512 in base64.
const BUILDS: [(&str, &str, u64, &str); 2] = [
    ("x64", "x86_64-pc-windows-msvc", 169649929, "/U9I4O4fMDw6NHxvFhgtWnE0LVnQHIOz/dE8ktVFCH/K6dE/3AeDTa2/02KJ9/Itle7zxIyTjYepypJJmLnzAg=="),
    ("arm64", "aarch64-pc-windows-msvc", 157676187, "Jjm78BUZa0emHO1MzFsmj/8M+rsmyUWcBvBJwILosu0CIqCZ894YyxEAI7Z/8a7Eebd1RgUgLJ8yNPoKOhfxCA=="),
];

// A failure that will not go away by trying again.
fn fail(why: Why) -> Trouble {
    Trouble { why, passing: false }
}

// A disk error: a full disk is worth saying so.
fn disk(error: std::io::Error) -> Trouble {
    fail(if error.kind() == std::io::ErrorKind::StorageFull { Why::Space } else { Why::Failed })
}

// A real file with something in it (a link does not count).
fn installed(file: &Path) -> bool {
    std::fs::symlink_metadata(file).is_ok_and(|m| m.is_file() && m.len() > 0)
}

/// Where the program is, once both files are there.
pub fn connector_path(folder: &Path) -> Option<PathBuf> {
    let bin = folder.join(VERSION); // each version has its own folder
    let program = bin.join(PROGRAM); // the program
    (installed(&program) && installed(&bin.join(HOST))).then_some(program)
}

// Fill the buffer. False = the stream ended first.
fn fill(from: &mut impl Read, buffer: &mut [u8]) -> Result<bool, Trouble> {
    match from.read_exact(buffer) {
        Ok(()) => Ok(true),
        Err(e) if e.kind() == std::io::ErrorKind::UnexpectedEof => Ok(false),
        Err(_) => Err(fail(Why::Changed)), // a broken archive
    }
}

// A text field of a tar header: it ends at the first zero byte.
fn field(bytes: &[u8]) -> String {
    let end = bytes.iter().position(|b| *b == 0).unwrap_or(bytes.len()); // where it stops
    String::from_utf8_lossy(&bytes[..end]).into_owned()
}

// Read through a tar stream and copy the one file called `wanted` into `out`.
// Names inside the archive never become places on the disk.
fn copy_entry(tar: &mut impl Read, wanted: &str, out: &mut impl Write) -> Result<(), Trouble> {
    let mut found = false; // seen it yet?
    let mut header = [0u8; 512]; // one description block
    let mut block = [0u8; 512]; // one block of content
    while fill(tar, &mut header)? {
        if header.iter().all(|b| *b == 0) {
            continue; // an empty block
        }
        let size = u64::from_str_radix(field(&header[124..136]).trim(), 8).map_err(|_| fail(Why::Changed))?; // written in octal
        if size > 2_000_000_000 {
            return Err(fail(Why::Changed)); // far too big
        }
        let prefix = field(&header[345..500]); // the front part of a long name
        let short = field(&header[0..100]); // the rest
        let name = if prefix.is_empty() { short } else { format!("{prefix}/{short}") };
        let take = name == wanted && (header[156] == b'0' || header[156] == 0); // a plain file with our name
        if take && (size == 0 || found) {
            return Err(fail(Why::Changed)); // empty, or there twice
        }
        let mut left = size; // bytes of content still to come
        while left > 0 {
            if !fill(tar, &mut block)? {
                return Err(fail(Why::Changed)); // cut off
            }
            let part = left.min(512) as usize; // the rest of the block is padding
            if take {
                out.write_all(&block[..part]).map_err(disk)?;
            }
            left -= part as u64;
        }
        found |= take;
    }
    found.then_some(()).ok_or_else(|| fail(Why::Changed))
}

/// Unpack one file of a .tgz into `output`. It gets its name only when complete.
pub fn extract(archive: &Path, wanted: &str, output: &Path) -> Result<(), Trouble> {
    let mut new = output.as_os_str().to_os_string(); // work under another name
    new.push(".new");
    let new = PathBuf::from(new);
    let _ = std::fs::remove_file(&new); // left from a crash
    let result = (|| {
        let packed = std::fs::File::open(archive).map_err(disk)?;
        let mut tar = flate2::read::GzDecoder::new(std::io::BufReader::new(packed)); // unzip on the way
        let mut file = std::fs::OpenOptions::new().write(true).create_new(true).open(&new).map_err(disk)?;
        copy_entry(&mut tar, wanted, &mut file)?;
        file.sync_all().map_err(disk)?; // really on the disk
        drop(file); // close before renaming
        std::fs::rename(&new, output).map_err(disk)
    })();
    let _ = std::fs::remove_file(&new); // gone already after success
    result
}

/// Download and unpack the connector into `folder`, unless it is already there.
pub fn install(folder: &Path, arch: &str, progress: impl FnMut(u64, u64), stopped: impl Fn() -> bool) -> Result<PathBuf, Trouble> {
    let (_, target, size, digest) = BUILDS.into_iter().find(|b| b.0 == arch).ok_or_else(|| fail(Why::Failed))?;
    if let Some(path) = connector_path(folder) {
        return Ok(path); // nothing to do
    }
    let bin = folder.join(VERSION);
    let archive = bin.join("connector.tgz");
    let _ = std::fs::remove_file(&archive); // only a freshly checked file is trusted
    let url = format!("https://registry.npmjs.org/@openai/codex/-/codex-{VERSION}-win32-{arch}.tgz");
    let item = Item { url: &url, size, sha512: true, digest, base64: true };
    let wait = |ms| std::thread::sleep(std::time::Duration::from_millis(ms));
    download(&item, &archive, web, progress, &stopped, wait)?;
    let unpacked = [HOST, PROGRAM].into_iter().try_for_each(|name| {
        if stopped() {
            return Err(fail(Why::Cancelled));
        }
        let file = bin.join(name);
        if installed(&file) {
            return Ok(()); // never replace a program that may be running
        }
        extract(&archive, &format!("package/vendor/{target}/bin/{name}"), &file)
    });
    let _ = std::fs::remove_file(&archive); // not needed either way
    unpacked?;
    // Older versions are no longer used.
    for entry in std::fs::read_dir(folder).map_err(disk)?.flatten() {
        if entry.file_name() != VERSION {
            let path = entry.path();
            let _ = if path.is_dir() { std::fs::remove_dir_all(path) } else { std::fs::remove_file(path) };
        }
    }
    connector_path(folder).ok_or_else(|| fail(Why::Failed))
}

#[cfg(test)] // only built for tests
mod tests {
    use super::*; // the code above

    // One tar entry: header plus padded content.
    fn entry(name: &str, data: &[u8]) -> Vec<u8> {
        let mut block = vec![0u8; 512]; // the header
        block[..name.len()].copy_from_slice(name.as_bytes());
        block[124..135].copy_from_slice(format!("{:011o}", data.len()).as_bytes()); // size in octal
        block[156] = b'0'; // a plain file
        block.extend_from_slice(data);
        block.resize(block.len().div_ceil(512) * 512, 0); // pad
        block
    }

    // Run the reader over a tar in memory.
    fn run(tar: &[u8]) -> (Result<(), Trouble>, Vec<u8>) {
        let mut out = Vec::new();
        let result = copy_entry(&mut &tar[..], "package/a", &mut out);
        (result, out)
    }

    #[test]
    fn takes_only_the_wanted_file() {
        let data = vec![7u8; 700]; // longer than one block
        let tar = [entry("../evil", b"x"), entry("package/a", &data)].concat();
        assert_eq!(run(&tar), (Ok(()), data));
        assert_eq!(run(&entry("other", b"x")).0, Err(fail(Why::Changed))); // missing
        let twice = [entry("package/a", b"1"), entry("package/a", b"2")].concat();
        assert_eq!(run(&twice).0, Err(fail(Why::Changed)));
        assert_eq!(run(&tar[..tar.len() - 512]).0, Err(fail(Why::Changed))); // cut off
    }
}
