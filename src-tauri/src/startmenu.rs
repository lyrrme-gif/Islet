// Islet's own Start menu: its window, and the Windows key that opens it.
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering}; // values shared between threads
use std::sync::OnceLock; // set once, read anywhere
use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, WebviewUrl, WebviewWindowBuilder, WindowEvent};
use windows::Win32::Foundation::{LPARAM, LRESULT, WPARAM}; // the numbers Windows hands a hook
use windows::Win32::UI::Input::KeyboardAndMouse::*; // sending key presses
use windows::Win32::UI::WindowsAndMessaging::*; // the keyboard hook

const OURS: usize = 0x151E7; // our mark on the keys we send ourselves
static LOOK: AtomicU8 = AtomicU8::new(0); // 0 = off, 1 = glass, 2 = frost
static APP: OnceLock<AppHandle> = OnceLock::new(); // the running app, for the hook
static HELD: AtomicBool = AtomicBool::new(false); // the Windows key is down
static ALONE: AtomicBool = AtomicBool::new(false); // no other key was pressed with it

// The setting changed: remember it and start the key hook the first time it is on.
#[tauri::command]
pub fn start_look(app: AppHandle, look: String) {
    let number = match look.as_str() { "glass" => 1, "frost" => 2, _ => 0 };
    LOOK.store(number, Ordering::SeqCst);
    if number == 0 { if let Some(w) = app.get_webview_window("startmenu") { let _ = w.hide(); } return; }
    if APP.set(app).is_err() { return; } // the hook already runs
    std::thread::spawn(|| unsafe {
        if let Err(e) = SetWindowsHookExW(WH_KEYBOARD_LL, Some(hook), None, 0) { note(&format!("key hook failed: {e}")); return; }
        note("key hook on");
        if let Err(e) = SetWindowsHookExW(WH_MOUSE_LL, Some(mouse), None, 0) { note(&format!("mouse hook failed: {e}")); }
        std::thread::spawn(|| find_button()); // where the Start button is
        let mut message = MSG::default(); // a hook needs a message loop on its thread
        while GetMessageW(&mut message, None, 0, 0).as_bool() {}
    });
}

// A short diary in %APPDATA%\Islet\startmenu.log: only what the menu does, never what is typed.
fn note(text: &str) {
    use std::io::Write; // writing to a file
    let path = r"C:\Users\Public\islet-startmenu.log" /* a place every program sees the same */;
    let fresh = std::fs::metadata(&path).map(|m| m.len() > 20_000).unwrap_or(false); // too long: start again
    if let Ok(mut file) = std::fs::OpenOptions::new().create(true).write(true).append(!fresh).truncate(fresh).open(&path) {
        let seconds = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|t| t.as_secs()).unwrap_or(0);
        let _ = writeln!(file, "{seconds} {text}");
    }
}

// One key press or release, as data for SendInput.
fn key(code: u16, up: bool) -> INPUT {
    let flags = if up { KEYEVENTF_KEYUP } else { KEYBD_EVENT_FLAGS(0) };
    INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: VIRTUAL_KEY(code), dwFlags: flags, dwExtraInfo: OURS, ..Default::default() } } }
}

// Windows calls this for every key.
unsafe extern "system" fn hook(code: i32, what: WPARAM, data: LPARAM) -> LRESULT {
    if code >= 0 {
        let info = &*(data.0 as *const KBDLLHOOKSTRUCT); // which key
        let ours = info.dwExtraInfo == OURS; // sent by this menu itself (keys from keyboard software still count)
        let win = info.vkCode == VK_LWIN.0 as u32 || info.vkCode == VK_RWIN.0 as u32;
        let down = what.0 as u32 == WM_KEYDOWN || what.0 as u32 == WM_SYSKEYDOWN;
        if !ours {
            if win && down {
                if !HELD.swap(true, Ordering::SeqCst) { ALONE.store(true, Ordering::SeqCst); }
            } else if down {
                ALONE.store(false, Ordering::SeqCst); // a shortcut like Win+E
            } else if win {
                HELD.store(false, Ordering::SeqCst);
                let alone = ALONE.load(Ordering::SeqCst);
                std::thread::spawn(move || note(&format!("Windows key released, alone={alone}, look={}", LOOK.load(Ordering::SeqCst))));
                if ALONE.swap(false, Ordering::SeqCst) && LOOK.load(Ordering::SeqCst) > 0 {
                    // An unused key first, so Windows does not open its own menu, then the release we held back.
                    SendInput(&[key(0xE8, false), key(0xE8, true), key(info.vkCode as u16, true)], std::mem::size_of::<INPUT>() as i32);
                    std::thread::spawn(toggle); // a hook must answer fast
                    return LRESULT(1);
                }
            }
        }
    }
    CallNextHookEx(None, code, what, data)
}

