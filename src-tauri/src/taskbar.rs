// taskbar.rs: the ISLET TASKBAR. Its window (page: desktop.html#taskbar), the list of open apps, and what a click on one does.
use std::{collections::HashMap, sync::Mutex}; // a safe cache of app icons
use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindowBuilder}; // the app and how to build a window
use windows::core::{Interface, PCWSTR}; // ask an object for another of its faces
use windows::Win32::System::Com::{CoCreateInstance, IPersistFile, CLSCTX_INPROC_SERVER, STGM_READ}; // load a shortcut file
use windows::Win32::UI::Shell::{IShellLinkW, ShellLink}; // read a shortcut
use std::os::windows::process::CommandExt; // start a program without a console
use windows::Win32::Foundation::WPARAM; // a message's first value
use windows::Win32::Graphics::Dwm::{DwmQueryThumbnailSourceSize, DwmRegisterThumbnail, DwmUnregisterThumbnail, DwmUpdateThumbnailProperties, DWM_THUMBNAIL_PROPERTIES, DWM_TNP_RECTDESTINATION, DWM_TNP_VISIBLE}; // live thumbnails
use windows::Win32::System::Threading::{WaitForSingleObject, INFINITE, PROCESS_SYNCHRONIZE}; // wait for a program to end
use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_CLOSE}; // close a window
use base64::{engine::general_purpose::STANDARD, Engine}; // a picture as text
use windows::core::w; // fixed Windows text
use windows::Win32::UI::Shell::{SHAppBarMessage, ABE_BOTTOM, ABM_GETSTATE, ABM_NEW, ABM_REMOVE, ABM_SETPOS, ABM_SETSTATE, ABS_AUTOHIDE, APPBARDATA}; // taskbar-like bars
use windows::Win32::UI::WindowsAndMessaging::{FindWindowW, SW_HIDE, SW_SHOWNA}; // find and show windows
use windows::Win32::Foundation::RECT; // a window's place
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

// The preview above the bar: one window kept ready (hidden), with Windows' own LIVE thumbnails on it, as its taskbar does.
#[tauri::command]
pub async fn taskbar_peek(app: AppHandle, place: Option<(f64, f64, f64, f64)>, ids: Vec<isize>) -> Result<(), String> {
    static SHOWN: Mutex<Vec<isize>> = Mutex::new(Vec::new()); // the thumbnails on screen now
    let mut shown = SHOWN.lock().unwrap_or_else(|e| e.into_inner());
    for thumb in shown.drain(..) { unsafe { let _ = DwmUnregisterThumbnail(thumb); } }
    let existing = app.get_webview_window("desk-peek");
    let Some((x, y, width, height)) = place else {
        if let Some(window) = existing { window.hide().map_err(|e| e.to_string())?; }
        return Ok(());
    };
    let window = match existing {
        Some(window) => window,
        None => WebviewWindowBuilder::new(&app, "desk-peek", WebviewUrl::App("desktop.html#peek".into()))
            .title("Islet preview").decorations(false).transparent(true).shadow(false).resizable(false).skip_taskbar(true).focused(false).visible(false).always_on_top(true)
            .build().map_err(|e| e.to_string())?,
    };
    let hwnd = HWND(window.hwnd().map_err(|e| e.to_string())?.0 as _);
    unsafe { SetWindowLongPtrW(hwnd, GWL_EXSTYLE, GetWindowLongPtrW(hwnd, GWL_EXSTYLE) | (WS_EX_NOACTIVATE.0 | WS_EX_TOOLWINDOW.0) as isize); } // never takes the focus
    window.set_position(tauri::LogicalPosition::new(x, y)).map_err(|e| e.to_string())?;
    window.set_size(tauri::LogicalSize::new(width, height)).map_err(|e| e.to_string())?;
    window.show().map_err(|e| e.to_string())?;
    let scale = window.scale_factor().map_err(|e| e.to_string())?;
    for (i, id) in ids.into_iter().enumerate() {
        unsafe {
            let Ok(thumb) = DwmRegisterThumbnail(hwnd, HWND(id as _)) else { continue };
            shown.push(thumb);
            let Ok(full) = DwmQueryThumbnailSourceSize(thumb) else { continue };
            // The box under the title of tile i (same numbers as widget.css), with the window's proportions kept.
            let (left, top, wide, high) = ((16.0 + i as f64 * 224.0) * scale, 36.0 * scale, 208.0 * scale, 120.0 * scale);
            let fit = (wide / full.cx.max(1) as f64).min(high / full.cy.max(1) as f64);
            let (w, h) = (full.cx as f64 * fit, full.cy as f64 * fit);
            let (l, t) = (left + (wide - w) / 2.0, top + (high - h) / 2.0);
            let look = DWM_THUMBNAIL_PROPERTIES { dwFlags: DWM_TNP_RECTDESTINATION | DWM_TNP_VISIBLE, rcDestination: RECT { left: l as i32, top: t as i32, right: (l + w) as i32, bottom: (t + h) as i32 }, fVisible: true.into(), ..Default::default() };
            let _ = DwmUpdateThumbnailProperties(thumb, &look);
        }
    }
    Ok(())
}

