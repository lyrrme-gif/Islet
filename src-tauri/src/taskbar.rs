// taskbar.rs: the ISLET TASKBAR. Its window (page: desktop.html#taskbar), the list of open apps, and what a click on one does.
use std::{collections::HashMap, sync::Mutex}; // a safe cache of app icons
use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindowBuilder}; // the app and how to build a window
use windows::core::{Interface, PCWSTR}; // ask an object for another of its faces
use windows::Win32::System::Com::{CoCreateInstance, IPersistFile, CLSCTX_INPROC_SERVER, STGM_READ}; // load a shortcut file
use windows::Win32::UI::Shell::{IShellLinkW, ShellLink}; // read a shortcut
use windows::core::w; // fixed Windows text
use windows::Win32::UI::Shell::{SHAppBarMessage, ABE_BOTTOM, ABM_GETSTATE, ABM_NEW, ABM_REMOVE, ABM_SETPOS, ABM_SETSTATE, ABS_AUTOHIDE, APPBARDATA}; // taskbar-like bars
use windows::Win32::UI::WindowsAndMessaging::{FindWindowW, SW_HIDE, SW_SHOWNA}; // find and show windows
use windows::Win32::Foundation::RECT; // a window's place
use windows::Win32::Graphics::Gdi::{CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, SelectObject, BITMAPINFO, BITMAPINFOHEADER, DIB_RGB_COLORS}; // a picture in memory
use windows::Win32::Storage::Xps::{PrintWindow, PRINT_WINDOW_FLAGS}; // ask a window to draw itself
use windows::Win32::UI::WindowsAndMessaging::GetWindowRect; // where a window is
use windows::core::{BOOL, PWSTR}; // Windows' yes/no and text
use windows::Win32::Foundation::{CloseHandle, HWND, LPARAM}; // handles and the extra value of a callback
use windows::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED}; // is a window secretly hidden?
use windows::Win32::System::Threading::{OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION}; // which program a window belongs to
use windows::Win32::UI::Input::KeyboardAndMouse::{keybd_event, KEYBD_EVENT_FLAGS, KEYEVENTF_KEYUP, VK_LWIN}; // press the Windows key
use windows::Win32::UI::WindowsAndMessaging::{EnumWindows, GetForegroundWindow, GetWindow, GetWindowLongPtrW, GetWindowTextW, GetWindowThreadProcessId, IsIconic, IsWindowVisible, SetForegroundWindow, SetWindowLongPtrW, ShowWindow, GWL_EXSTYLE, GW_OWNER, SW_MINIMIZE, SW_RESTORE, WS_EX_APPWINDOW, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW}; // look at and move windows

#[derive(serde::Serialize)]
pub struct OpenWindow { id: isize, title: String, path: String, icon: Option<String>, front: bool } // one button on the bar

// Show or remove the bar.
#[tauri::command]
pub async fn taskbar_show(app: AppHandle, on: bool, hide: bool) -> Result<(), String> {
    static ONE: Mutex<()> = Mutex::new(()); // one call at a time, or two quick calls each build a bar
    let _turn = ONE.lock().unwrap_or_else(|e| e.into_inner()); // held until this call ends
    if let Some(window) = app.get_webview_window("desk-taskbar") {
        if on && hide { take_place(&window); } else { give_back(Some(&window)); }
        if !on { window.destroy().map_err(|e| e.to_string())?; }
        return Ok(());
    }
    if !on { give_back(None); return Ok(()); } // also after a crash left it hidden
    let window = WebviewWindowBuilder::new(&app, "desk-taskbar", WebviewUrl::App("desktop.html#taskbar".into()))
        .title("Islet taskbar")
        .disable_drag_drop_handler() // or Windows swallows the dragging of icons inside the page
        .inner_size(400.0, 76.0) // the page widens it to fit its buttons
        .decorations(false)
        .transparent(true)
        .shadow(false)
        .resizable(false)
        .skip_taskbar(true)
        .focused(false)
        .always_on_top(true)
        .build()
        .map_err(|e| e.to_string())?;
    // A click on the bar must not take the focus: then "which app is in front?" stays true.
    if let Ok(hwnd) = window.hwnd() {
        unsafe {
            let hwnd = HWND(hwnd.0 as _);
            let style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
            SetWindowLongPtrW(hwnd, GWL_EXSTYLE, style | (WS_EX_NOACTIVATE.0 | WS_EX_TOOLWINDOW.0) as isize);
        }
    }
    Ok(())
}