// Open the menu, or close it when it is showing.
fn toggle() {
    let Some(app) = APP.get() else { return };
    let window = match app.get_webview_window("startmenu") {
        Some(w) => w,
        None => {
            let built = WebviewWindowBuilder::new(app, "startmenu", WebviewUrl::App("startmenu.html".into()))
                .title("Islet Start").inner_size(640.0, 640.0).decorations(false).resizable(false)
                .transparent(true).shadow(false).disable_drag_drop_handler() /* lets the page drag icons */.always_on_top(true).skip_taskbar(true).visible(false)

                .build();
            let w = match built { Ok(w) => w, Err(e) => { note(&format!("window failed: {e}")); return; } };
            let copy = w.clone();
            w.on_window_event(move |event| { if let WindowEvent::Focused(false) = event { let _ = copy.hide(); } }); // click elsewhere = close
            std::thread::sleep(std::time::Duration::from_millis(600)); // let the page load the first time
            w
        }
    };
    if window.is_visible().unwrap_or(false) { let _ = window.hide(); return; }
    // Bottom middle of the main screen, just above the taskbar.
    if let (Ok(Some(screen)), Ok(size)) = (window.primary_monitor(), window.outer_size()) {
        let area = screen.work_area();
        let x = area.position.x + (area.size.width as i32 - size.width as i32) / 2;
        let y = area.position.y + area.size.height as i32 - size.height as i32 - 12;
        let _ = window.set_position(PhysicalPosition::new(x, y));
    }
    if let (Ok(at), Ok(size)) = (window.outer_position(), window.outer_size()) { *SHOT.lock().unwrap() = shot(at.x, at.y, size.width as i32, size.height as i32); } // picture first, while still hidden
    let _ = window.show();
    let focus = window.set_focus();
    note(&format!("menu shown, visible={:?}, focus={focus:?}", window.is_visible()));
    let look = if LOOK.load(Ordering::SeqCst) == 2 { "frost" } else { "glass" };
    let _ = window.emit("start-open", (look, std::env::var("USERNAME").unwrap_or_default()));
}

// The power buttons.
#[tauri::command]
pub fn start_power(action: String) {
    let (program, words): (&str, &[&str]) = match action.as_str() {
        "sleep" => ("rundll32", &["powrprof.dll,SetSuspendState", "0,1,0"]),
        "restart" => ("shutdown", &["/r", "/t", "0"]),
        "shutdown" => ("shutdown", &["/s", "/t", "0"]),
        _ => return,
    };
    let _ = std::process::Command::new(program).args(words).spawn();
}

static SHOT: std::sync::Mutex<Vec<u8>> = std::sync::Mutex::new(Vec::new()); // the newest screenshot

// The screen where the menu will be (and a little around it), as 8 bytes of corner followed by a BMP.
fn shot(x: i32, y: i32, w: i32, h: i32) -> Vec<u8> {
    use windows::Win32::Graphics::Gdi::*; // Windows' drawing functions
    let (left, top, w, h) = (x - 60, y - 60, w + 120, h + 120); // room for the bend at the rim
    unsafe {
        let info = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: 40, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() }; // 32 bit, top row first
        let screen = GetDC(None); // the whole screen
        let dc = CreateCompatibleDC(Some(screen)); // a drawing surface in memory
        let mut dots = std::ptr::null_mut(); // will point at the picture's dots
        let mut out = Vec::new();
        if let Ok(bitmap) = CreateDIBSection(Some(dc), &info, DIB_RGB_COLORS, &mut dots, None, 0) {
            let old = SelectObject(dc, bitmap.into());
            if BitBlt(dc, 0, 0, w, h, Some(screen), left, top, SRCCOPY | CAPTUREBLT).is_ok() { // copy, see-through windows too
                let size = (w * h * 4) as usize;
                out.extend(left.to_le_bytes());
                out.extend(top.to_le_bytes());
                out.extend(b"BM"); // the BMP file header
                out.extend((54 + size as u32).to_le_bytes());
                out.extend([0u8; 4]);
                out.extend(54u32.to_le_bytes());
                out.extend(std::slice::from_raw_parts(&info.bmiHeader as *const _ as *const u8, 40));
                out.extend_from_slice(std::slice::from_raw_parts(dots as *const u8, size));
            }
            SelectObject(dc, old);
            let _ = DeleteObject(bitmap.into());
        }
        let _ = DeleteDC(dc);
        ReleaseDC(None, screen);
        out
    }
}

