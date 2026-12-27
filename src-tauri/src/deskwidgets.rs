// deskwidgets.rs: the DESKTOP WIDGETS. Each one is its own small see-through window that stays at the bottom, on the wallpaper (page: desktop.html#<kind>).
use tauri::{menu::CheckMenuItem, AppHandle, Emitter, Manager, WebviewUrl, WebviewWindowBuilder}; // the app, its tray tick, messages, and how to build a window
use windows::core::{w, PCWSTR}; // wide text for Windows
use windows::Win32::Foundation::{HWND, RECT}; // a window's number and place
use windows::Win32::Graphics::Gdi::{CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, SelectObject, BITMAPINFO, BITMAPINFOHEADER, DIB_RGB_COLORS}; // a picture in memory
use windows::Win32::Storage::Xps::{PrintWindow, PRINT_WINDOW_FLAGS}; // ask a window to draw itself
use windows::Win32::UI::WindowsAndMessaging::{FindWindowW, GetWindowRect, IsWindow, SetWindowLongPtrW, GWLP_HWNDPARENT}; // find the desktop, check a window, set the owner
use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LBUTTON, VK_RBUTTON}; // is the mouse button down?
use windows::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_SWAPBUTTON}; // are the buttons swapped?
use windows::Win32::UI::WindowsAndMessaging::{SetWindowPos, HWND_BOTTOM, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE}; // change only the front-to-back order

// Show or remove one widget. "async": windows must not be built inside a plain command.
#[tauri::command]
pub async fn desktop_widget(app: AppHandle, kind: String, on: bool) -> Result<(), String> {
    // The snapping lines' sheet covers the whole main screen; every click passes through it.
    if kind == "guides" {
        return guides(&app, on);
    }
    // Size and first place (from the right edge of the main screen) of each kind.
    let (width, height, top, right) = match kind.as_str() {
        "music" => (360.0, 230.0, 400.0, 30.0),
        "day" => (660.0, 240.0, 80.0, 500.0),
        "prayer" => (420.0, 180.0, 160.0, 30.0),
        "visualizer" => (660.0, 200.0, 620.0, 500.0),
        "done" => (120.0, 48.0, 60.0, 0.0),
        "gallery" => (760.0, 640.0, 120.0, 380.0), // starts below the Done button
        _ => return Err("unknown widget".into()),
    };
    let label = format!("desk-{kind}"); // the window's name
    // Already there: close it when switched off, else leave it.
    if let Some(window) = app.get_webview_window(&label) {
        // An Explorer restart destroys the windows the desktop owns: drop the leftover, the next call builds a new one.
        let gone = window.hwnd().is_ok_and(|h| unsafe { !IsWindow(Some(HWND(h.0 as _))).as_bool() });
        if !on || gone {
            window.destroy().map_err(|e| e.to_string())?;
        }
        if on && kind == "gallery" {
            window.set_focus().map_err(|e| e.to_string())?; // already open: bring it forward
        }
        return Ok(());
    }
    if !on {
        return Ok(());
    }
    // The screen's width in page pixels, to start near the right edge.
    let screen = app.primary_monitor().map_err(|e| e.to_string())?.ok_or("no screen")?;
    let across = screen.size().width as f64 / screen.scale_factor(); // the screen in page pixels
    let left = if kind == "done" { (across - width) / 2.0 } else { across - width - right }; // Done sits in the middle
    let window = WebviewWindowBuilder::new(&app, &label, WebviewUrl::App(format!("desktop.html#{kind}").into()))
        .title("Islet widget")
        .inner_size(width, height)
        .position(left.max(0.0), top)
        .decorations(false) // no title bar
        .transparent(true) // only the card is seen
        .shadow(false)
        .resizable(false)
        .skip_taskbar(true)
        .focused(kind == "gallery")
        .always_on_bottom(kind != "gallery" && kind != "done") // widgets go under every app
        .always_on_top(kind == "done") // Done is always reachable
        .build()
        .map_err(|e| e.to_string())?;
    // While the gallery is open the widgets are in edit mode.
    if kind == "gallery" {
        edit_while_open(&app, &window);
    }
    // Owned by the desktop: "Show desktop" (Win + D) then leaves it where it is.
    if let (Ok(hwnd), false) = (window.hwnd(), kind == "gallery" || kind == "done") {
        unsafe {
            if let Ok(desktop) = FindWindowW(w!("Progman"), PCWSTR::null()) {
                SetWindowLongPtrW(HWND(hwnd.0 as _), GWLP_HWNDPARENT, desktop.0 as isize);
            }
        }
    }
    Ok(())
}

