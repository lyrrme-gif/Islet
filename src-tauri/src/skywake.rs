// Waits for "Hey Opensky", ported from Opensky's app/wake.js (MIT).
// It keeps as little sound as it can: the last moment of quiet, and the first two
// seconds after somebody starts to speak. Sound is 16 kHz, in blocks of 20 ms.
// The caller does the reading: `push` hands out a clip, `answered` takes the words.
// Not used by the engine yet.

use crate::skysound::{wave, Room}; // room level and WAV

const RATE: u32 = 16000; // samples each second
const SIZE: usize = 640; // bytes in one block
const LEAD: usize = 14; // quiet blocks kept from before
const ONSET: u32 = 4; // loud blocks that start a clip
const SHORTEST: usize = 36; // the phrase takes longer than this
const LONGEST: usize = 120; // read no more than this
const PAUSE: u32 = 6; // the shortest pause is read at once
const BREATH: u32 = 15; // after this much quiet, a long sound is over
const ENDING: u32 = 40; // the same for a short one
const PATIENCE: usize = 1000; // the bar should be listening by then

// A clip that is being read.
struct Reading {
    id: u32, // tells old answers apart
    parts: Vec<Vec<u8>>, // the clip and what came after
    later: u32, // loud blocks since it was handed out
}

// The phrase was heard; the sound waits for the bar.
struct Woken {
    parts: Vec<Vec<u8>>, // everything since the phrase
    more: bool, // something was said after it
    quiet: u32, // quiet blocks in a row
    converted: bool, // already at the bar's rate
}

/// The listener for the wake phrase.
#[derive(Default)]
pub struct Wake {
    room: Room, // stays the same between requests
    parts: Vec<Vec<u8>>, // the latest blocks
    reading: Option<Reading>,
    woken: Option<Woken>,
    active: bool, // somebody is speaking
    over: bool, // too long to be only the phrase
    loud: u32, // loud blocks in a row
    quiet: u32, // quiet blocks in a row
    sound: u32, // loud blocks in this clip
    count: u32, // readings handed out
}

// Keeps only the last `n` blocks.
fn keep_last(parts: &mut Vec<Vec<u8>>, n: usize) {
    let extra = parts.len().saturating_sub(n);
    parts.drain(..extra);
}

// The same sound at another rate, for a service that wants more samples.
fn resample(data: &[u8], to: u32) -> Vec<u8> {
    if to == RATE || data.len() < 2 {
        return data.to_vec();
    }
    let all: Vec<f64> = data.chunks_exact(2).map(|b| f64::from(i16::from_le_bytes([b[0], b[1]]))).collect();
    let last = all.len() - 1;
    let count = all.len() * to as usize / RATE as usize; // samples in the result
    (0..count)
        .flat_map(|i| {
            let place = (i * RATE as usize) as f64 / f64::from(to); // where it falls in the old sound
            let before = place.floor() as usize;
            let (a, b) = (all[before], all[(before + 1).min(last)]);
            ((a + (b - a) * (place - before as f64) + 0.5).floor() as i16).to_le_bytes() // in between
        })
        .collect()
}

impl Wake {
    /// Another program can use the microphone now, or the bar does.
    pub fn stop(&mut self) {
        self.reading = None; // its answer will be ignored
        self.woken = None;
        self.parts.clear();
        self.rest();
    }

    // Wait for somebody to start speaking.
    fn rest(&mut self) {
        self.active = false;
        self.over = false;
        self.loud = 0;
        self.quiet = 0;
        self.sound = 0;
        keep_last(&mut self.parts, LEAD);
    }