// Windows calls this once for every top window; the real app windows are collected.
unsafe extern "system" fn collect(hwnd: HWND, list: LPARAM) -> BOOL {
    let list = &mut *(list.0 as *mut Vec<HWND>);
    let style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE) as u32;
    let mut cloaked = 0u32; // hidden by Windows (another virtual desktop, a sleeping Store app)
    let _ = DwmGetWindowAttribute(hwnd, DWMWA_CLOAKED, &mut cloaked as *mut _ as _, 4);
    let owned = GetWindow(hwnd, GW_OWNER).is_ok_and(|o| !o.is_invalid()); // a dialog of another window
    let wanted = style & WS_EX_APPWINDOW.0 != 0 || (!owned && style & WS_EX_TOOLWINDOW.0 == 0);
    if IsWindowVisible(hwnd).as_bool() && cloaked == 0 && wanted { list.push(hwnd); }
    true.into() // go on
}

// The program file behind a window ("" when Windows will not say).
unsafe fn program(hwnd: HWND) -> String {
    let mut pid = 0;
    GetWindowThreadProcessId(hwnd, Some(&mut pid));
    let Ok(process) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else { return String::new() };
    let mut text = [0u16; 520];
    let mut length = text.len() as u32;
    let ok = QueryFullProcessImageNameW(process, PROCESS_NAME_WIN32, PWSTR(text.as_mut_ptr()), &mut length).is_ok();
    let _ = CloseHandle(process);
    if ok { String::from_utf16_lossy(&text[..length as usize]) } else { String::new() }
}

// The open app windows, each with its program's icon.
#[tauri::command]
pub async fn taskbar_windows() -> Vec<OpenWindow> {
    static ICONS: Mutex<Option<HashMap<String, Option<String>>>> = Mutex::new(None); // an icon is looked up once
    crate::icon::init_com(); // the icon lookup needs it
    let mut handles: Vec<HWND> = Vec::new();
    unsafe { let _ = EnumWindows(Some(collect), LPARAM(&mut handles as *mut _ as isize)); }
    let front = unsafe { GetForegroundWindow() };
    let mut icons = ICONS.lock().unwrap_or_else(|e| e.into_inner());
    let icons = icons.get_or_insert_with(HashMap::new);
    handles.into_iter().filter_map(|hwnd| {
        let mut text = [0u16; 260];
        let length = unsafe { GetWindowTextW(hwnd, &mut text) };
        if length <= 0 { return None; } // no title: not something to switch to
        let mut owner = 0; // the program number behind this window
        unsafe { GetWindowThreadProcessId(hwnd, Some(&mut owner)); }
        if owner == std::process::id() && &text[..length as usize] != "Islet settings".encode_utf16().collect::<Vec<u16>>().as_slice() { return None; } // our own widgets and island are not apps
        let path = unsafe { program(hwnd) };
        let icon = icons.entry(path.clone()).or_insert_with(|| crate::icon::icon_data_url_large(&path)).clone();
        Some(OpenWindow { id: hwnd.0 as isize, title: String::from_utf16_lossy(&text[..length as usize]), path, icon, front: hwnd == front })
    }).collect()
}

// A click on an app: bring its window forward, or put it away if it is already in front.
#[tauri::command]
pub fn taskbar_activate(id: isize) {
    let hwnd = HWND(id as _);
    unsafe {
        if IsIconic(hwnd).as_bool() {
            let _ = ShowWindow(hwnd, SW_RESTORE);
            let _ = SetForegroundWindow(hwnd);
        } else if GetForegroundWindow() == hwnd {
            let _ = ShowWindow(hwnd, SW_MINIMIZE);
        } else {
            let _ = SetForegroundWindow(hwnd);
        }
    }
}

// The Start button, until Islet has its own menu: the same as pressing the Windows key.
#[tauri::command]
pub fn taskbar_start() {
    unsafe {
        keybd_event(VK_LWIN.0 as u8, 0, KEYBD_EVENT_FLAGS(0), 0);
        keybd_event(VK_LWIN.0 as u8, 0, KEYEVENTF_KEYUP, 0);
    }
}

// The Wi-Fi / sound / battery button: press Windows + A, which opens Windows' own quick settings panel.
#[tauri::command]
pub fn taskbar_quick() {
    unsafe {
        for (key, flag) in [(VK_LWIN.0 as u8, KEYBD_EVENT_FLAGS(0)), (b'A', KEYBD_EVENT_FLAGS(0)), (b'A', KEYEVENTF_KEYUP), (VK_LWIN.0 as u8, KEYEVENTF_KEYUP)] { keybd_event(key, 0, flag, 0); } // down, down, up, up
    }
}