// Open or close the see-through sheet for the snapping lines (only while the widgets are being edited).
fn guides(app: &AppHandle, on: bool) -> Result<(), String> {
    if let Some(window) = app.get_webview_window("desk-guides") {
        if !on {
            window.destroy().map_err(|e| e.to_string())?;
        }
        return Ok(());
    }
    if !on {
        return Ok(());
    }
    let screen = app.primary_monitor().map_err(|e| e.to_string())?.ok_or("no screen")?;
    let size = screen.size().to_logical::<f64>(screen.scale_factor()); // the screen in page pixels
    let window = WebviewWindowBuilder::new(app, "desk-guides", WebviewUrl::App("desktop.html#guides".into()))
        .title("Islet guides")
        .inner_size(size.width, size.height)
        .position(0.0, 0.0)
        .decorations(false)
        .transparent(true)
        .shadow(false)
        .resizable(false)
        .skip_taskbar(true)
        .focused(false)
        .always_on_top(true) // the lines are drawn over the widgets
        .build()
        .map_err(|e| e.to_string())?;
    window.set_ignore_cursor_events(true).map_err(|e| e.to_string()) // clicks go through it
}

// The other widgets on screen, for snapping: kind, left, top, width, height (screen dots).
#[tauri::command]
pub fn desk_others(app: AppHandle, window: tauri::WebviewWindow) -> Vec<(String, i32, i32, u32, u32)> {
    app.webview_windows()
        .iter()
        .filter_map(|(label, other)| {
            let kind = label.strip_prefix("desk-")?; // widgets only
            if label == window.label() || matches!(kind, "gallery" | "done" | "guides" | "taskbar" | "peek" | "panel") {
                return None;
            }
            let (at, size) = (other.outer_position().ok()?, other.outer_size().ok()?);
            Some((kind.to_string(), at.x, at.y, size.width, size.height))
        })
        .collect()
}

// Turn edit mode on for as long as this gallery window lives. If it was already on, leave it on afterwards.
fn edit_while_open(app: &AppHandle, gallery: &tauri::WebviewWindow) {
    let tick = app.state::<CheckMenuItem<tauri::Wry>>().inner().clone(); // the tray line "Edit desktop widgets"
    if tick.is_checked().unwrap_or(false) {
        return; // the user had edit mode on: closing the gallery must not end it
    }
    let _ = tick.set_checked(true); // the tray shows the same state
    let _ = app.emit("desk-edit", true); // the island page unlocks the widgets and shows Done
    let app = app.clone(); // kept for later
    gallery.on_window_event(move |event| {
        // Gone by any road (the X, Alt+F4): lock the widgets again.
        if let tauri::WindowEvent::Destroyed = event {
            let _ = tick.set_checked(false);
            let _ = app.emit("desk-edit", false);
        }
    });
}

// A widget is being held: the gallery turns invisible until the mouse button is let go.
// Rust watches the button, because a page hears nothing of it during Windows' own window drag.
#[tauri::command]
pub async fn desk_hold(app: AppHandle) {
    if app.get_webview_window("desk-gallery").is_none() {
        return; // no menu to hide
    }
    let _ = app.emit_to("desk-gallery", "desk-held", true); // fade out
    let _ = tauri::async_runtime::spawn_blocking(|| {
        // The main button is the right one when the user swapped the mouse buttons.
        let button = if unsafe { GetSystemMetrics(SM_SWAPBUTTON) } != 0 { VK_RBUTTON } else { VK_LBUTTON };
        while unsafe { GetAsyncKeyState(button.0 as i32) } < 0 {
            std::thread::sleep(std::time::Duration::from_millis(30)); // still held: look again soon
        }
    })
    .await;
    let _ = app.emit_to("desk-gallery", "desk-held", false); // let go: show it again
}

// Send the calling widget to the very back, so the taskbar and every app are drawn over it.
#[tauri::command]
pub fn desk_sink(window: tauri::WebviewWindow) {
    if let Ok(hwnd) = window.hwnd() { // this widget's window number
        // Same place, same size, no focus: only the order changes.
        let _ = unsafe { SetWindowPos(HWND(hwnd.0 as _), Some(HWND_BOTTOM), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE) };
    }
}

// What the desktop looks like right now, as a short text: "live <video>" while a live wallpaper moves, else the time Windows last wrote the wallpaper picture.
#[tauri::command]
pub fn desk_wall(app: AppHandle) -> String {
    if let Some(video) = crate::wallpaper::moving(&app) {
        return format!("live {video}"); // another video is another text
    }
    // Windows keeps a copy of the current wallpaper here and rewrites it on every change.
    let copy = std::path::PathBuf::from(std::env::var_os("APPDATA").unwrap_or_default()).join(r"Microsoft\Windows\Themes\TranscodedWallpaper");
    std::fs::metadata(copy).and_then(|m| m.modified()).map(|t| format!("{t:?}")).unwrap_or_default()
}

