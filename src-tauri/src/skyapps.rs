// Starting the installed apps Opensky knows by name, ported from app/windows-apps.js (MIT).
// No PATH search: only fixed places or one exact Store app can be started, with no extra words.
// Not used by the engine yet.

use std::path::{Path, PathBuf}; // file places
use windows::core::{HSTRING, PCWSTR}; // Windows text
use windows::Win32::Foundation::ERROR_INSUFFICIENT_BUFFER; // "your box is too small": it is installed
use windows::Win32::Storage::Packaging::Appx::GetPackagesByPackageFamily; // is a Store app installed?

enum Place {
    // program files folders, and sometimes one place in the person's own folder
    Files(&'static [&'static str], Option<&'static str>),
    Store(&'static str), // a Store app's exact id
}

const CHROME: &str = r"Google\Chrome\Application\chrome.exe"; // used in both folders

// The label to show and where the app is.
fn app(name: &str) -> Option<(&'static str, Place)> {
    use Place::{Files, Store};
    Some(match name {
        "chrome" => ("Google Chrome", Files(&[CHROME], Some(CHROME))),
        "edge" => ("Microsoft Edge", Files(&[r"Microsoft\Edge\Application\msedge.exe"], None)),
        "word" => ("Word", Files(&[r"Microsoft Office\root\Office16\WINWORD.EXE", r"Microsoft Office\Office16\WINWORD.EXE"], None)),
        "excel" => ("Excel", Files(&[r"Microsoft Office\root\Office16\EXCEL.EXE", r"Microsoft Office\Office16\EXCEL.EXE"], None)),
        "vscode" => ("VS Code", Files(&[r"Microsoft VS Code\Code.exe"], Some(r"Programs\Microsoft VS Code\Code.exe"))),
        "whatsapp" => ("WhatsApp", Store("5319275A.WhatsAppDesktop_cv1g1gvanyjgm!App")),
        "teams" => ("Teams", Store("MSTeams_8wekyb3d8bbwe!MSTeams")),
        _ => return None,
    })
}

// A real file, not one redirected somewhere else.
fn is_file(file: &Path) -> bool {
    let Ok(real) = std::fs::canonicalize(file) else { return false }; // where it truly is
    let real = real.to_string_lossy().trim_start_matches(r"\\?\").to_lowercase(); // without Windows' long-path mark
    real == file.to_string_lossy().to_lowercase() && file.is_file()
}

// Is this Store app installed for this person? Asks only for how many there are.
fn registered(family: &str) -> bool {
    let family = HSTRING::from(family); // as Windows text
    let (mut count, mut length) = (0u32, 0u32); // the answers
    // SAFETY: a size question only: no name buffers are given.
    let result = unsafe { GetPackagesByPackageFamily(PCWSTR(family.as_ptr()), &mut count, None, &mut length, None) };
    result == ERROR_INSUFFICIENT_BUFFER && count > 0
}

// A folder we accept: starts at a drive letter and never steps upwards.
fn safe_root(root: &str) -> bool {
    let b = root.as_bytes(); // the first three characters
    b.len() >= 3 && b[0].is_ascii_alphabetic() && b[1] == b':' && (b[2] == b'\\' || b[2] == b'/') && !root.split(['\\', '/']).any(|part| part == "..")
}

// What to start: the program file and the one word it gets.
fn find(name: &str, env: impl Fn(&str) -> Option<String>, exists: impl Fn(&Path) -> bool, installed: impl Fn(&str) -> bool) -> Result<(PathBuf, Option<String>, &'static str), String> {
    let (label, place) = app(name).ok_or("Unsupported app")?;
    let mut candidates: Vec<PathBuf> = Vec::new(); // places to try, in order
    let mut add = |variable: &str, relative: &str| {
        if let Some(root) = env(variable).filter(|r| safe_root(r)) {
            candidates.push(Path::new(&root).join(relative));
        }
    };
    let argument = match place {
        Place::Store(id) => {
            if installed(id.split('!').next().unwrap_or(id)) {
                add("SystemRoot", "explorer.exe"); // Store apps start through Explorer
            }
            Some(format!(r"shell:AppsFolder\{id}"))
        }
        Place::Files(paths, user) => {
            for variable in ["ProgramFiles", "ProgramW6432", "ProgramFiles(x86)"] {
                for relative in paths {
                    add(variable, relative);
                }
            }
            if let Some(user) = user {
                add("LOCALAPPDATA", user);
            }
            None
        }
    };
    let file = candidates.into_iter().find(|f| exists(f)).ok_or_else(|| format!("{label} was not found in a standard Windows installation."))?;
    Ok((file, argument, label))
}

/// Start the app. Gives the program's file name, or nothing for a Store app (Explorer
/// starts it, and Explorer is not the app that should get the typing).
pub fn open_windows_app(name: &str) -> Result<Option<String>, String> {
    let (file, argument, label) = find(name, |v| std::env::var(v).ok(), is_file, registered)?;
    let mut command = std::process::Command::new(&file); // no shell, so nothing is read as a command
    command.args(&argument);
    // The error could hold the person's full folder path, so it is not passed on.
    command.spawn().map_err(|_| format!("Could not open {label}."))?;
    Ok(if argument.is_some() { None } else { file.file_name().map(|n| n.to_string_lossy().into_owned()) })
}

#[cfg(test)]
mod tests {
    use super::*; // the code above

    fn env(name: &str) -> Option<String> {
        match name {
            "ProgramFiles" => Some(r"C:\Program Files".into()),
            "LOCALAPPDATA" => Some(r"D:\Profile".into()),
            "SystemRoot" => Some(r"C:\Windows".into()),
            _ => None,
        }
    }

    #[test]
    fn only_known_names_and_places() {
        for text in ["word /m", "excel.exe", r"C:\Apps\Code.exe", r"shell:AppsFolder\other!App", "whatsapp:", "__proto__"] {
            assert_eq!(find(text, env, |_| true, |_| true).unwrap_err(), "Unsupported app");
        }
        let (file, argument, _) = find("vscode", env, |f| f.starts_with(r"D:\Profile"), |_| true).unwrap();
        assert_eq!(file, Path::new(r"D:\Profile\Programs\Microsoft VS Code\Code.exe"));
        assert_eq!(argument, None);
        let (file, argument, _) = find("teams", env, |_| true, |_| true).unwrap();
        assert_eq!(file, Path::new(r"C:\Windows\explorer.exe"));
        assert_eq!(argument.as_deref(), Some(r"shell:AppsFolder\MSTeams_8wekyb3d8bbwe!MSTeams"));
        assert!(find("teams", env, |_| true, |_| false).is_err()); // not installed
    }

    #[test]
    fn refuses_upward_folders_and_finds_a_real_file() {
        assert!(!safe_root(r"C:\a\..\b") && !safe_root("relative") && safe_root(r"C:\Windows"));
        assert!(is_file(Path::new(r"C:\Windows\explorer.exe")));
        assert!(!registered("Nothing.Here_0000000000000")); // no such Store app
    }
}
