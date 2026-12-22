// whatsapp.rs: runs the WhatsApp helper (whatsapp-bridge/bridge.js) with Node and remembers how the link is doing (task 147).
// The helper and this file talk in JSON lines: it writes events to its output, we write commands to its input.

// Reading the helper's lines one by one, and writing our commands.
use std::io::{BufRead, BufReader, Write};
// Where folders are.
use std::path::PathBuf;
// Starting another program (Node) and holding on to it.
use std::process::{Child, Command, Stdio};
// A lock around what we remember, because several threads touch it.
use std::sync::Mutex;
// "Emitter" lets us send a message (an "event") to the pages.
use tauri::{AppHandle, Emitter};

// What the settings window is told about the link.
#[derive(serde::Serialize, Clone)]
pub struct Status {
    // "off", "starting", "qr" (waiting to be scanned), "open" (linked), "closed" (reconnecting) or "stopped" (the helper quit).
    state: String,
    // The QR code as a picture in SVG text, only while state is "qr".
    qr: String,
    // Why it stopped, when it did.
    error: String,
}

// Everything we remember between calls.
struct Link {
    // The running helper (None = not running).
    child: Option<Child>,
    // A number that grows with every start and stop, so an old helper's last words are ignored.
    run: u64,
    // The newest status.
    status: Status,
}

// The one shared box.
static LINK: Mutex<Link> = Mutex::new(Link { child: None, run: 0, status: Status { state: String::new(), qr: String::new(), error: String::new() } });

// A status with only a state word.
fn plain(state: &str) -> Status {
    // No QR code and no error.
    Status { state: state.into(), qr: String::new(), error: String::new() }
}

// A folder inside %APPDATA%\Islet (where the backup file also lives).
fn data_folder(name: &str) -> Result<PathBuf, String> {
    // Windows tells us where APPDATA is.
    let base = std::env::var("APPDATA").map_err(|_| "APPDATA is not set".to_string())?;
    // Add our folder and the wanted one.
    Ok(PathBuf::from(base).join("Islet").join(name))
}

// Turn the QR text into a sharp picture (SVG).
fn qr_svg(text: &str) -> String {
    // Build the code; a text that does not fit gives an empty picture.
    let Ok(code) = qrcode::QrCode::new(text.as_bytes()) else { return String::new() };
    // Black squares on white, at least 240 dots wide.
    code.render::<qrcode::render::svg::Color>().min_dimensions(240, 240).build()
}

// What one line from the helper means for the status (None = the line says nothing about it).
fn status_from(line: &serde_json::Value) -> Option<Status> {
    // Look at the kind of event.
    match line["event"].as_str()? {
        // A code to scan.
        "qr" => Some(Status { qr: qr_svg(line["qr"].as_str()?), ..plain("qr") }),
        // Linked and online.
        "open" => Some(plain("open")),
        // Unlinked on the phone: the helper quits and forgets the login.
        "close" if line["loggedOut"] == true => Some(Status { error: "Unlinked on the phone".into(), ..plain("stopped") }),
        // The line dropped: the helper tries again by itself.
        "close" => Some(plain("closed")),
        // Messages and send reports do not change the status.
        _ => None,
    }
}

