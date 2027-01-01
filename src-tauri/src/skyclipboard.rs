// The real Windows clipboard for skypaste.rs: save everything, write our text with a mark, give it all back.
#![allow(dead_code)] // not used by the engine yet

use crate::skypaste::Clipboard; // what a paste needs
use windows::core::HSTRING; // Windows text
use windows::Win32::Foundation::{GlobalFree, HANDLE, HGLOBAL}; // clipboard memory blocks
use windows::Win32::System::DataExchange::{CloseClipboard, EmptyClipboard, EnumClipboardFormats, GetClipboardData, OpenClipboard, RegisterClipboardFormatW, SetClipboardData}; // the clipboard
use windows::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock, GMEM_MOVEABLE}; // reading and filling a block

const TEXT: u32 = 13; // plain text (CF_UNICODETEXT)
const LIMIT: usize = 256 * 1024 * 1024; // more than this is not saved

// The clipboard, opened. Closed again when dropped.
struct Open;

impl Open {
    // Another app may hold it for a moment: try for 200 ms.
    fn new() -> Result<Open, ()> {
        for _ in 0..20 {
            if unsafe { OpenClipboard(None) }.is_ok() {
                return Ok(Open);
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        Err(())
    }
}

impl Drop for Open {
    fn drop(&mut self) {
        let _ = unsafe { CloseClipboard() };
    }
}

// Formats that are not plain memory (pictures as handles, drawings). Windows rebuilds a bitmap from the DIB kept beside it.
fn is_handle(format: u32) -> bool {
    matches!(format, 2 | 3 | 9 | 14 | 0x80 | 0x82 | 0x83 | 0x8E | 0x300..=0x3FF)
}

// The number of the format called "name".
fn format(name: &str) -> u32 {
    unsafe { RegisterClipboardFormatW(&HSTRING::from(name)) }
}

// The bytes stored under a format (clipboard open).
fn read(format: u32) -> Option<Vec<u8>> {
    unsafe {
        let block = HGLOBAL(GetClipboardData(format).ok()?.0);
        let size = GlobalSize(block);
        if size == 0 || size > LIMIT {
            return None;
        }
        let start = GlobalLock(block);
        if start.is_null() {
            return None;
        }
        let bytes = std::slice::from_raw_parts(start as *const u8, size).to_vec();
        let _ = GlobalUnlock(block);
        Some(bytes)
    }
}

// Store bytes under a format (clipboard open and emptied).
fn put(format: u32, bytes: &[u8]) -> Result<(), ()> {
    unsafe {
        let block = GlobalAlloc(GMEM_MOVEABLE, bytes.len()).map_err(|_| ())?;
        let start = GlobalLock(block);
        if start.is_null() {
            let _ = GlobalFree(Some(block));
            return Err(());
        }
        std::ptr::copy_nonoverlapping(bytes.as_ptr(), start as *mut u8, bytes.len());
        let _ = GlobalUnlock(block);
        if SetClipboardData(format, Some(HANDLE(block.0))).is_err() {
            let _ = GlobalFree(Some(block)); // still ours
            return Err(());
        }
        Ok(())
    }
}

// The real clipboard.
pub struct WindowsClipboard;

impl Clipboard for WindowsClipboard {
    type Saved = Vec<(u32, Vec<u8>)>; // each format and its bytes

    // Every format, or an error: half a clipboard must not replace a whole one.
    fn save(&mut self) -> Result<Self::Saved, ()> {
        let _open = Open::new()?;
        let (mut saved, mut total, mut next) = (Vec::new(), 0, 0);
        let mut skipped = false;
        loop {
            next = unsafe { EnumClipboardFormats(next) };
            if next == 0 {
                break;
            }
            if is_handle(next) {
                skipped = true;
                continue;
            }
            let bytes = read(next).ok_or(())?;
            total += bytes.len();
            if total > LIMIT {
                return Err(());
            }
            saved.push((next, bytes));
        }
        // A picture we could not copy must at least have its DIB (8 or 17).
        if skipped && !saved.iter().any(|(f, _)| *f == 8 || *f == 17) {
            return Err(());
        }
        Ok(saved)
    }

    fn write(&mut self, text: &str, mark: &str) -> Result<(), ()> {
        let _open = Open::new()?;
        unsafe { EmptyClipboard() }.map_err(|_| ())?;
        let wide: Vec<u8> = text.encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect();
        put(TEXT, &wide)?;
        put(format("IsletPasteMark"), mark.as_bytes())?;
        let _ = put(format("ExcludeClipboardContentFromMonitorProcessing"), &[0]); // keep it out of clipboard history
        Ok(())
    }

    fn owns(&mut self, mark: &str) -> Result<bool, ()> {
        let _open = Open::new()?;
        Ok(read(format("IsletPasteMark")).is_some_and(|bytes| bytes.starts_with(mark.as_bytes())))
    }

    fn restore(&mut self, saved: &Self::Saved) -> Result<(), ()> {
        let _open = Open::new()?;
        unsafe { EmptyClipboard() }.map_err(|_| ())?;
        saved.iter().try_for_each(|(format, bytes)| put(*format, bytes))
    }
}

// Tests, run with: cargo test skyclipboard. The live one replaces your clipboard for a moment.
#[cfg(test)]
mod tests {
    use super::*; // the code above

    #[test]
    fn pictures_as_handles_are_known() {
        assert!(is_handle(2) && !is_handle(TEXT) && !is_handle(8));
    }

    #[test]
    #[ignore] // touches the real clipboard
    fn live_paste_gives_it_back() {
        let mut board = WindowsClipboard;
        let before = board.save().unwrap();
        board.write("islet test", "mark").unwrap();
        assert_eq!(board.owns("mark"), Ok(true));
        board.restore(&before).unwrap();
        assert_eq!(board.owns("mark"), Ok(false));
    }
}