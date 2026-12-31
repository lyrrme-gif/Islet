// Asks Windows to leave in memory what a program uses now, ported from app/windows-memory.js (MIT).
// When memory is full, Windows moves programs that nobody used for a minute out to the disk.
// Bringing speech back from there took 5 to 119 seconds in Opensky.
// Not used by the engine yet.

use windows::Win32::Foundation::CloseHandle; // gives a handle back to Windows
use windows::Win32::System::Memory::{SetProcessWorkingSetSizeEx, SETPROCESSWORKINGSETSIZEEX_FLAGS}; // sets the memory limits
use windows::Win32::System::ProcessStatus::{GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS}; // reads the memory in use
use windows::Win32::System::Threading::{OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SET_QUOTA}; // opens a program

// Keep the program with this number in memory. False means Windows did not allow it.
pub fn keep_in_memory(pid: u32) -> bool {
    // SAFETY: the handle is our own, used only here and closed before we leave.
    unsafe {
        // Only to change this limit and to read how much memory it uses.
        let Ok(program) = OpenProcess(PROCESS_SET_QUOTA | PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else {
            return false; // no such program, or not ours to change
        };
        let size = std::mem::size_of::<PROCESS_MEMORY_COUNTERS>() as u32; // Windows wants the box's size
        let mut counters = PROCESS_MEMORY_COUNTERS { cb: size, ..Default::default() }; // the box for the answer
        let kept = GetProcessMemoryInfo(program, &mut counters, size).is_ok() && {
            let used = counters.WorkingSetSize; // bytes in memory right now
            // A firm minimum (0x1). It can still use more than the second number (0x8).
            SetProcessWorkingSetSizeEx(program, used, used * 2, SETPROCESSWORKINGSETSIZEEX_FLAGS(0x1 | 0x8)).is_ok()
        };
        let _ = CloseHandle(program); // always give the handle back
        kept
    }
}

#[cfg(test)]
mod tests {
    use super::*; // the code above

    // It works on a program of ours, and says no for one that does not exist.
    #[test]
    fn keeps_a_real_program() {
        let mut child = std::process::Command::new("ping").args(["-n", "5", "127.0.0.1"]).stdout(std::process::Stdio::null()).spawn().unwrap(); // a small program that waits
        std::thread::sleep(std::time::Duration::from_millis(300)); // let it start
        assert!(keep_in_memory(child.id())); // allowed
        let _ = child.kill(); // stop it
        let _ = child.wait(); // and tidy up
        assert!(!keep_in_memory(u32::MAX)); // nobody has this number
    }
}