// Open the little preview window above the bar (place and size in page units), or close it.
#[tauri::command]
pub async fn taskbar_peek(app: AppHandle, place: Option<(f64, f64, f64, f64)>) -> Result<(), String> {
    if let Some(window) = app.get_webview_window("desk-peek") { window.destroy().map_err(|e| e.to_string())?; }
    let Some((x, y, width, height)) = place else { return Ok(()) };
    let window = WebviewWindowBuilder::new(&app, "desk-peek", WebviewUrl::App("desktop.html#peek".into()))
        .title("Islet preview").position(x, y).inner_size(width, height)
        .decorations(false).transparent(true).shadow(false).resizable(false).skip_taskbar(true).focused(false).always_on_top(true)
        .build().map_err(|e| e.to_string())?;
    if let Ok(hwnd) = window.hwnd() {
        unsafe {
            let hwnd = HWND(hwnd.0 as _);
            SetWindowLongPtrW(hwnd, GWL_EXSTYLE, GetWindowLongPtrW(hwnd, GWL_EXSTYLE) | (WS_EX_NOACTIVATE.0 | WS_EX_TOOLWINDOW.0) as isize); // never takes the focus
        }
    }
    Ok(())
}

// A picture of one app window, as a BMP file (nothing for a minimized window: Windows does not draw it).
#[tauri::command]
pub async fn taskbar_thumb(id: isize) -> Result<tauri::ipc::Response, String> {
    let hwnd = HWND(id as _);
    unsafe {
        let mut area = RECT::default(); // the window's size
        GetWindowRect(hwnd, &mut area).map_err(|e| e.to_string())?;
        let (width, height) = (area.right - area.left, area.bottom - area.top);
        if IsIconic(hwnd).as_bool() || width <= 0 || height <= 0 { return Err("no picture".into()); }
        let info = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: 40, biWidth: width, biHeight: -height, biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() }; // 32 bit, top row first
        let dc = CreateCompatibleDC(None); // a drawing surface in memory
        let mut dots = std::ptr::null_mut(); // will point at the picture's dots
        let bitmap = match CreateDIBSection(Some(dc), &info, DIB_RGB_COLORS, &mut dots, None, 0) {
            Ok(bitmap) => bitmap,
            Err(e) => { let _ = DeleteDC(dc); return Err(e.to_string()); }
        };
        let old = SelectObject(dc, bitmap.into()); // draw into our picture
        let ok = PrintWindow(hwnd, dc, PRINT_WINDOW_FLAGS(2)).as_bool(); // 2 = the full content
        let size = (width * height * 4) as usize; // bytes of dots
        let mut out = Vec::with_capacity(54 + size); // header + dots
        out.extend(b"BM"); // the BMP file header
        out.extend((54 + size as u32).to_le_bytes());
        out.extend([0u8; 4]);
        out.extend(54u32.to_le_bytes());
        out.extend(std::slice::from_raw_parts(&info.bmiHeader as *const _ as *const u8, 40)); // the picture header
        out.extend_from_slice(std::slice::from_raw_parts(dots as *const u8, size));
        SelectObject(dc, old); // tidy up
        let _ = DeleteObject(bitmap.into());
        let _ = DeleteDC(dc);
        if ok { Ok(tauri::ipc::Response::new(out)) } else { Err("no picture".into()) }
    }
}
#[derive(serde::Serialize)]
pub struct Pin { name: String, open: String, path: String, icon: Option<String> } // open = what to start, path = its program

// The apps pinned to the Windows taskbar: the shortcuts Windows keeps in one folder (Store apps are not in it).
#[tauri::command]
pub async fn taskbar_pins() -> Vec<Pin> {
    crate::icon::init_com(); // shortcuts and icons need it
    let folder = std::env::var("APPDATA").unwrap_or_default() + r"\Microsoft\Internet Explorer\Quick Launch\User Pinned\TaskBar";
    let Ok(files) = std::fs::read_dir(folder) else { return Vec::new() };
    files.filter_map(|file| {
        let file = file.ok()?.path();
        if !file.extension()?.eq_ignore_ascii_case("lnk") { return None; }
        let name = file.file_stem()?.to_string_lossy().into_owned();
        let open = file.to_string_lossy().into_owned();
        let mut path = target(&open); // the program the shortcut starts
        if path.is_empty() && name == "File Explorer" { path = std::env::var("WINDIR").unwrap_or_default() + r"\explorer.exe"; } // its shortcut names a folder, not a program
        let icon = crate::icon::icon_data_url_large(if path.is_empty() { &open } else { &path });
        Some(Pin { name, open, path, icon })
    }).collect()
}

