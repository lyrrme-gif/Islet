// parakeet.rs: OFFLINE SPEECH TO TEXT. Runs NVIDIA's Parakeet model on this PC, so no sound leaves it. The page hands over a WAV file (16000 samples a second, one channel, 16 bit).

// Path tools: where the model folder is.
use std::path::PathBuf;
// Mutex = only one thread uses the model at a time.
use std::sync::Mutex;
// To measure how long the model sat unused.
use std::time::{Duration, Instant};
// The model itself, its file kind (int8 = the small version) and the "transcribe" function.
use transcribe_rs::onnx::parakeet::ParakeetModel;
use transcribe_rs::onnx::Quantization;
use transcribe_rs::{SpeechModel, TranscribeOptions};

// The folder name of the model.
const FOLDER: &str = "parakeet-tdt-0.6b-v3-int8";
// After this long without use the model is dropped, to give its memory back.
const IDLE: Duration = Duration::from_secs(5 * 60);

// The loaded model and when it was last used (None = not loaded).
static MODEL: Mutex<Option<(ParakeetModel, Instant)>> = Mutex::new(None);

// Find the model: Islet's own folder first, else the copy Lyra downloaded.
fn model_dir() -> Option<PathBuf> {
    // %APPDATA% is the user's settings folder.
    let base = PathBuf::from(std::env::var_os("APPDATA")?);
    ["Islet", "Lyra"]
        .iter()
        .map(|app| base.join(app).join("models").join(FOLDER))
        // Only a complete folder counts: the big model file and the small sound preparation file (nemo128.onnx).
        .find(|dir| ["encoder-model.int8.onnx", "nemo128.onnx"].iter().all(|file| dir.join(file).is_file()))
}

// Read the samples out of a WAV file as numbers from -1 to 1. Pure function, easy to test.
fn wav_samples(wav: &[u8]) -> Result<Vec<f32>, String> {
    // The sound starts after the word "data" and its 4 byte length.
    let start = wav.windows(4).position(|w| w == b"data").ok_or_else(|| "The recording was not a WAV file.".to_string())? + 8;
    let sound = wav.get(start..).unwrap_or_default();
    // Every 2 bytes are one sample.
    Ok(sound.chunks_exact(2).map(|b| i16::from_le_bytes([b[0], b[1]]) as f32 / 32768.0).collect())
}

// Turn a WAV recording into words.
pub fn transcribe(wav: &[u8]) -> Result<String, String> {
    let samples = wav_samples(wav)?;
    // Wait for our turn (a broken lock from an earlier crash is still usable).
    let mut slot = MODEL.lock().unwrap_or_else(|e| e.into_inner());
    // Load the model the first time (this takes a few seconds).
    if slot.is_none() {
        let dir = model_dir().ok_or_else(|| "The Parakeet model is not on this PC.".to_string())?;
        let model = ParakeetModel::load(&dir, &Quantization::Int8).map_err(|e| format!("Parakeet did not load: {e}"))?;
        *slot = Some((model, Instant::now()));
        // A helper thread that drops the model once it has been unused long enough.
        std::thread::spawn(|| loop {
            std::thread::sleep(Duration::from_secs(30));
            let mut slot = MODEL.lock().unwrap_or_else(|e| e.into_inner());
            if slot.as_ref().is_none_or(|(_, used)| used.elapsed() >= IDLE) {
                *slot = None;
                break;
            }
        });
    }
    // It is loaded now.
    let (model, used) = slot.as_mut().ok_or_else(|| "Parakeet did not load.".to_string())?;
    let result = model.transcribe(&samples, &TranscribeOptions::default()).map_err(|e| format!("Parakeet failed: {e}"));
    // Start the idle clock again.
    *used = Instant::now();
    Ok(result?.text.trim().to_string())
}

#[cfg(test)]
mod tests {
    // Use everything above.
    use super::*;

    // The samples are read from after the "data" header.
    #[test]
    fn reads_wav_samples() {
        let mut wav = b"RIFF....WAVEdata\x04\0\0\0".to_vec();
        wav.extend_from_slice(&[0, 0, 0, 0x40]);
        assert_eq!(wav_samples(&wav).unwrap(), vec![0.0, 0.5]);
        assert!(wav_samples(b"nothing").is_err());
    }

    // By hand, with the real model: set ISLET_WAV to a 16 kHz WAV file, then "cargo test parakeet -- --ignored --nocapture".
    #[test]
    #[ignore]
    fn hears_a_real_file() {
        let wav = std::fs::read(std::env::var("ISLET_WAV").unwrap()).unwrap();
        // Twice: the first run includes loading the model.
        for _ in 0..2 {
            let start = Instant::now();
            let words = transcribe(&wav).unwrap();
            println!("HEARD in {:?}: {words}", start.elapsed());
        }
    }
}
