// picker.rs: helps the settings window CHOOSE things, so the user never types a path: the list of installed apps, and the Windows window that picks a file or a folder.

// Path = a file location.
use std::path::Path;
// The Windows pieces: the "who owns this window" handle, COM (needed for the pick window) and the pick window itself.
use windows::Win32::Foundation::HWND;
use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, IPersistFile, CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, STGM_READ};
use windows::Win32::UI::Shell::{FileOpenDialog, IFileOpenDialog, IShellLinkW, ShellLink, FOS_FORCEFILESYSTEM, FOS_PICKFOLDERS, SIGDN_FILESYSPATH};
// "cast" asks a Windows object for another of its faces; HSTRING / PCWSTR = text the way Windows wants it.
use windows::core::{Interface, HSTRING, PCWSTR};

// Read where a shortcut leads: (the file it opens, the extra words it passes to it). None = it could not be read.
fn read_link(path: &Path) -> Option<(String, String)> {
    // These are direct Windows calls, so "unsafe".
    unsafe {
        // An empty shortcut object, then its "load from a file" face.
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).ok()?;
        let file: IPersistFile = link.cast().ok()?;
        // Load this shortcut, only to read it.
        file.Load(PCWSTR(HSTRING::from(path).as_ptr()), STGM_READ).ok()?;
        // Room for the two answers.
        let mut target = [0u16; 1024];
        let mut words = [0u16; 2048];
        // Ask for both.
        link.GetPath(&mut target, std::ptr::null_mut(), 0).ok()?;
        link.GetArguments(&mut words).ok()?;
        // Windows ends its text with a zero: cut there.
        let text = |buffer: &[u16]| String::from_utf16_lossy(&buffer[..buffer.iter().position(|&c| c == 0).unwrap_or(buffer.len())]);
        Some((text(&target), text(&words)))
    }
}

// Is this a real app, not a document, a web link, a folder or a script? "target" = the file the shortcut opens, "words" = what it passes to it.
fn is_app(target: &str, words: &str) -> bool {
    // Some Windows and Store apps have no file path (File Explorer, Run): keep them.
    if target.is_empty() {
        return true;
    }
    // Compare without caring about capital letters.
    let (target, words) = (target.to_lowercase(), words.to_lowercase());
    // Only programs: this drops text files, PDFs, web pages, help files and folders.
    let Some(program) = target.strip_suffix(".exe") else { return false };
    // The program's own name, without its folders.
    match program.rsplit('\\').next().unwrap_or(program) {
        // Python running a script or showing its documentation.
        "python" | "pythonw" => !(words.contains(".py") || words.contains("pydoc")),
        // A command window that runs a set-up script, File Explorer opening a folder, or the installer.
        "cmd" | "powershell" | "explorer" | "msiexec" => words.is_empty(),
        // Every other program is an app.
        _ => true,
    }
}

// Look through one Start menu folder (and the folders inside it) and collect every app shortcut as (name, path).
fn collect(folder: &Path, apps: &mut Vec<(String, String)>) {
    // A folder that cannot be read is skipped.
    let Ok(entries) = std::fs::read_dir(folder) else { return };
    // Every file and folder in it ("flatten" drops the unreadable ones).
    for entry in entries.flatten() {
        // Where it is.
        let path = entry.path();
        // A folder: look inside it too.
        if path.is_dir() {
            collect(&path, apps);
        // A shortcut (.lnk): that is an app of the Start menu.
        } else if path.extension().is_some_and(|e| e.eq_ignore_ascii_case("lnk")) {
            // Its name is the file name without the ending.
            let name = path.file_stem().unwrap_or_default().to_string_lossy().into_owned();
            // Uninstallers are not apps anyone wants a button for.
            // A shortcut that cannot be read is kept, so no app goes missing by mistake.
            if !name.to_lowercase().contains("uninstall") && read_link(&path).map_or(true, |(target, words)| is_app(&target, &words)) {
                apps.push((name, path.to_string_lossy().into_owned()));
            }
        }
    }
}