// One picture of the desktop (wallpaper and icons, never the apps) for the glass: 8 bytes of top-left corner, then a BMP.
// Only the part around the asking widget is sent, so taking many pictures stays light.
#[tauri::command]
pub async fn desk_picture(window: tauri::WebviewWindow) -> Result<tauri::ipc::Response, String> {
    unsafe {
        let desktop = FindWindowW(w!("Progman"), PCWSTR::null()).map_err(|e| e.to_string())?; // the desktop window
        let mut area = RECT::default(); // where it is and how big
        GetWindowRect(desktop, &mut area).map_err(|e| e.to_string())?;
        let (width, height) = (area.right - area.left, area.bottom - area.top);
        let info = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: 40, biWidth: width, biHeight: -height, biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() }; // 32 bit, top row first
        let dc = CreateCompatibleDC(None); // a drawing surface in memory
        let mut dots = std::ptr::null_mut(); // will point at the picture's dots
        let bitmap = match CreateDIBSection(Some(dc), &info, DIB_RGB_COLORS, &mut dots, None, 0) {
            Ok(bitmap) => bitmap,
            Err(e) => { let _ = DeleteDC(dc); return Err(e.to_string()); }
        };
        let old = SelectObject(dc, bitmap.into()); // draw into our picture
        let ok = PrintWindow(desktop, dc, PRINT_WINDOW_FLAGS(2)).as_bool(); // 2 = the full content
        // The widget's own place, with room around it for a drag that is still going.
        let mut own = RECT::default();
        if let Ok(hwnd) = window.hwnd() {
            let _ = GetWindowRect(HWND(hwnd.0 as _), &mut own);
        }
        let room = 200; // screen dots on every side
        let left = (own.left - room - area.left).clamp(0, width - 1);
        let right = (own.right + room - area.left).clamp(left + 1, width);
        let top = (own.top - room - area.top).clamp(0, height - 1);
        let bottom = (own.bottom + room - area.top).clamp(top + 1, height);
        let mut part = info.bmiHeader; // the header of the cut-out picture
        part.biWidth = right - left;
        part.biHeight = top - bottom; // negative: top row first
        let size = ((right - left) * (bottom - top) * 4) as usize; // bytes of dots
        let mut out = Vec::with_capacity(62 + size); // corner + header + dots
        out.extend((area.left + left).to_le_bytes());
        out.extend((area.top + top).to_le_bytes());
        out.extend(b"BM"); // the BMP file header
        out.extend((54 + size as u32).to_le_bytes());
        out.extend([0u8; 4]);
        out.extend(54u32.to_le_bytes());
        out.extend(std::slice::from_raw_parts(&part as *const _ as *const u8, 40)); // the picture header
        let all = std::slice::from_raw_parts(dots as *const u8, (width * height * 4) as usize); // the whole desktop
        for row in top..bottom {
            out.extend_from_slice(&all[((row * width + left) * 4) as usize..((row * width + right) * 4) as usize]); // one row of the cut-out
        }
        SelectObject(dc, old); // tidy up
        let _ = DeleteObject(bitmap.into());
        let _ = DeleteDC(dc);
        if ok { Ok(tauri::ipc::Response::new(out)) } else { Err("the desktop gave no picture".into()) }
    }
}

// Is the widget hidden behind a maximised window on its own screen? Then nobody sees it and it may rest.
#[tauri::command]
pub fn desk_covered(window: tauri::WebviewWindow) -> bool {
    use windows::Win32::Graphics::Gdi::{MonitorFromWindow, MONITOR_DEFAULTTONEAREST}; // which screen a window is on
    use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, IsZoomed}; // the front window, and "is it maximised?"
    let Ok(own) = window.hwnd() else { return false }; // no window number: say it is visible
    unsafe {
        let front = GetForegroundWindow(); // the window you are using
        IsZoomed(front).as_bool() && MonitorFromWindow(front, MONITOR_DEFAULTTONEAREST) == MonitorFromWindow(HWND(own.0 as _), MONITOR_DEFAULTTONEAREST) // maximised, on our screen
    }
}

// The Done button: untick the tray line and tell the pages that editing is over.
#[tauri::command]
pub fn desk_edit_done(app: AppHandle, tick: tauri::State<tauri::menu::CheckMenuItem<tauri::Wry>>) {
    let _ = tick.set_checked(false); // the tray menu shows the same state
    let _ = tauri::Emitter::emit(&app, "desk-edit", false); // the island page closes this button and locks the widgets
}