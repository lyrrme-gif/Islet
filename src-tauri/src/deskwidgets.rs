// deskwidgets.rs: the DESKTOP WIDGETS. Each one is its own small see-through window that stays at the bottom, on the wallpaper (page: desktop.html#<kind>).
use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindowBuilder}; // the app, and how to build a window
use windows::core::{w, PCWSTR}; // wide text for Windows
use windows::Win32::Foundation::HWND; // a window's number
use windows::Win32::UI::WindowsAndMessaging::{FindWindowW, IsWindow, SetWindowLongPtrW, GWLP_HWNDPARENT}; // find the desktop, check a window, set the owner

// Show or remove one widget. "async": windows must not be built inside a plain command.
#[tauri::command]
pub async fn desktop_widget(app: AppHandle, kind: String, on: bool) -> Result<(), String> {
    // Size and first place (from the right edge of the main screen) of each kind.
    let (width, height, top) = match kind.as_str() {
        "clock" => (240.0, 290.0, 90.0),
        "music" => (360.0, 140.0, 400.0),
        "system" => (240.0, 160.0, 560.0),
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
        return Ok(());
    }
    if !on {
        return Ok(());
    }
    // The screen's width in page pixels, to start near the right edge.
    let screen = app.primary_monitor().map_err(|e| e.to_string())?.ok_or("no screen")?;
    let left = screen.size().width as f64 / screen.scale_factor() - width - 30.0;
    let window = WebviewWindowBuilder::new(&app, &label, WebviewUrl::App(format!("desktop.html#{kind}").into()))
        .title("Islet widget")
        .inner_size(width, height)
        .position(left.max(0.0), top)
        .decorations(false) // no title bar
        .transparent(true) // only the card is seen
        .shadow(false)
        .resizable(false)
        .skip_taskbar(true)
        .focused(false)
        .always_on_bottom(true) // under every app
        .build()
        .map_err(|e| e.to_string())?;
    // Owned by the desktop: "Show desktop" (Win + D) then leaves it where it is.
    if let Ok(hwnd) = window.hwnd() {
        unsafe {
            if let Ok(desktop) = FindWindowW(w!("Progman"), PCWSTR::null()) {
                SetWindowLongPtrW(HWND(hwnd.0 as _), GWLP_HWNDPARENT, desktop.0 as isize);
            }
        }
    }
    Ok(())
}