// Start the helper (does nothing when it already runs).
fn start(app: AppHandle) -> Result<(), String> {
    // Hold the box while we start.
    let mut link = LINK.lock().unwrap();
    // A helper that is still alive: nothing to do.
    if let Some(child) = link.child.as_mut() {
        // "None" from try_wait means it has not quit.
        if matches!(child.try_wait(), Ok(None)) {
            return Ok(());
        }
    }
    // The helper sits next to src-tauri in the project folder (the app is built and run from there).
    let script = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..").join("whatsapp-bridge").join("bridge.js");
    // Without its downloaded libraries it cannot run.
    if !script.with_file_name("node_modules").exists() {
        return Err("The helper's libraries are missing (run npm ci in whatsapp-bridge)".into());
    }
    // Node with the helper, the login folder and the media folder.
    let mut command = Command::new("node");
    command.arg(&script).arg(data_folder("whatsapp")?).arg(data_folder("whatsapp-media")?);
    // We talk to it through pipes; its error text is thrown away.
    command.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null());
    // No black console window on Windows (0x08000000 = "create no window").
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(&mut command, 0x0800_0000);
    // Start it.
    let mut child = command.spawn().map_err(|e| format!("Could not start Node: {e}"))?;
    // Its output, to be read on another thread.
    let output = child.stdout.take().ok_or("no output from the helper")?;
    // A new run.
    link.run += 1;
    let run = link.run;
    link.child = Some(child);
    link.status = plain("starting");
    // Read its lines until it quits.
    std::thread::spawn(move || {
        // One JSON object per line.
        for line in BufReader::new(output).lines().map_while(Result::ok) {
            // Skip anything that is not JSON.
            let Ok(value) = serde_json::from_str::<serde_json::Value>(&line) else { continue };
            // Lock only while we look and store.
            let mut link = LINK.lock().unwrap();
            // A newer start or a stop happened: this helper is history.
            if link.run != run {
                return;
            }
            // A new status, if the line carries one.
            if let Some(status) = status_from(&value) {
                link.status = status;
            }
            // New messages and send reports go to the island page.
            if value["event"] == "message" {
                let _ = app.emit("whatsapp-message", value);
            } else if value["event"] == "sent" {
                let _ = app.emit("whatsapp-sent", value);
            }
        }
        // The output closed: the helper quit.
        let mut link = LINK.lock().unwrap();
        // Say so, unless it was us who stopped it or it already gave a reason.
        if link.run == run && link.status.state != "stopped" {
            link.status = Status { error: "The helper quit".into(), ..plain("stopped") };
        }
    });
    Ok(())
}

// Stop the helper.
fn stop() {
    let mut link = LINK.lock().unwrap();
    // Its last words no longer count.
    link.run += 1;
    // End it and wait until it is gone.
    if let Some(mut child) = link.child.take() {
        let _ = child.kill();
        let _ = child.wait();
    }
    link.status = plain("off");
}

// The page switches WhatsApp on or off (Settings > WhatsApp).
#[tauri::command]
pub fn whatsapp_set_enabled(app: AppHandle, on: bool) -> Result<(), String> {
    // Off: stop and be done.
    if !on {
        stop();
        return Ok(());
    }
    // On: start, and keep the reason when it fails so the settings can show it.
    start(app).inspect_err(|error| LINK.lock().unwrap().status = Status { error: error.clone(), ..plain("stopped") })
}

// The settings window asks how the link is doing.
#[tauri::command]
pub fn whatsapp_status() -> Status {
    // A copy of the newest status.
    let mut status = LINK.lock().unwrap().status.clone();
    // Nothing happened yet: it is off.
    if status.state.is_empty() {
        status.state = "off".into();
    }
    status
}

// Give the helper one command (one line of JSON). Only while the phone is linked and online.
fn command_line(command: serde_json::Value) -> Result<(), String> {
    let mut link = LINK.lock().unwrap();
    // Not linked: say so instead of losing the message.
    if link.status.state != "open" {
        return Err("WhatsApp is not connected".into());
    }
    // The pipe into the helper.
    let input = link.child.as_mut().and_then(|child| child.stdin.as_mut()).ok_or("The helper is not running")?;
    // Write the line.
    writeln!(input, "{command}").map_err(|e| e.to_string())
}

// Send a written reply to a chat.
#[tauri::command]
pub fn whatsapp_send(to: String, text: String) -> Result<(), String> {
    command_line(serde_json::json!({ "cmd": "send", "to": to, "text": text }))
}

// What kind of thing a file is, from the ending of its name.
fn kind_of(path: &str) -> &'static str {
    // The part after the last dot, in small letters.
    let ending = path.rsplit('.').next().unwrap_or("").to_lowercase();
    match ending.as_str() {
        "jpg" | "jpeg" | "png" | "webp" => "image",
        "mp4" | "mov" | "3gp" => "video",
        // Anything else goes as a document.
        _ => "file",
    }
}