// The program a .lnk shortcut points at ("" when it has none).
fn target(link: &str) -> String {
    unsafe {
        let Ok(shortcut) = CoCreateInstance::<_, IShellLinkW>(&ShellLink, None, CLSCTX_INPROC_SERVER) else { return String::new() };
        let Ok(file) = shortcut.cast::<IPersistFile>() else { return String::new() };
        let wide: Vec<u16> = link.encode_utf16().chain([0]).collect(); // Windows text ends with a zero
        if file.Load(PCWSTR(wide.as_ptr()), STGM_READ).is_err() { return String::new(); }
        let mut text = [0u16; 520];
        if shortcut.GetPath(&mut text, std::ptr::null_mut(), 0).is_err() { return String::new(); }
        String::from_utf16_lossy(&text[..text.iter().position(|&c| c == 0).unwrap_or(0)])
    }
}
// Where we remember how the Windows taskbar was set before we hid it (the file exists only while we hide it).
fn marker() -> String { std::env::var("APPDATA").unwrap_or_default() + r"\Islet\taskbar-state" }

fn bar_data() -> APPBARDATA { APPBARDATA { cbSize: size_of::<APPBARDATA>() as u32, ..Default::default() } } // an empty question for Windows

// Hide the Windows taskbar (auto-hide frees its space, then its window is hidden) and reserve that space for our bar.
fn take_place(window: &tauri::WebviewWindow) {
    let Ok(tray) = (unsafe { FindWindowW(w!("Shell_TrayWnd"), PCWSTR::null()) }) else { return };
    let (Ok(hwnd), Ok(Some(screen)), Ok(scale)) = (window.hwnd(), window.primary_monitor(), window.scale_factor()) else { return };
    unsafe {
        let mut data = bar_data();
        data.hWnd = tray;
        let state = SHAppBarMessage(ABM_GETSTATE, &mut data);
        if !std::path::Path::new(&marker()).exists() && std::fs::write(marker(), state.to_string()).is_err() { return; } // no note, no hiding
        if state as u32 & ABS_AUTOHIDE == 0 {
            data.lParam = LPARAM((state as u32 | ABS_AUTOHIDE) as isize);
            SHAppBarMessage(ABM_SETSTATE, &mut data);
        }
        let _ = ShowWindow(tray, SW_HIDE);
        let mut own = bar_data();
        own.hWnd = HWND(hwnd.0 as _);
        own.uCallbackMessage = 0x8001; // messages we do not need
        if SHAppBarMessage(ABM_NEW, &mut own) != 0 { // 0 = already registered
            let (width, height) = (screen.size().width as i32, screen.size().height as i32);
            own.uEdge = ABE_BOTTOM;
            own.rc = RECT { left: 0, top: height - (76.0 * scale) as i32, right: width, bottom: height }; // the bar's strip
            SHAppBarMessage(ABM_SETPOS, &mut own);
        }
    }
}

// Put the Windows taskbar back as it was. Does nothing when we never hid it.
pub fn give_back(window: Option<&tauri::WebviewWindow>) {
    unsafe {
        if let Some(Ok(hwnd)) = window.map(|w| w.hwnd()) {
            let mut own = bar_data();
            own.hWnd = HWND(hwnd.0 as _);
            SHAppBarMessage(ABM_REMOVE, &mut own); // free our strip
        }
        let Ok(state) = std::fs::read_to_string(marker()) else { return };
        let Ok(tray) = FindWindowW(w!("Shell_TrayWnd"), PCWSTR::null()) else { return };
        let mut data = bar_data();
        data.hWnd = tray;
        data.lParam = LPARAM(state.trim().parse().unwrap_or(0));
        SHAppBarMessage(ABM_SETSTATE, &mut data);
        let _ = ShowWindow(tray, SW_SHOWNA);
        let _ = std::fs::remove_file(marker());
    }
}
// Right click on the Start button: Islet's settings (its tray icon is hidden together with the Windows taskbar).
#[tauri::command]
pub async fn taskbar_settings(app: AppHandle) { crate::open_settings(&app); }