// The page fetches the screenshot.
#[tauri::command]
pub fn start_picture() -> tauri::ipc::Response {
    tauri::ipc::Response::new(SHOT.lock().unwrap().clone())
}
// The account's full name and picture (as a data address), as the sign-in screen knows them.
#[tauri::command]
pub fn start_user() -> (String, String) {
    use base64::Engine; // turns bytes into text
    use winreg::{enums::HKEY_LOCAL_MACHINE, RegKey}; // the registry
    let root = RegKey::predef(HKEY_LOCAL_MACHINE);
    let read = |key: &str, value: &str| root.open_subkey(key).and_then(|k| k.get_value::<String, _>(value)).unwrap_or_default(); // missing = empty
    let logon = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Authentication\LogonUI";
    let mut name = read(logon, "LastLoggedOnDisplayName");
    if name.is_empty() { name = std::env::var("USERNAME").unwrap_or_default(); }
    let sid = read(logon, "LastLoggedOnUserSID"); // the account's number
    let file = read(&format!(r"SOFTWARE\Microsoft\Windows\CurrentVersion\AccountPicture\Users\{sid}"), "Image96");
    let picture = std::fs::read(file).map(|bytes| format!("data:image/jpeg;base64,{}", base64::engine::general_purpose::STANDARD.encode(bytes))).unwrap_or_default();
    (name, picture)
}

static BUTTON: std::sync::Mutex<[i32; 4]> = std::sync::Mutex::new([0; 4]); // the taskbar's Start button: left, top, right, bottom
static SWALLOW: AtomicBool = AtomicBool::new(false); // the release of a click we took

// Ask Windows where the Start button is, again and again (it moves as apps open).
fn find_button() {
    use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED};
    use windows::Win32::System::Variant::VARIANT;
    use windows::Win32::UI::Accessibility::*; // the "screen reader" view of the screen
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let Ok(ui) = CoCreateInstance::<_, IUIAutomation>(&CUIAutomation, None, CLSCTX_INPROC_SERVER) else { return };
        let mut said = false;
        loop {
            let found = (|| -> windows::core::Result<[i32; 4]> {
                let bar = FindWindowW(windows::core::w!("Shell_TrayWnd"), windows::core::PCWSTR::null())?; // the taskbar
                let wanted = ui.CreatePropertyCondition(UIA_AutomationIdPropertyId, &VARIANT::from("StartButton"))?;
                let r = ui.ElementFromHandle(bar)?.FindFirst(TreeScope_Descendants, &wanted)?.CurrentBoundingRectangle()?;
                Ok([r.left, r.top, r.right, r.bottom])
            })();
            if !said { note(&format!("Start button: {found:?}")); said = true; }
            *BUTTON.lock().unwrap() = found.unwrap_or([0; 4]);
            std::thread::sleep(std::time::Duration::from_secs(1));
        }
    }
}

// Windows calls this for every mouse event: a left click on the Start button opens our menu instead.
unsafe extern "system" fn mouse(code: i32, what: WPARAM, data: LPARAM) -> LRESULT {
    let kind = what.0 as u32;
    if code >= 0 && kind == WM_LBUTTONDOWN && LOOK.load(Ordering::SeqCst) > 0 {
        let at = (*(data.0 as *const MSLLHOOKSTRUCT)).pt;
        let [left, top, right, bottom] = *BUTTON.lock().unwrap();
        let mut class = [0u16; 32]; // what is really under the cursor (a full-screen app may cover the taskbar)
        let length = GetClassNameW(GetAncestor(WindowFromPoint(at), GA_ROOT), &mut class).max(0) as usize;
        if at.x >= left && at.x < right && at.y >= top && at.y < bottom && String::from_utf16_lossy(&class[..length]) == "Shell_TrayWnd" {
            SWALLOW.store(true, Ordering::SeqCst);
            SendInput(&[key(0xE8, false), key(0xE8, true)], std::mem::size_of::<INPUT>() as i32); // lets our window take the front
            std::thread::spawn(toggle);
            return LRESULT(1);
        }
    }
    if code >= 0 && kind == WM_LBUTTONUP && SWALLOW.swap(false, Ordering::SeqCst) { return LRESULT(1); }
    CallNextHookEx(None, code, what, data)
}

// The sharp (256 pixel) icon of an app, so it is never blown up on screen.
#[tauri::command(async)]
pub fn start_icon(target: String) -> Option<String> {
    crate::icon::init_com(); // the icon lookup needs it on this thread
    crate::icon::icon_data_url_large(target.trim_start_matches(r"shell:AppsFolder\"))
}

// A one-time list of pins and folders left in a file (empty when there is none). The file is renamed once read.
#[tauri::command]
pub fn start_seed() -> String {
    let path = r"C:\Users\Public\islet-start-pins.json";
    let text = std::fs::read_to_string(path).unwrap_or_default();
    if !text.is_empty() { let _ = std::fs::rename(path, format!("{path}.done")); }
    text
}