// The installed apps (the Start menu shortcuts), sorted by name, as (name, path). Plain function: the page's command below and the engine's open_app tool both use it.
pub fn installed_apps() -> Vec<(String, String)> {
    // Reading shortcuts needs COM on this thread; remember whether starting it worked, to close it again.
    let com = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
    // The answer.
    let mut apps = Vec::new();
    // The Start menu has two places: for everybody (ProgramData) and for this user (APPDATA).
    for variable in ["ProgramData", "APPDATA"] {
        if let Some(base) = std::env::var_os(variable) {
            collect(&Path::new(&base).join(r"Microsoft\Windows\Start Menu\Programs"), &mut apps);
        }
    }
    // Sort by name, ignoring capital letters.
    apps.sort_by_key(|(name, _)| name.to_lowercase());
    // The same name in both places is shown once.
apps.dedup_by_key(|(name, _)| name.to_lowercase());
    // Close COM if we were the ones to start it.
    if com.is_ok() {
        unsafe { CoUninitialize() };
    }
    apps
}

// Checks for the filter above ("cargo test picker").
#[cfg(test)]
mod tests {
    use super::{installed_apps, is_app};

    #[test]
    fn keeps_apps_and_drops_the_rest() {
        // Real apps.
        assert!(is_app(r"C:\x\brave.exe", "--source-shortcut-location=start-menu"));
        assert!(is_app(r"C:\Windows\System32\cmd.exe", ""));
        assert!(is_app("", ""));
        // Not apps.
        assert!(!is_app(r"C:\x\Rar.txt", ""));
        assert!(!is_app(r"C:\Python314\python.exe", "-m pydoc -b"));
        assert!(!is_app(r"C:\Python312\pythonw.exe", r#""C:\Python312\Lib\idlelib\idle.pyw""#));
        assert!(!is_app(r"C:\Windows\System32\cmd.exe", r#"/k "vcvars64.bat""#));
    }

    // Prints what this PC's list holds ("cargo test picker -- --ignored --nocapture").
    #[test]
    #[ignore]
    fn show_list() {
        for (name, _) in installed_apps() {
            println!("{name}");
        }
    }
}

// The installed apps for the page. "async" = it does not freeze the window while it reads.
#[tauri::command]
pub async fn list_apps() -> Vec<(String, String)> {
    installed_apps()
}

// Show the Windows pick window and wait for the answer. "owner" = the window it belongs to (0 = none). None = closed without choosing.
fn show_dialog(folder: bool, owner: isize) -> windows::core::Result<Option<String>> {
    // These are direct Windows calls, so "unsafe".
    unsafe {
        // Make the standard "Open" window.
        let dialog: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)?;
        // Only real files and folders (things with a path); for a folder, switch it to folder mode.
        let mut options = dialog.GetOptions()? | FOS_FORCEFILESYSTEM;
        if folder {
            options |= FOS_PICKFOLDERS;
        }
        dialog.SetOptions(options)?;
        // Show it on top of its owner. An error here means the user pressed Cancel.
        if dialog.Show(Some(HWND(owner as *mut _))).is_err() {
            return Ok(None);
        }
        // The chosen thing, as a full path.
        let text = dialog.GetResult()?.GetDisplayName(SIGDN_FILESYSPATH)?;
        let path = text.to_string().ok();
        // Windows made that text for us: give its memory back.
        CoTaskMemFree(Some(text.0 as *const _));
        Ok(path)
    }
}

// Let the user choose a folder (kind "folder") or a program / file (any other kind).
#[tauri::command]
pub async fn pick_path(window: tauri::WebviewWindow, kind: String) -> Result<Option<String>, String> {
    // The settings window becomes the owner, so the pick window opens in front of it.
    let owner = window.hwnd().map(|h| h.0 as isize).unwrap_or(0);
    // The pick window blocks until it is closed, so it gets a thread of its own.
    tauri::async_runtime::spawn_blocking(move || {
        // Start COM on this thread; remember whether that worked, to close it again.
        let com = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
        let result = show_dialog(kind == "folder", owner).map_err(|e| e.to_string());
        if com.is_ok() {
            unsafe { CoUninitialize() };
        }
        result
    })
    .await
    .map_err(|e| e.to_string())?
}
