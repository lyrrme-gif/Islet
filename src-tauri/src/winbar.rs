// Glass / Frost on the real Windows taskbar: loads our helper DLL (native/taskbartap) into Explorer and tells it the look.
use std::sync::atomic::{AtomicI32, Ordering}; // a number two threads can share safely
use std::sync::Once; // "do this only one time"
use windows::core::{s, w, GUID, HRESULT, PCWSTR}; // Windows text and id types
use windows::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE}; // closing things; "no file"
use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW}; // loading a Windows library
use windows::Win32::System::Memory::{CreateFileMappingW, MapViewOfFile, FILE_MAP_ALL_ACCESS, PAGE_READWRITE}; // shared memory
use windows::Win32::System::Threading::{OpenMutexW, SYNCHRONIZATION_SYNCHRONIZE}; // checking the helper's flag
use windows::Win32::UI::WindowsAndMessaging::{FindWindowW, GetWindowThreadProcessId}; // finding the taskbar

static LOOK: AtomicI32 = AtomicI32::new(0); // 0 = off, 1 = glass, 2 = frost
static WATER: AtomicI32 = AtomicI32::new(1); // 1 = the water edge is on
static START: Once = Once::new(); // the worker thread starts once
const TAP_ID: GUID = GUID::from_u128(0x6f1d7a52_3c1e_4b8a_9a11_5e2b7c40d821); // same id as in tap.cpp

// The shape of Windows' "attach to XAML" function.
type Attach = unsafe extern "system" fn(PCWSTR, u32, PCWSTR, PCWSTR, GUID, PCWSTR) -> HRESULT;

// Turn text into the kind Windows wants (16-bit, ending in 0).
fn wide(text: &str) -> Vec<u16> { text.encode_utf16().chain(std::iter::once(0)).collect() }

// The page calls this with the setting's value.
#[tauri::command]
pub fn winbar_look(look: String, water: bool) {
    let number = match look.as_str() { "glass" => 1, "frost" => 2, _ => 0 }; // word to number
    LOOK.store(number, Ordering::SeqCst); // remember it
    WATER.store(i32::from(water), Ordering::SeqCst); // and the water edge
    if number != 0 { START.call_once(|| { std::thread::spawn(work); }); } // start the worker the first time it is needed
}

// Keeps the shared number up to date and loads the helper when it is missing (also after Explorer restarts).
fn work() {
    // Shared memory that only exists while Islet runs: when Islet closes, the helper sees it gone and restores the taskbar.
    let Ok(map) = (unsafe { CreateFileMappingW(INVALID_HANDLE_VALUE, None, PAGE_READWRITE, 0, 8, w!("Local\\IsletTaskbarLook")) }) else { return };
    let view = unsafe { MapViewOfFile(map, FILE_MAP_ALL_ACCESS, 0, 0, 8) }; // open it for writing
    if view.Value.is_null() { return; } // could not: give up
    let mut wait = 0; // ticks left before the next loading try
    loop {
        let look = LOOK.load(Ordering::SeqCst); // the wanted look
        unsafe { *(view.Value as *mut i32) = look }; // put it in the shared memory
        unsafe { *(view.Value as *mut i32).add(1) = WATER.load(Ordering::SeqCst) }; // the second number: water edge
        if wait > 0 { wait -= 1; } // count down
        else if look != 0 && !loaded() { // wanted, but no helper in Explorer
            if let Err(error) = load() { eprintln!("winbar: {error}"); } // load it, print what went wrong
            wait = 20; // give it 10 seconds before trying again
        }
        std::thread::sleep(std::time::Duration::from_millis(500)); // twice a second
    }
}

// Is the helper already inside Explorer? It holds a named flag while it is.
fn loaded() -> bool {
    match unsafe { OpenMutexW(SYNCHRONIZATION_SYNCHRONIZE, false, w!("Local\\IsletTaskbarTapAlive")) } {
        Ok(handle) => { let _ = unsafe { CloseHandle(handle) }; true } // found: close our look at it
        Err(_) => false, // not found
    }
}

// Find the built DLL: next to the program, or where the build script puts it in the project.
fn source() -> Option<std::path::PathBuf> {
    let beside = std::env::current_exe().ok().map(|exe| exe.with_file_name("islet_tap.dll")); // next to islet.exe
    let project = std::path::PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../native/taskbartap/out/islet_tap.dll")); // in the project
    beside.into_iter().chain([project]).find(|path| path.is_file()) // the first one that exists
}

// Copy the DLL aside (Explorer keeps it locked, so the build stays free) and ask Windows to load it into Explorer.
fn load() -> Result<(), String> {
    let from = source().ok_or("islet_tap.dll not found: run native/taskbartap/build.cmd")?; // the built file
    let info = from.metadata().map_err(|e| e.to_string())?; // its size and date
    let stamp = info.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs()); // date as a number
    let folder = std::path::PathBuf::from(std::env::var("APPDATA").map_err(|e| e.to_string())?).join("Islet"); // Islet's data folder
    let _ = std::fs::create_dir_all(&folder); // make sure it exists
    let to = folder.join(format!("taskbar-tap-{stamp}-{}.dll", info.len())); // one copy per build
    if !to.is_file() { std::fs::copy(&from, &to).map_err(|e| e.to_string())?; } // copy it once
    let bar = unsafe { FindWindowW(w!("Shell_TrayWnd"), None) }.map_err(|e| e.to_string())?; // the taskbar window
    let mut pid = 0u32; // the number of the program that owns it
    unsafe { GetWindowThreadProcessId(bar, Some(&mut pid)) }; // ask Windows
    attach(pid, &to.to_string_lossy(), TAP_ID)
}

// Ask Windows to load a helper DLL into a program that draws with XAML (also used for the Start menu).
pub(crate) fn attach(pid: u32, dll: &str, id: GUID) -> Result<(), String> {
    let path = wide(dll); // as Windows text
    let library = unsafe { LoadLibraryW(w!("Windows.UI.Xaml.dll")) }.map_err(|e| e.to_string())?; // the XAML library
    let found = unsafe { GetProcAddress(library, s!("InitializeXamlDiagnosticsEx")) }.ok_or("attach call missing")?; // the call in it
    let call: Attach = unsafe { std::mem::transmute(found) }; // tell Rust what kind of function it is
    let mut result = HRESULT::from_win32(1168); // start as "that name is taken" (ERROR_NOT_FOUND)
    for number in 1..=100 { // try connection names one by one
        let name = wide(&format!("VisualDiagConnection{number}")); // Windows expects names like this
        result = unsafe { call(PCWSTR(name.as_ptr()), pid, PCWSTR::null(), PCWSTR(path.as_ptr()), id, PCWSTR::null()) }; // try to load
        if result != HRESULT::from_win32(1168) { break; } // done, or a different problem
    }
    result.ok().map_err(|e| e.to_string()) // 0 = worked
}
