// volume.rs: tells the page when the speaker volume or the mute switch changes. It is EVENT DRIVEN: Windows calls us the moment something changes, so there is no checking in a loop and nothing is late. Windows only.

// "AppHandle" is a pointer to the running app, "Emitter" lets us send a message (an "event") to the pages.
use tauri::{AppHandle, Emitter};
// "implement" is a macro (a code writer) that turns our struct into a Windows COM object. "Result" is Windows' own result type.
use windows::core::{implement, Result};
// The volume interface of one audio device and the callback interface Windows calls on a change.
use windows::Win32::Media::Audio::Endpoints::{IAudioEndpointVolume, IAudioEndpointVolumeCallback, IAudioEndpointVolumeCallback_Impl};
// The list of audio devices (enumerator), the "default speaker" choices (eRender = playing sound, eConsole = normal use) and the data Windows hands us with a change.
use windows::Win32::Media::Audio::{eConsole, eRender, IMMDeviceEnumerator, MMDeviceEnumerator, AUDIO_VOLUME_NOTIFICATION_DATA};
// COM start-up (CoInitializeEx), creating a COM object (CoCreateInstance), and the two options we pass them.
use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CLSCTX_ALL, COINIT_MULTITHREADED};

// What we send to the page when the volume changes. "Serialize" lets Tauri turn it into JSON for the page.
#[derive(Clone, serde::Serialize)]
struct VolumeChanged {
    // The volume from 0.0 (silent) to 1.0 (full).
    level: f32,
    // True when the speaker is muted.
    muted: bool,
    // When the change happened, in milliseconds since 1970. The page drops events that are too old (they would be out of date).
    at: u64,
}

// The object Windows calls when the volume changes. It only needs the app handle, to send the message to the pages.
#[implement(IAudioEndpointVolumeCallback)]
struct VolumeCallback {
    // The pointer to the running app.
    handle: AppHandle,
}

// The ONE function Windows calls on a change. "_Impl" is the name the "implement" macro expects for the code of the interface.
impl IAudioEndpointVolumeCallback_Impl for VolumeCallback_Impl {
    // Windows gives us a pointer to the new values. It can be empty (null) in theory, so we check.
    fn OnNotify(&self, notify: *mut AUDIO_VOLUME_NOTIFICATION_DATA) -> Result<()> {
        // A null pointer means there is nothing to read.
        if notify.is_null() {
            // Tell Windows all is fine.
            return Ok(());
        }
        // Read the values behind the pointer. "unsafe" because Rust cannot check a pointer from Windows; we checked for null above and Windows keeps the data alive during this call.
        let data = unsafe { &*notify };
        // The current time in milliseconds since 1970 (0 if the clock is somehow before 1970).
        let at = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|time| time.as_millis() as u64).unwrap_or(0);
        // Send the message "volume-changed" to the pages with the new values.
        let _ = self.handle.emit("volume-changed", VolumeChanged { level: data.fMasterVolume, muted: data.bMuted.as_bool(), at });
        // Tell Windows all is fine.
        Ok(())
    }
}

// Find the default speaker and ask Windows to call our callback whenever its volume or mute changes. It returns the objects that must stay alive for the callback to keep working.
fn register(handle: AppHandle) -> Result<(IAudioEndpointVolume, IAudioEndpointVolumeCallback)> {
    // Everything here talks to Windows, which Rust cannot check, so it is "unsafe".
    unsafe {
        // Make the list of audio devices.
        let enumerator: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        // Ask for the default speaker (the device that plays sound for normal use).
        let device = enumerator.GetDefaultAudioEndpoint(eRender, eConsole)?;
        // Ask the speaker for its volume control.
        let endpoint: IAudioEndpointVolume = device.Activate(CLSCTX_ALL, None)?;
        // Make our callback object and turn it into the interface type Windows wants.
        let callback: IAudioEndpointVolumeCallback = VolumeCallback { handle }.into();
        // Tell Windows: call this callback on every change.
        endpoint.RegisterControlChangeNotify(&callback)?;
        // Give both back, so the caller can keep them alive.
        Ok((endpoint, callback))
    }
}

// Start watching the volume. main.rs calls this once at start. It runs on its own thread, so the island never waits for it.
pub fn start(handle: AppHandle) {
    // A background thread: a second worker that runs next to the window.
    std::thread::spawn(move || {
        // Windows' COM system must be switched on once for every thread that uses it. The result is ignored on purpose: "already on" also counts as an error but is fine.
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        }
        // Register for volume changes. If it fails (no speaker found), write the reason in the console and give up: the island just never shows a volume pop-up.
        let _alive = match register(handle) {
            // Success: keep the two objects in this variable so they live as long as the thread.
            Ok(objects) => objects,
            // Failure: say why and stop this thread.
            Err(error) => {
                // The message appears in the console while developing.
                eprintln!("volume watch could not start: {error}");
                // Leave the thread.
                return;
            }
        };
        // Keep the thread (and so the two objects) alive forever. "park" sleeps until woken, and nobody wakes it; the loop covers the rare false wake-up.
        loop {
            // Sleep.
            std::thread::park();
        }
    });
}