    /// Takes a block. Gives back (number, WAV) when a clip should be read.
    pub fn push(&mut self, data: &[u8]) -> Option<(u32, Vec<u8>)> {
        if data.len() != SIZE {
            return None;
        }
        if self.woken.is_some() {
            self.keep(data);
            return None;
        }
        let loud = self.room.loud(data, !self.active);
        if let Some(reading) = &mut self.reading {
            reading.parts.push(data.to_vec());
            reading.later += u32::from(loud);
        }
        self.parts.push(data.to_vec());
        self.loud = if loud { self.loud + 1 } else { 0 };
        if !self.active {
            keep_last(&mut self.parts, LEAD);
            if self.loud >= ONSET {
                self.active = true;
                self.sound = ONSET;
            }
            return None;
        }
        self.sound += u32::from(loud);
        self.quiet = if loud { 0 } else { self.quiet + 1 };
        if self.quiet >= if self.over || self.sound > 30 { BREATH } else { ENDING } {
            self.rest();
            return None;
        }
        // The phrase comes first. What follows is none of our business.
        if self.over {
            keep_last(&mut self.parts, LEAD);
            return None;
        }
        if self.reading.is_some() {
            return None;
        }
        let long = self.parts.len() >= LONGEST;
        if !long && !(self.quiet == PAUSE && self.parts.len() >= SHORTEST) {
            return None;
        }
        self.over = long;
        self.count += 1;
        let clip: Vec<u8> = self.parts.iter().take(LONGEST).flatten().copied().collect();
        self.reading = Some(Reading { id: self.count, parts: self.parts.clone(), later: 0 });
        Some((self.count, wave(&clip, RATE)))
    }

    /// The words after "Hey Opensky", or None if something else was said.
    /// True means: open the bar now.
    pub fn answered(&mut self, id: u32, words: Option<&str>) -> bool {
        if self.reading.as_ref().is_none_or(|r| r.id != id) {
            return false; // an old answer
        }
        let Some(reading) = self.reading.take() else { return false };
        let Some(words) = words else { return false };
        // "Open Chrome" in the same breath is the request, so hold on to all of it.
        let more = !words.is_empty() || reading.later >= ONSET;
        self.woken = Some(Woken { parts: reading.parts, more, quiet: self.quiet, converted: false });
        self.rest();
        true
    }

    // Holds sound until the bar listens.
    fn keep(&mut self, data: &[u8]) {
        let loud = self.room.loud(data, false);
        self.loud = if loud { self.loud + 1 } else { 0 };
        let Some(woken) = &mut self.woken else { return };
        woken.parts.push(data.to_vec());
        woken.quiet = if loud { 0 } else { woken.quiet + 1 };
        if self.loud >= ONSET {
            woken.more = true;
        }
        if woken.parts.len() > PATIENCE {
            self.stop(); // nobody is coming
        }
    }

    /// The bar listens now and hears `bytes` at rate `to`. Gives back what it
    /// should hear: everything since the phrase, or nothing until that is clear.
    pub fn follow(&mut self, bytes: &[u8], to: u32) -> Vec<Vec<u8>> {
        let Some(woken) = &mut self.woken else { return vec![bytes.to_vec()] };
        if !woken.converted {
            woken.converted = true;
            let all: Vec<u8> = woken.parts.concat();
            let block = (to / 25) as usize; // 20 ms in bytes
            woken.parts = resample(&all, to).chunks_exact(block.max(2)).map(<[u8]>::to_vec).collect();
        }
        self.keep(bytes);
        let Some(woken) = &self.woken else { return vec![bytes.to_vec()] };
        if woken.more {
            let parts = woken.parts.clone();
            self.stop();
            return parts;
        }
        if woken.quiet >= ENDING {
            self.stop();
        }
        Vec::new()
    }
}

#[cfg(test)] // only built when testing
mod tests {
    use super::*; // everything above

    #[test]
    fn hands_out_a_clip_and_wakes() {
        let (loud, quiet) = (3000i16.to_le_bytes().repeat(320), vec![0u8; SIZE]);
        let mut wake = Wake::default();
        for _ in 0..40 {
            assert!(wake.push(&loud).is_none()); // still speaking
        }
        let clip = (0..PAUSE).find_map(|_| wake.push(&quiet)).expect("a clip after the pause");
        assert!(!wake.answered(clip.0 + 1, Some(""))); // wrong number
        assert!(wake.answered(clip.0, Some("open chrome")));
        assert!(wake.follow(&quiet, RATE).len() > 40); // the whole request
        assert_eq!(wake.follow(&quiet, RATE).len(), 1); // then normal sound
    }

    #[test]
    fn resampling_changes_the_length() {
        assert_eq!(resample(&[0u8; 640], 24000).len(), 960);
    }
}
