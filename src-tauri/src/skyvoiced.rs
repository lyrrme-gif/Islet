// Could there be a voice in this sound? Ported from Opensky's app/voiced.js (MIT).
// Voices repeat 80 to 400 times a second. Doors, coughs and keys do not.
// The sound is 16 kHz, 16-bit mono. Not used by the engine yet.

const SIZE: usize = 512; // 32 ms looked at in one go
const REACH: usize = 200; // the longest repeat searched for
const STEP: usize = 320; // move 20 ms each time

/// True when enough of the sound repeats like a voice.
pub fn voiced(data: &[u8]) -> bool {
    let all: Vec<f64> = data.chunks_exact(2).map(|b| f64::from(i16::from_le_bytes([b[0], b[1]]))).collect();
    let mut parts = Vec::new(); // (start, level, is it low-pitched)
    let mut at = 0;
    while at + SIZE + REACH <= all.len() {
        let (mut sum, mut change, mut last) = (0.0, 0.0, all[at]);
        for &now in &all[at + 1..at + SIZE] {
            sum += now * now; // how loud
            change += (now - last) * (now - last); // how fast it moves
            last = now;
        }
        // A high tone, such as cutlery, repeats as well.
        parts.push((at, sum / SIZE as f64, change < sum * 0.6));
        at += STEP;
    }
    let mut levels: Vec<f64> = parts.iter().map(|p| p.1).collect();
    levels.sort_by(f64::total_cmp);
    let room = levels.get(levels.len() / 10).copied().unwrap_or(0.0); // the quiet level
    let mut found = 0;
    for (at, level, low) in parts {
        if !low || level < (150.0f64 * 150.0).max(room * 2.5) {
            continue; // too quiet or too high
        }
        let half: Vec<f64> = all[at..at + SIZE + REACH].iter().step_by(2).copied().collect(); // every second sample
        for lag in 20..=REACH / 2 {
            let (mut both, mut one, mut other) = (0.0, 0.0, 0.0);
            for i in 0..SIZE / 2 {
                both += half[i] * half[i + lag]; // do the two places move together?
                one += half[i] * half[i];
                other += half[i + lag] * half[i + lag];
            }
            if both > 0.75 * f64::sqrt(one * other) {
                found += 1; // this part repeats
                if found == 4 {
                    return true; // the shortest word has more than twice as many
                }
                break;
            }
        }
    }
    false
}

#[cfg(test)] // only built when testing
mod tests {
    use super::*; // everything above

    // One second of a tone at `hz`.
    fn tone(hz: f64) -> Vec<u8> {
        (0..16000)
            .flat_map(|i| (((i as f64 * hz * std::f64::consts::TAU / 16000.0).sin() * 8000.0) as i16).to_le_bytes())
            .collect()
    }

    #[test]
    fn a_voice_pitch_counts_and_silence_does_not() {
        // The quiet start gives the room level a low value.
        let mut sound = vec![0u8; 16000];
        sound.extend(tone(150.0));
        assert!(voiced(&sound));
        assert!(!voiced(&[0u8; 32000]));
        let mut high = vec![0u8; 16000];
        high.extend(tone(3000.0));
        assert!(!voiced(&high));
    }
}
