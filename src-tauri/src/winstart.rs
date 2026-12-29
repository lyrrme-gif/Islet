// Islet's look on the real Windows Start menu and search window: loads our helper (native/starttap) into it and tells it the look.
use std::os::windows::process::CommandExt; // "run without a console window"
use std::sync::atomic::{AtomicI32, Ordering}; // a number two threads can share safely
use std::sync::Once; // "do this only one time"
use windows::Win32::Foundation::CloseHandle; // closing things
use windows::Win32::System::Diagnostics::ToolHelp::{CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS}; // the list of running programs

static LOOK: AtomicI32 = AtomicI32::new(0); // 0 = off, 1 = glass, 2 = frost, 3 = clear
static WATER: AtomicI32 = AtomicI32::new(0); // 1 = water edge on
static START: Once = Once::new(); // the worker thread starts once
const FOLDER: &str = r"C:\Users\Public\Islet"; // a folder both Islet and the Start menu (a locked-down program) can reach
const TAP_ID: windows::core::GUID = windows::core::GUID::from_u128(0x2b9e4c11_7a0d_4f63_8c21_1d9a44e05b37); // same id as in tap.cpp

// The page calls this with the setting's value.
#[tauri::command]
pub fn winstart_look(look: String, water: bool) {
    WATER.store(water as i32, Ordering::SeqCst); // remember the water choice
    let number = match look.as_str() { "glass" => 1, "frost" => 2, "clear" => 3, _ => 0 }; // word to number
    LOOK.store(number, Ordering::SeqCst); // remember it
    if number != 0 { START.call_once(|| { std::thread::spawn(work); }); } // start the worker the first time it is needed
}

// Writes the wanted look every second (when the writing stops, the helper restores the menu) and loads the helper when missing.
fn work() {
    let _ = std::fs::create_dir_all(FOLDER); // the shared folder
    let _ = std::process::Command::new("icacls").args([FOLDER, "/grant", "*S-1-15-2-1:(OI)(CI)(M)"]).creation_flags(0x0800_0000).status(); // let Store-style programs use it
    let mut hosts = [("StartMenuExperienceHost.exe", "start-alive.txt", 0), ("SearchHost.exe", "search-alive.txt", 0)]; // program, its "loaded" file, ticks before the next try
    loop {
        let look = LOOK.load(Ordering::SeqCst); // the wanted look
        let _ = std::fs::write(format!(r"{FOLDER}\start-look.txt"), format!("{look}{}", WATER.load(Ordering::SeqCst))); // tell the helper: look, then water
        for (program, note, wait) in hosts.iter_mut() {
            if *wait > 0 { *wait -= 1; } // count down
            else if look != 0 {
                let alive = std::fs::read_to_string(format!(r"{FOLDER}\{note}")).ok().and_then(|t| t.trim().parse::<u32>().ok()); // who has the helper
                if let Some(pid) = process(program).filter(|&pid| alive != Some(pid)) { // it is running without it
                    if let Err(error) = load(pid) { eprintln!("winstart: {error}"); } // load it
                    *wait = 10; // give it 10 seconds before trying again
                }
            }
        }
        std::thread::sleep(std::time::Duration::from_secs(1)); // once a second
    }
}

// The number of a running program, found by its file name.
pub(crate) fn process(program: &str) -> Option<u32> {
    unsafe {
        let list = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0).ok()?; // a photo of the running programs
        let mut entry = PROCESSENTRY32W { dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32, ..Default::default() }; // one row
        let mut found = None; // nothing yet
        let mut more = Process32FirstW(list, &mut entry).is_ok(); // the first row
        while more && found.is_none() {
            let name = String::from_utf16_lossy(&entry.szExeFile); // its file name
            if name.trim_end_matches('\0').eq_ignore_ascii_case(program) { found = Some(entry.th32ProcessID); }
            more = Process32NextW(list, &mut entry).is_ok(); // next row
        }
        let _ = CloseHandle(list); // done with the photo
        found
    }
}

// Copy the built helper into the shared folder and ask Windows to load it into the Start menu.
fn load(pid: u32) -> Result<(), String> {
    let beside = std::env::current_exe().ok().map(|exe| exe.with_file_name("islet_start_tap.dll")); // next to islet.exe
    let project = std::path::PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../native/starttap/out/islet_start_tap.dll")); // in the project
    let from = beside.into_iter().chain([project]).find(|path| path.is_file()).ok_or("islet_start_tap.dll not found: run native/starttap/build.cmd")?;
    let info = from.metadata().map_err(|e| e.to_string())?; // its size and date
    let stamp = info.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs()); // date as a number
    let to = format!(r"{FOLDER}\start-tap-{stamp}-{}.dll", info.len()); // one copy per build: the copy the menu loads
    if !std::path::Path::new(&to).is_file() { std::fs::copy(&from, &to).map_err(|e| e.to_string())?; } // copy it once
    crate::winbar::attach(pid, &to, TAP_ID) // the same "attach" call as the taskbar
}