// Send a file the user chose, with words under it.
#[tauri::command]
pub fn whatsapp_send_file(to: String, path: String, caption: String) -> Result<(), String> {
    // The file must be there.
    if !std::path::Path::new(&path).is_file() {
        return Err("That file is not there any more".into());
    }
    command_line(serde_json::json!({ "cmd": "send_file", "to": to, "kind": kind_of(&path), "path": path, "caption": caption }))
}

// Send a voice message: the page hands over an Ogg / Opus file as base64 text.
#[tauri::command]
pub fn whatsapp_send_voice(to: String, data: String, seconds: u32) -> Result<(), String> {
    // Back to bytes.
    let bytes = base64::Engine::decode(&base64::engine::general_purpose::STANDARD, data).map_err(|e| e.to_string())?;
    // The helper reads it from a file in the media folder, and deletes it once sent.
    let folder = data_folder("whatsapp-media")?;
    std::fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
    // A name made from the time, so two never clash.
    let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_err(|e| e.to_string())?.as_millis();
    let path = folder.join(format!("voice-{stamp}.ogg"));
    std::fs::write(&path, bytes).map_err(|e| e.to_string())?;
    command_line(serde_json::json!({ "cmd": "send_file", "to": to, "kind": "voice", "path": path, "seconds": seconds, "temporary": true })).inspect_err(|_| {
        // Not sent: do not leave the recording behind.
        let _ = std::fs::remove_file(&path);
    })
}

// Log out: unlink this PC and forget the login. A new QR code follows.
#[tauri::command]
pub async fn whatsapp_logout(app: AppHandle) -> Result<(), String> {
    // On a worker thread, because we wait for the helper.
    tauri::async_runtime::spawn_blocking(move || {
        // Ask the helper to unlink and quit; take it out of the box so we can wait without the lock.
        let child = LINK.lock().unwrap().child.take();
        if let Some(mut child) = child {
            // One command line.
            if let Some(input) = child.stdin.as_mut() {
                let _ = writeln!(input, "{{\"cmd\":\"logout\"}}");
            }
            // Give it up to 5 seconds (50 times a tenth of a second).
            for _ in 0..50 {
                if !matches!(child.try_wait(), Ok(None)) {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(100));
            }
            // Still there: end it.
            let _ = child.kill();
            let _ = child.wait();
        }
        stop();
        // Delete the login folder in case the helper could not.
        let folder = data_folder("whatsapp")?;
        if folder.exists() {
            std::fs::remove_dir_all(&folder).map_err(|e| format!("Could not delete the login: {e}"))?;
        }
        // Start again, which gives a new QR code.
        start(app)
    })
    .await
    .map_err(|e| e.to_string())?
}

// Checks that run with "cargo test".
#[cfg(test)]
mod tests {
    use super::*;

    // A file's ending decides how it is sent.
    #[test]
    fn file_kinds() {
        assert_eq!(kind_of("C:/a.JPG"), "image");
        assert_eq!(kind_of("b.mp4"), "video");
        assert_eq!(kind_of("c.pdf"), "file");
    }

    // The helper's lines become the right status.
    #[test]
    fn lines_become_status() {
        // A QR line gives a picture.
        let qr = status_from(&serde_json::json!({"event": "qr", "qr": "abc"})).unwrap();
        assert_eq!(qr.state, "qr");
        assert!(qr.qr.contains("<svg"));
        // A dropped line is not the same as being unlinked.
        assert_eq!(status_from(&serde_json::json!({"event": "close", "loggedOut": false})).unwrap().state, "closed");
        assert_eq!(status_from(&serde_json::json!({"event": "close", "loggedOut": true})).unwrap().state, "stopped");
        // A message changes nothing.
        assert!(status_from(&serde_json::json!({"event": "message"})).is_none());
    }
}
