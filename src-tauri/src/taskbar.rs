// taskbar.rs: the ISLET TASKBAR. Its window (page: desktop.html#taskbar), the list of open apps, and what a click on one does.
use std::{collections::HashMap, sync::Mutex}; // a safe cache of app icons
use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindowBuilder}; // the app and how to build a window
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
pub async fn taskbar_show(app: AppHandle, on: bool) -> Result<(), String> {
    static ONE: Mutex<()> = Mutex::new(()); // one call at a time, or two quick calls each build a bar
    let _turn = ONE.lock().unwrap_or_else(|e| e.into_inner()); // held until this call ends
    if let Some(window) = app.get_webview_window("desk-taskbar") {
        if !on { window.destroy().map_err(|e| e.to_string())?; }
        return Ok(());
    }
    if !on { return Ok(()); }
    let window = WebviewWindowBuilder::new(&app, "desk-taskbar", WebviewUrl::App("desktop.html#taskbar".into()))
        .title("Islet taskbar")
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
