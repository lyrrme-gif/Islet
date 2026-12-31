// Replaces a small file safely, ported from Opensky's app/save-file.js (MIT).
// If anything fails, the old file stays. Left out: `flush` for large files (nothing needs it yet).
// Not used by the engine yet.

use std::fs; // files
use std::io::{self, Write}; // writing and errors
use std::path::Path; // file locations
use std::time::{SystemTime, UNIX_EPOCH}; // for a new name each time

/// Writes `data` to a new file beside `file`, flushes it, then renames it over `file`.
/// Without the flush, a power cut can leave a file full of zeros.
pub fn save_file(file: &Path, data: &[u8]) -> io::Result<()> {
    let time = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_nanos()); // the time now
    let mut next = file.as_os_str().to_owned(); // start from the real name
    next.push(format!(".{}-{time}", std::process::id())); // add a part nobody else uses
    let next = std::path::PathBuf::from(next); // the temporary file
    let result = (|| {
        let mut handle = fs::OpenOptions::new().write(true).create_new(true).open(&next)?; // must be new
        handle.write_all(data)?; // put the data in
        if let Err(error) = handle.sync_all() {
            // Some network drives cannot flush. Saving there still works.
            if error.kind() != io::ErrorKind::Unsupported {
                return Err(error);
            }
        }
        drop(handle); // close before renaming
        fs::rename(&next, file) // swap it in
    })();
    if result.is_err() {
        let _ = fs::remove_file(&next); // clean up, the old file is untouched
    }
    result
}

#[cfg(test)] // only built when testing
mod tests {
    use super::*; // everything above

    #[test]
    fn replaces_and_leaves_nothing_behind() {
        let folder = std::env::temp_dir().join(format!("islet-save-{}", std::process::id())); // own folder
        fs::create_dir_all(&folder).unwrap();
        let file = folder.join("a.json");
        save_file(&file, b"one").unwrap(); // new file
        save_file(&file, b"two").unwrap(); // replaces it
        assert_eq!(fs::read(&file).unwrap(), b"two");
        assert_eq!(fs::read_dir(&folder).unwrap().count(), 1); // no temporary file left
        fs::remove_dir_all(&folder).unwrap(); // tidy up
    }
}
