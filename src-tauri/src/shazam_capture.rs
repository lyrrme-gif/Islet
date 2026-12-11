// shazam_capture.rs: records a few seconds of what the PC is PLAYING (not the microphone) for the Shazam widget. Windows only.
// Windows lets a program listen to the "loopback" of the default speaker: a copy of everything that goes out to it. That is the music (or a video, a game ...) exactly as it plays, with no noise from the room.
// The sound comes in the speaker's own format (usually 48000 numbers per second, 2 channels, decimal numbers), so we convert it to 16 kHz mono with shazam_sig::to_16k_mono at the end.

// Bring in the sound converter.
use crate::shazam_sig::to_16k_mono;
// The clock, for "record until N seconds have passed", and a length of time for the short pauses.
use std::time::{Duration, Instant};
// The list of audio devices, the default speaker choices, the audio client (starts the listening) and the capture client (hands over the sound), plus the flags we need.
use windows::Win32::Media::Audio::{
    eConsole, eRender, IAudioCaptureClient, IAudioClient, IMMDeviceEnumerator, MMDeviceEnumerator, AUDCLNT_BUFFERFLAGS_SILENT, AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_LOOPBACK, WAVEFORMATEX,
    WAVEFORMATEXTENSIBLE,
};
// COM start-up, creating a COM object, and freeing memory that Windows allocated for us.
use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CoTaskMemFree, CLSCTX_ALL, COINIT_MULTITHREADED};

// How the numbers of the sound are written.
enum Format {
    // Decimal numbers (32 bits), the usual Windows mixer format.
    Float32,
    // Whole numbers of 16 bits.
    Int16,
    // Whole numbers of 32 bits.
    Int32,
}

// Record "seconds" seconds of the default speaker's sound as 16 kHz mono numbers. The error is a sentence for the user.
pub fn record(seconds: u32) -> Result<Vec<i16>, String> {
    // Windows' audio objects need COM switched on for this thread (a second call is harmless).
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
    }
    // Do the work; turn any Windows error into a plain sentence.
    let (sound, channels, rate) = capture(seconds).map_err(|e| format!("I could not listen to the PC's sound ({e})."))?;
    // Nothing arrived at all (Windows sends nothing while the speaker is silent) or only silence.
    let loudest = sound.iter().fold(0.0f32, |max, value| max.max(value.abs()));
    if sound.is_empty() || loudest < 0.002 {
        return Err("Nothing is playing on this PC. Play a song and try again.".to_string());
    }
    // To 16 kHz mono.
    Ok(to_16k_mono(&sound, channels, rate))
}

// Listen for "seconds" seconds. Returns all numbers (channels side by side, between -1 and 1), the number of channels and the rate.
fn capture(seconds: u32) -> windows::core::Result<(Vec<f32>, usize, u32)> {
    // Everything here talks to Windows, which Rust cannot check, so it is "unsafe".
    unsafe {
        // The list of audio devices, and the default speaker (eRender = playing sound, eConsole = normal use).
        let enumerator: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        let device = enumerator.GetDefaultAudioEndpoint(eRender, eConsole)?;
        // The audio client of that speaker.
        let client: IAudioClient = device.Activate(CLSCTX_ALL, None)?;
        // The speaker's own format (a pointer to a description that we must free at the end).
        let format_ptr: *mut WAVEFORMATEX = client.GetMixFormat()?;
        // The fields are packed without gaps, so they are read with "read_unaligned".
        let tag = std::ptr::read_unaligned(std::ptr::addr_of!((*format_ptr).wFormatTag));
        let channels = std::ptr::read_unaligned(std::ptr::addr_of!((*format_ptr).nChannels)) as usize;
        let rate = std::ptr::read_unaligned(std::ptr::addr_of!((*format_ptr).nSamplesPerSec));
        let bits = std::ptr::read_unaligned(std::ptr::addr_of!((*format_ptr).wBitsPerSample));
        // The "extensible" format (tag 0xFFFE) hides the real kind in a bigger description: its first number is 3 for decimal numbers and 1 for whole numbers.
        let kind = if tag == 0xFFFE {
            let wide = format_ptr as *const WAVEFORMATEXTENSIBLE;
            std::ptr::read_unaligned(std::ptr::addr_of!((*wide).SubFormat)).data1
        } else {
            tag as u32
        };
        // Which of our three formats is it? (Anything else is not supported.)
        let format = match (kind, bits) {
            (3, 32) => Some(Format::Float32),
            (1, 16) => Some(Format::Int16),
            (1, 32) => Some(Format::Int32),
            _ => None,
        };
        // Start the loopback: "shared" (we do not take the speaker away from other programs), loopback flag, a buffer of one second (10,000,000 units of 100 ns).
        let started = client.Initialize(AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_LOOPBACK, 10_000_000, 0, format_ptr, None);
        // The description is no longer needed.
        CoTaskMemFree(Some(format_ptr as *const _));
        // Did starting work?
        started?;
        // No format we can read: stop with a clear error (windows::core::Error::from_hresult with E_NOTIMPL).
        let format = format.ok_or_else(|| windows::core::Error::from(windows::Win32::Foundation::E_NOTIMPL))?;
        // The capture client hands the sound over, packet by packet.
        let capture: IAudioCaptureClient = client.GetService()?;
        // Go.
        client.Start()?;
        // All the numbers we collect.
        let mut sound: Vec<f32> = Vec::new();
        // When to stop.
        let began = Instant::now();
        let length = Duration::from_secs(seconds as u64);
        // Collect packets until the time is up.
        while began.elapsed() < length {
            // How many frames (one number per channel) are waiting in the next packet (0 = none).
            let mut frames = capture.GetNextPacketSize()?;
            // Read every waiting packet.
            while frames > 0 {
                // Ask Windows for the packet: where it is, how many frames, and some flags.
                let mut data: *mut u8 = std::ptr::null_mut();
                let mut count: u32 = 0;
                let mut flags: u32 = 0;
                capture.GetBuffer(&mut data, &mut count, &mut flags, None, None)?;
                // Number of single numbers in this packet.
                let total = count as usize * channels;
                // A "silent" packet has no real data: write zeros.
                if flags & (AUDCLNT_BUFFERFLAGS_SILENT.0 as u32) != 0 || data.is_null() {
                    sound.extend(std::iter::repeat(0.0f32).take(total));
                } else {
                    // Otherwise read the numbers in their format and turn them into decimals between -1 and 1.
                    match format {
                        Format::Float32 => sound.extend_from_slice(std::slice::from_raw_parts(data as *const f32, total)),
                        Format::Int16 => sound.extend(std::slice::from_raw_parts(data as *const i16, total).iter().map(|v| *v as f32 / 32768.0)),
                        Format::Int32 => sound.extend(std::slice::from_raw_parts(data as *const i32, total).iter().map(|v| *v as f32 / 2_147_483_648.0)),
                    }
                }
                // Tell Windows we are done with this packet.
                capture.ReleaseBuffer(count)?;
                // Is another packet waiting?
                frames = capture.GetNextPacketSize()?;
            }
            // Nothing waiting: rest a moment (the packets are about 10 ms long).
            std::thread::sleep(Duration::from_millis(15));
        }
        // Stop listening.
        let _ = client.Stop();
        // Hand everything back.
        Ok((sound, channels, rate))
    }
}
