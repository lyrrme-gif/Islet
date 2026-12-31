// "open" in a screen task: which program or folder a name means, and starting it (Opensky openProgram).
// Only the names on the lists in skycommands.rs can get here.

use std::os::windows::process::CommandExt; // to hide any console window

const NO_WINDOW: u32 = 0x0800_0000; // Windows: start without a console window

// How one name is started.
#[derive(Debug, PartialEq)]
enum How {
    Program(&'static str),   // a Windows program file
    Address(&'static str),   // a link or folder name that Windows knows
    Installed(&'static str), // searched for in the Start menu
}

// The name the model used -> how to start it. None = not on any list.
fn how(name: &str) -> Option<How> {
    use How::*;
    Some(match name {
        "calculator" => Program("calc.exe"),
        "notes" | "notepad" | "textedit" => Program("notepad.exe"),
        "files" => Program("explorer.exe"),
        "calendar" => Address("outlookcal:"),
        "mail" => Address("mailto:"),
        "browser" => Address("https://www.google.com"),
        "settings" => Address("ms-settings:"),
        "music" | "spotify" => Address("spotify:"),
        "camera" => Address("microsoft.windows.camera:"),
        "slack" => Address("slack:"),
        "discord" => Address("discord:"),
        "desktop" => Address("shell:Desktop"),
        "downloads" => Address("shell:Downloads"),
        "documents" => Address("shell:Personal"),
        "pictures" => Address("shell:My Pictures"),
        "videos" => Address("shell:My Video"),
        "chrome" => Installed("Google Chrome"),
        "edge" => Installed("Microsoft Edge"),
        "word" => Installed("Word"),
        "excel" => Installed("Excel"),
        "vscode" => Installed("Visual Studio Code"),
        "whatsapp" => Installed("WhatsApp"),
        "teams" => Installed("Microsoft Teams"),
        _ => return None,
    })
}

// Is the app in front already? Only known for the links that are named like their program.
pub fn there(name: &str, front: Option<&str>) -> bool {
    let Some(How::Address(address)) = how(name) else { return false };
    let Some(program) = address.strip_suffix(':') else { return false };
    front.is_some_and(|app| app.eq_ignore_ascii_case(&format!("{program}.exe")))
}

// Start it. Gives the program file that should come to the front, when that is known.
pub fn open(name: &str) -> Result<Option<String>, &'static str> {
    const FAILED: &str = "Could not open it.";
    let run = |file: &str, target: Option<&str>| std::process::Command::new(file).args(target).creation_flags(NO_WINDOW).spawn().map(|_| ()).map_err(|_| FAILED);
    match how(name).ok_or(FAILED)? {
        How::Program(file) => {
            run(file, None)?;
            Ok((file != "calc.exe").then(|| file.to_string())) // calc.exe hands over to another program
        }
        How::Address(address) => run("explorer.exe", Some(address)).map(|()| None),
        How::Installed(wanted) => {
            let (_, path) = crate::enginetools::pick_app(wanted, &crate::picker::installed_apps()).ok_or("That app is not installed.")?;
            run("explorer.exe", Some(&path)).map(|()| None)
        }
    }
}

// Checks run by "cargo test skyopen". Nothing is started.
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_allowed_name_can_be_started() {
        for name in crate::skycommands::APPS.iter().chain(crate::skycommands::FOLDERS.iter()) {
            assert!(how(name).is_some(), "{name}");
        }
        assert!(how("powershell").is_none() && how("cmd").is_none());
    }

    #[test]
    fn knows_when_it_is_in_front() {
        assert!(there("spotify", Some("Spotify.exe")));
        assert!(!there("spotify", Some("notepad.exe")) && !there("notepad", Some("notepad.exe")) && !there("mail", None));
    }
}
