// Basic sound measuring, ported from Room, wave and isLoud in Opensky's app/speech.js (MIT).
// Sound is 16-bit mono, two bytes per sample. Not used by the engine yet.

/// The quietest level that counts as sound (a squared sample value).
pub const AUDIBLE: f64 = 380.0 * 380.0;

// The samples of a block of bytes.
fn samples(data: &[u8]) -> impl Iterator<Item = f64> + '_ {
    data.chunks_exact(2).map(|b| f64::from(i16::from_le_bytes([b[0], b[1]])))
}

/// The average squared sample. `ceiling` caps what one peak counts for.
pub fn power(data: &[u8], ceiling: f64) -> f64 {
    let sum: f64 = samples(data).map(|s| (s * s).min(ceiling)).sum(); // add up the squares
    sum / (data.len() as f64 / 2.0) // divide by the number of samples
}

/// Is this block louder than the fixed limit?
pub fn is_loud(data: &[u8]) -> bool {
    power(data, f64::INFINITY) > AUDIBLE
}

/// Puts a WAV header in front of the sound.
pub fn wave(data: &[u8], rate: u32) -> Vec<u8> {
    let mut out = Vec::with_capacity(44 + data.len()); // header plus sound
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(data.len() as u32 + 36).to_le_bytes()); // size of the rest
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes()); // size of the format part
    out.extend_from_slice(&1u16.to_le_bytes()); // plain samples
    out.extend_from_slice(&1u16.to_le_bytes()); // one channel
    out.extend_from_slice(&rate.to_le_bytes()); // samples each second
    out.extend_from_slice(&(rate * 2).to_le_bytes()); // bytes each second
    out.extend_from_slice(&2u16.to_le_bytes()); // bytes per sample
    out.extend_from_slice(&16u16.to_le_bytes()); // bits per sample
    out.extend_from_slice(b"data");
    out.extend_from_slice(&(data.len() as u32).to_le_bytes()); // size of the sound
    out.extend_from_slice(data);
    out
}

/// Learns how loud the room is, so a fan does not count as speech.
pub struct Room {
    levels: Vec<f64>, // the last three seconds, one level per 20 ms block
    pub floor: f64, // the level of the quiet room
    pub limit: f64, // louder than this counts
}

impl Default for Room {
    fn default() -> Self {
        Room { levels: Vec::new(), floor: 0.0, limit: AUDIBLE }
    }
}

impl Room {
    /// Takes the next block and says whether it is loud. `limit_peaks` stops one
    /// hit on a key from counting as the start of speech.
    pub fn loud(&mut self, data: &[u8], limit_peaks: bool) -> bool {
        let level = power(data, f64::INFINITY);
        self.levels.push(level);
        if self.levels.len() > 150 {
            self.levels.remove(0); // forget the oldest
            let mut sorted = self.levels.clone();
            sorted.sort_by(f64::total_cmp);
            self.floor = sorted[7]; // one of the quietest moments
            // Three times the room, but never more than clear speech. A very loud
            // room needs a little more than itself.
            self.limit = AUDIBLE.max((self.floor * 9.0).min((4096.0f64 * 4096.0).max(self.floor * 1.7 * 1.7)));
        }
        let limit = self.limit;
        (if limit_peaks { power(data, limit * 16.0) } else { level }) > limit
    }
}

#[cfg(test)] // only built when testing
mod tests {
    use super::*; // everything above

    #[test]
    fn loudness_and_header() {
        let quiet = [0u8; 640];
        let loud = 2000i16.to_le_bytes().repeat(320);
        assert!(!is_loud(&quiet) && is_loud(&loud));
        let file = wave(&quiet, 16000);
        assert_eq!(file.len(), 684);
        assert_eq!(&file[..4], b"RIFF");
    }

    #[test]
    fn a_steady_fan_stops_counting() {
        let fan = 600i16.to_le_bytes().repeat(320);
        let mut room = Room::default();
        assert!(room.loud(&fan, false));
        for _ in 0..160 {
            room.loud(&fan, false);
        }
        assert!(!room.loud(&fan, false));
    }
}