// The X on a preview: ask that window to close, as its own X would.
#[tauri::command]
pub fn taskbar_close(id: isize) {
    unsafe { let _ = PostMessageW(Some(HWND(id as _)), WM_CLOSE, WPARAM(0), LPARAM(0)); }
}

// A second, windowless Islet that only waits for the first one to end (crash and force close too), then gives the Windows taskbar back.
fn watch() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        let Ok(exe) = std::env::current_exe() else { return };
        // Through "cmd start": then it is not Islet's child and is not closed together with it.
        let _ = std::process::Command::new("cmd").args(["/C", "start", "", "/B"]).arg(exe).args(["--restore-taskbar", &std::process::id().to_string()]).creation_flags(0x0800_0000).spawn(); // no console window
    });
}

// What that second Islet does.
pub fn restore_after(pid: u32) {
    unsafe {
        if let Ok(process) = OpenProcess(PROCESS_SYNCHRONIZE, false, pid) {
            WaitForSingleObject(process, INFINITE); // sleeps until Islet ends
            let _ = CloseHandle(process);
        }
    }
    give_back(None);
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
    watch(); // the safety net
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
// Open Islet's own panel above the bar (place and size in page units), or close it.
#[tauri::command]
pub async fn taskbar_panel(app: AppHandle, place: Option<(f64, f64, f64, f64)>) -> Result<(), String> {
    if let Some(window) = app.get_webview_window("desk-panel") { window.destroy().map_err(|e| e.to_string())?; }
    let Some((x, y, width, height)) = place else { return Ok(()) };
    let window = WebviewWindowBuilder::new(&app, "desk-panel", WebviewUrl::App("desktop.html#panel".into()))
        .title("Islet panel").position(x, y).inner_size(width, height)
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

#[derive(serde::Serialize)]
pub struct TrayApp { name: String, path: String, icon: String } // one tray icon

// The tray icons of running programs. Windows 11 keeps each one's picture and tooltip in the registry.
#[tauri::command]
pub async fn taskbar_tray() -> Vec<TrayApp> {
    let running = std::process::Command::new("tasklist").args(["/fo", "csv", "/nh"]).creation_flags(0x0800_0000).output()
        .map(|o| String::from_utf8_lossy(&o.stdout).to_lowercase()).unwrap_or_default(); // every running program's name
    let Ok(all) = winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER).open_subkey(r"Control Panel\NotifyIconSettings") else { return Vec::new() };
    let mut list: Vec<TrayApp> = Vec::new();
    let mut seen = std::collections::HashSet::new(); // one per program
    for key in all.enum_keys().flatten() {
        let Ok(entry) = all.open_subkey(key) else { continue };
        let Ok(mut path) = entry.get_value::<String, _>("ExecutablePath") else { continue };
        let file = path.rsplit('\\').next().unwrap_or("").to_lowercase();
        if file == "islet.exe" || !running.contains(&format!("\"{file}\"")) || !seen.insert(file.clone()) { continue; }
        let Ok(picture) = entry.get_raw_value("IconSnapshot") else { continue };
        // Windows writes some folders as codes.
        for (code, variable, rest) in [("{6D809377-6AF0-444B-8957-A3773F02200E}", "ProgramW6432", ""), ("{7C5A40EF-A0FB-4BFC-874A-C0F2E0B9FA8E}", "ProgramFiles(x86)", ""), ("{1AC14E77-02E7-4E5D-B744-2EB1AE5198B7}", "WINDIR", r"\System32"), ("{F38BF404-1D43-42F2-9305-67DE0B28FC23}", "WINDIR", "")] {
            path = path.replace(code, &(std::env::var(variable).unwrap_or_default() + rest));
        }
        let tip: String = entry.get_value("InitialTooltip").unwrap_or_default();
        let name = if tip.is_empty() { file.trim_end_matches(".exe").to_string() } else { tip };
        list.push(TrayApp { name, path, icon: format!("data:image/png;base64,{}", STANDARD.encode(&picture.bytes)) });
    }
    list
}
// Right click on a tray icon: show the program in its folder, or end it (every copy, as Task Manager's "End task" does).
#[tauri::command]
pub async fn taskbar_tray_do(path: String, end: bool) -> Result<(), String> {
    let file = path.rsplit('\\').next().unwrap_or("").to_string();
    let done = if end { std::process::Command::new("taskkill").args(["/F", "/IM", &file]).creation_flags(0x0800_0000).spawn() }
        else { std::process::Command::new("explorer").raw_arg(format!("/select,\"{path}\"")).spawn() };
    done.map(|_| ()).map_err(|e| e.to_string())
}