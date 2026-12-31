// What Windows allows: screen pictures (app/windows-capture.js) and the Windows part of
// app/permissions.js (MIT). Not used by the engine yet.
// Left out: the Mac and Linux parts of permissions.js.

use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, REG_DWORD}; // the two places and the number kind
use winreg::RegKey; // reads the registry

// Windows' switch for apps that take pictures of the screen.
const CONSENT: &str = r"Software\Microsoft\Windows\CurrentVersion\CapabilityAccessManager\ConsentStore\graphicsCaptureProgrammatic";
// What whoever manages the computer decided.
const POLICIES: &str = r"Software\Policies\Microsoft\Windows\AppPrivacy";

/// The text or number stored there. Ok(None) = nothing stored. Err = could not read.
fn stored(machine: bool, key: &str, name: &str) -> Result<Option<String>, ()> {
    let root = RegKey::predef(if machine { HKEY_LOCAL_MACHINE } else { HKEY_CURRENT_USER }); // which place
    let value = root.open_subkey(key).and_then(|key| key.get_raw_value(name)); // read it
    match value {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None), // never set
        Err(_) => Err(()),
        Ok(value) if value.vtype == REG_DWORD => Ok(value.bytes.get(..4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]).to_string())), // a number, written out
        Ok(value) => {
            let units: Vec<u16> = value.bytes.chunks_exact(2).map(|b| u16::from_le_bytes([b[0], b[1]])).take_while(|u| *u != 0).collect(); // text up to its end mark
            Ok(Some(String::from_utf16_lossy(&units)))
        }
    }
}

// Did somebody turn screen pictures off? `read` looks one value up.
fn off(read: impl Fn(bool, &str, &str) -> Result<Option<String>, ()>) -> Result<bool, ()> {
    // 2 means the computer's manager forbids it.
    if read(true, POLICIES, "LetAppsAccessGraphicsCaptureProgrammatic")?.as_deref() == Some("2") {
        return Ok(true);
    }
    for machine in [true, false] {
        for key in [CONSENT.to_string(), format!(r"{CONSENT}\NonPackaged")] {
            if read(machine, &key, "Value")?.as_deref() == Some("Deny") {
                return Ok(true); // switched off for the computer or for this person
            }
        }
    }
    Ok(false)
}

/// True if screen pictures are turned off. Also true if Windows does not say.
pub fn captures_off() -> bool {
    off(stored).unwrap_or(true)
}

/// Where a permission stands, for a setup page.
#[derive(Debug, PartialEq)]
pub enum Access {
    Ready,      // nothing to do
    Test,       // try it to find out
    Settings,   // switched off in Windows Settings
    Restricted, // whoever manages the computer forbids it
}

/// On Windows: input, screen, microphone and the note. `microphone` is what Windows says about it.
pub fn permissions(microphone: &str) -> (Access, Access, Access, &'static str) {
    // Windows never asks. Its switch is on until somebody turns it off.
    let mic = match microphone {
        "denied" => Access::Settings,
        "restricted" => Access::Restricted,
        _ => Access::Test,
    };
    (Access::Ready, Access::Test, mic, "Standard apps only. Windows protects elevated windows.")
}

#[cfg(test)]
mod tests {
    use super::*; // the code above

    #[test]
    fn off_when_denied_forbidden_or_unreadable() {
        assert_eq!(off(|_, _, _| Ok(None)), Ok(false)); // nothing set: allowed
        assert_eq!(off(|_, key, _| Ok((key == POLICIES).then(|| "2".to_string()))), Ok(true));
        assert_eq!(off(|machine, key, _| Ok((!machine && key.ends_with("NonPackaged")).then(|| "Deny".to_string()))), Ok(true));
        assert!(off(|_, _, _| Err(())).is_err()); // and captures_off says true then
    }

    #[test]
    fn microphone_words() {
        assert_eq!(permissions("denied").2, Access::Settings);
        assert_eq!(permissions("granted").2, Access::Test);
    }

    // The real registry can be read without failing.
    #[test]
    fn reads_the_real_registry() {
        assert!(off(stored).is_ok());
    }
}
