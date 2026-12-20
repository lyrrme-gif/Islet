// spectrum.rs: how loud every PITCH RANGE is right now, for the bars of the Music tab. It listens to a copy ("loopback") of the default speaker and sends 16 numbers (decibels, bass first).
use crate::shazam_sig::Fft;
use windows::Win32::Media::Audio::{eConsole, eRender, IAudioCaptureClient, IAudioClient, IMMDeviceEnumerator, MMDeviceEnumerator, AUDCLNT_BUFFERFLAGS_SILENT, AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_LOOPBACK};
use windows::Win32::System::Com::{CoCreateInstance, CoTaskMemFree, CLSCTX_ALL};

const SIZE: usize = 2048; // the Fft works on exactly this many numbers
const BANDS: usize = 16;

pub struct Spectrum {
    client: IAudioClient,
    capture: IAudioCaptureClient,
    channels: usize,
    rate: f32,
    sound: Vec<f32>, // the newest SIZE numbers (mono)
    fft: Fft,
}

impl Spectrum {
    // Start listening. None when there is no speaker or its format is not the usual 32-bit one.
    pub fn open() -> Option<Spectrum> {
        unsafe {
            let devices: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).ok()?;
            let device = devices.GetDefaultAudioEndpoint(eRender, eConsole).ok()?;
            let client: IAudioClient = device.Activate(CLSCTX_ALL, None).ok()?;
            let format = client.GetMixFormat().ok()?;
            let channels = std::ptr::read_unaligned(std::ptr::addr_of!((*format).nChannels)) as usize;
            let rate = std::ptr::read_unaligned(std::ptr::addr_of!((*format).nSamplesPerSec)) as f32;
            let bits = std::ptr::read_unaligned(std::ptr::addr_of!((*format).wBitsPerSample));
            let started = client.Initialize(AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_LOOPBACK, 2_000_000, 0, format, None);
            CoTaskMemFree(Some(format as *const _));
            started.ok()?;
            if bits != 32 || channels == 0 {
                return None; // the shared mix format is 32-bit decimals on normal PCs
            }
            let capture: IAudioCaptureClient = client.GetService().ok()?;
            client.Start().ok()?;
            Some(Spectrum { client, capture, channels, rate, sound: vec![0.0; SIZE], fft: Fft::new() })
        }
    }

    // Take in the sound that arrived since the last call and measure the pitch ranges. None = the speaker is gone.
    pub fn read(&mut self) -> Option<Vec<f32>> {
        let mut fresh: Vec<f32> = Vec::new();
        unsafe {
            while self.capture.GetNextPacketSize().ok()? > 0 {
                let mut data: *mut u8 = std::ptr::null_mut();
                let (mut frames, mut flags) = (0u32, 0u32);
                self.capture.GetBuffer(&mut data, &mut frames, &mut flags, None, None).ok()?;
                if flags & (AUDCLNT_BUFFERFLAGS_SILENT.0 as u32) != 0 || data.is_null() {
                    fresh.extend(std::iter::repeat(0.0).take(frames as usize));
                } else {
                    let all = std::slice::from_raw_parts(data as *const f32, frames as usize * self.channels);
                    fresh.extend(all.chunks(self.channels).map(|c| c.iter().sum::<f32>() / self.channels as f32));
                }
                self.capture.ReleaseBuffer(frames).ok()?;
            }
        }
        if fresh.is_empty() {
            self.sound.fill(0.0); // Windows sends nothing while nothing plays
        } else {
            self.sound.extend(fresh);
            self.sound.drain(..self.sound.len() - SIZE);
        }
        let mut re: Vec<f32> = self.sound.iter().enumerate().map(|(i, v)| v * (0.5 - 0.5 * (std::f32::consts::TAU * i as f32 / SIZE as f32).cos())).collect();
        let mut im = vec![0.0f32; SIZE];
        self.fft.forward(&mut re, &mut im);
        // 16 ranges from 50 Hz to 12000 Hz, each the same musical width; higher ones get a lift because music is weaker up there.
        let edge = |k: usize| 50.0 * (12000.0f32 / 50.0).powf(k as f32 / BANDS as f32);
        let bin = |hz: f32| ((hz * SIZE as f32 / self.rate) as usize).clamp(1, SIZE / 2 - 1);
        Some((0..BANDS).map(|k| {
            let (from, to) = (bin(edge(k)), bin(edge(k + 1)));
            let loudest = (from..=to.max(from)).map(|i| (re[i] * re[i] + im[i] * im[i]).sqrt()).fold(0.0f32, f32::max);
            20.0 * (loudest / (SIZE as f32 / 4.0) + 1e-6).log10() + 2.5 * (edge(k) / 50.0).log2()
        }).collect())
    }
}

impl Drop for Spectrum {
    fn drop(&mut self) {
        unsafe {
            let _ = self.client.Stop();
        }
    }
}
