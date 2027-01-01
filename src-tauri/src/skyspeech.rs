// Deciding when somebody started and stopped speaking: the Speech class of app/speech.js (MIT).
// Sound comes in as 20 ms blocks (16-bit mono). The original waits for Whisper inside itself;
// here it hands out "events" (read this clip, send this request) and is told the answers.
// Not used by the engine yet. Left out: cancelling by signal and remembering the language
// (both belong to the caller), and the original tests that need the whole app.

use crate::skysound::{power, wave, Room, AUDIBLE}; // measuring sound

const THINKING_BLOCKS: u32 = 60; // how long somebody can think mid-sentence
const ONSET_BLOCKS: u32 = 4; // loud blocks that start a clip
const PREVIEW_BLOCKS: u32 = 15; // blocks between early guesses
const GUESS_BLOCKS: usize = 1500; // past this, wait for the end instead of guessing
const LONGEST_BLOCKS: usize = 6000; // the longest clip
const BRIEF_BLOCKS: u32 = 15; // less sound than this, without words, was not speech
const SLOW: f64 = 600.0; // milliseconds: a computer this slow has no time to spare
const WORD_BLOCKS: u32 = 8; // longer than a loud key
const NOISE_ANSWERS: u32 = 3; // this many answers without words means a noise that goes on

/// One request to turn sound into words, and its answer.
#[derive(Clone, Debug, Default)]
pub struct Job {
    pub id: u64,                    // which request
    pub last: bool,                 // no second try after this one
    pub stale: bool,                // more sound came after it was asked
    pub settled: bool,              // the answer is in
    pub text: Option<String>,       // the words
    pub failed: bool,               // reading failed
    pub timed_out: bool,            // it failed because it took too long
    pub uncertain: bool,            // words were heard but their language was unclear
    pub brief: bool,                // the clip had hardly any sound
    blocks: u32,                    // how much of the clip was read
}

impl Job {
    // Did it give words?
    fn has_text(&self) -> bool {
        self.text.as_deref().is_some_and(|t| !t.is_empty())
    }
}

/// What the caller has to do next.
#[derive(Debug)]
pub enum Event {
    Start,                                              // a new request begins
    Prepare,                                            // direct audio: take the picture of the screen now
    Read { id: u64, audio: Vec<u8> },                   // turn this WAV file into words, then call answered()
    Cancel(u64),                                        // that reading is no longer wanted
    Partial(String),                                    // words so far, to show
    Submit { audio: Vec<u8>, job: Option<Job> },        // the request is complete
    Finished(Job),                                      // the answer for a request that was submitted unfinished
}

/// What to do with a submitted clip once its reading is finished.
#[derive(Debug, PartialEq)]
pub enum Verdict {
    Use(Option<String>), // these words
    Fail,                // report the failure
    ReadAgain,           // try reading the sound once more
}

/// The original's transcript(): one more try, unless that could change the instruction.
pub fn verdict(job: &Job) -> Verdict {
    // A timed-out clip used the whole budget, and words in doubt could be heard differently.
    if job.failed && (job.last || job.uncertain || job.timed_out) {
        return Verdict::Fail;
    }
    if job.has_text() || job.last || job.uncertain {
        return Verdict::Use(job.text.clone());
    }
    Verdict::ReadAgain
}

// A clip that ended while an earlier request was still under way.
struct Late {
    audio: Vec<u8>, // the whole clip
    job: Job,       // its reading
    wordless: bool, // it had no words when it ended
}

pub struct Speech {
    room: Room,                  // learns how loud the room is
    rate: u32,                   // samples each second
    pause_blocks: u32,           // the shortest pause that can end a request
    local: bool,                 // words are made on this computer
    complete: fn(&str) -> bool,  // is this a whole built-in command? Must not act.
    pub working: bool,           // is an earlier request still under way?
    pub can_preview: bool,       // may early guesses be made?
    took: Option<f64>,           // milliseconds the last reading needed
    next_id: u64,                // for numbering requests
    pending: Option<Job>,        // the reading of the current clip
    partial: Option<(u64, u32)>, // the early guess: its number and length
    late: Vec<Late>,             // ended clips waiting for words
    sent: Vec<Job>,              // submitted before their answer came
    events: Vec<Event>,          // what the caller has to do
    silent: Vec<u64>,            // readings answered at once: there was no sound in them
    // Everything below belongs to the clip being spoken now.
    parts: Vec<Vec<u8>>,  // its blocks
    active: bool,         // somebody is speaking
    held: bool,           // wait for words before stopping the earlier request
    overflow: bool,       // the longest clip was sent while somebody still talked
    skip_previews: bool,  // no more early guesses for this clip
    loud: u32,            // loud blocks in a row
    quiet: u32,           // quiet blocks in a row
    attempts: u32,        // early readings made at a pause
    partial_blocks: u32,  // blocks since the last guess
    sound: u32,           // loud blocks in all
    blocks: u32,          // how long the clip is
    steady: u32,          // where its last long sound was
    checked: u32,         // how much was read without finding words
    noises: u32,          // how often
    limit: f64,           // the room's limit when the clip started
}

impl Speech {
    /// `rate` is the microphone's samples each second.
    pub fn new(rate: u32) -> Self {
        Speech {
            room: Room::default(), rate, pause_blocks: THINKING_BLOCKS, local: false, complete: |_| false,
            working: false, can_preview: true, took: None, next_id: 0, pending: None, partial: None,
            late: Vec::new(), sent: Vec::new(), events: Vec::new(), silent: Vec::new(), parts: Vec::new(),
            active: false, held: false, overflow: false, skip_previews: false, loud: 0, quiet: 0,
            attempts: 0, partial_blocks: 0, sound: 0, blocks: 0, steady: 0, checked: 0, noises: 0, limit: AUDIBLE,
        }
    }

    /// Words are made on this computer, so a shorter pause can end a whole command.
    /// A longer pause before the clip ends (an answer with a number needs it).
    pub fn set_pause_blocks(&mut self, blocks: u32) {
        self.pause_blocks = blocks; // 20 ms each
    }

    /// Is this block of sound louder than the room?
    pub fn loud(&mut self, data: &[u8]) -> bool {
        self.room.loud(data, false) // also learns the room
    }

    pub fn use_local_transcription(&mut self, complete: fn(&str) -> bool) {
        self.pause_blocks = 13;
        self.local = true;
        self.complete = complete;
    }

    /// A sound during a request could be a door or a new instruction: no new step starts yet.
    pub fn unclear(&self) -> bool {
        self.undecided() || self.late.iter().any(|clip| !clip.wordless)
    }

    fn undecided(&self) -> bool {
        self.held && !self.wordless()
    }

    // No words in it so far, and nothing since then that could be one.
    fn wordless(&self) -> bool {
        self.noises >= NOISE_ANSWERS || (self.noises > 0 && self.steady < self.checked)
    }

    // Whether there is time to read words while they are still being said.
    fn quick(&self) -> bool {
        let every = f64::from(PREVIEW_BLOCKS * 20); // milliseconds between guesses
        !self.took.is_some_and(|took| took >= every) && self.can_preview
    }

    /// The next 20 ms of sound. Gives what the caller has to do.
    pub fn push(&mut self, data: &[u8]) -> Vec<Event> {
        if data.len() == (self.rate / 25) as usize {
            self.take(data);
        }
        self.finish()
    }

    /// The words (or the failure) for a Read event. `took` is the milliseconds it needed,
    /// without any extra wait for a second language. `timed_out` only counts with an error.
    pub fn answered(&mut self, id: u64, result: Result<String, bool>, uncertain: bool, took: f64) -> Vec<Event> {
        let known = self.partial.is_some_and(|p| p.0 == id)
            || self.pending.as_ref().is_some_and(|j| j.id == id)
            || self.late.iter().any(|c| c.job.id == id)
            || self.sent.iter().any(|j| j.id == id);
        if known {
            if result.is_ok() {
                self.took = Some(took);
            }
            let result = result.map(|text| text.trim().to_string());
            self.settle_answer(id, result, uncertain);
        }
        self.finish()
    }

    /// Forget the clip being spoken and every clip that waits.
    pub fn reset(&mut self) -> Vec<Event> {
        self.restart();
        self.finish()
    }

    // Answer the readings that had no sound, then hand out the events.
    fn finish(&mut self) -> Vec<Event> {
        while !self.silent.is_empty() {
            let id = self.silent.remove(0);
            self.settle_answer(id, Ok(String::new()), false);
        }
        std::mem::take(&mut self.events)
    }

    // An answer arrived for one of our readings.
    fn settle_answer(&mut self, id: u64, result: Result<String, bool>, uncertain: bool) {
        if let Some((partial, blocks)) = self.partial {
            if partial == id {
                // An early guess: failures are ignored.
                if let Ok(text) = result {
                    self.heard(!text.is_empty() || uncertain, blocks);
                    if !text.is_empty() {
                        self.events.push(Event::Partial(text));
                    }
                }
                self.partial = None;
                return;
            }
        }
        let fill = |job: &mut Job| {
            job.settled = true;
            job.uncertain = uncertain;
            match &result {
                Ok(text) => job.text = Some(text.clone()),
                Err(timed_out) => {
                    job.failed = true;
                    job.timed_out = *timed_out;
                }
            }
        };
        if let Some(job) = self.pending.as_mut().filter(|j| j.id == id) {
            fill(job);
            let (failed, speech, blocks) = (job.failed, job.has_text() || uncertain, job.blocks);
            if !failed {
                self.heard(speech, blocks);
            }
            self.decide();
        } else if let Some(clip) = self.late.iter_mut().find(|c| c.job.id == id) {
            fill(&mut clip.job);
        } else if let Some(at) = self.sent.iter().position(|j| j.id == id) {
            let mut job = self.sent.remove(at);
            fill(&mut job);
            self.events.push(Event::Finished(job));
        }
        self.arrive(id);
    }

    // Stop wanting the reading of the current clip.
    fn discard_transcript(&mut self) {
        if let Some(job) = self.pending.take() {
            if !job.settled {
                self.events.push(Event::Cancel(job.id));
            }
        }
    }

    // Clips wait in the order spoken. Drop the oldest `count`.
    fn discard_late(&mut self, count: usize) {
        let count = count.min(self.late.len());
        let old: Vec<Late> = self.late.drain(..count).collect();
        for clip in old {
            if !clip.job.settled {
                self.events.push(Event::Cancel(clip.job.id));
            }
        }
    }

    fn discard_partial(&mut self) {
        if let Some((id, _)) = self.partial.take() {
            // The server may go on working. Leave the rest of this clip to the final reading.
            self.skip_previews = true;
            self.events.push(Event::Cancel(id));
        }
    }

    // Ask for the words of what was said so far. Gives the request's number.
    fn read(&mut self) -> u64 {
        self.next_id += 1;
        let id = self.next_id;
        if self.sound == 0 {
            self.silent.push(id); // Whisper can make up words for a room: do not ask
        } else {
            let audio = wave(&self.parts.concat(), self.rate);
            self.events.push(Event::Read { id, audio });
        }
        id
    }

    fn start_partial(&mut self) {
        if !self.local || self.parts.len() < 12 {
            return;
        }
        // Work under way waits for this one, so then it is worth the time anywhere.
        if !self.undecided() && (self.skip_previews || self.parts.len() > 150 || !self.quick()) {
            return;
        }
        let id = self.read();
        self.partial = Some((id, self.blocks));
    }

    // Read what was said so far. `last` means there is no second try.
    fn hear(&mut self, last: bool) {
        let id = self.read();
        self.pending = Some(Job { id, last, blocks: self.blocks, ..Job::default() });
    }

    // A reading of `blocks` blocks found words, or did not.
    fn heard(&mut self, speech: bool, blocks: u32) {
        if !self.held {
            return;
        }
        // A command held back because its language was unclear is still speech.
        if !speech {
            if self.undecided() {
                self.noises += 1;
            }
            self.checked = self.checked.max(blocks);
            return;
        }
        self.held = false;
        self.interject(usize::MAX);
    }

    // The new instruction takes over. The person may still be speaking, so this clip stays as it is.
    fn interject(&mut self, older: usize) {
        self.discard_late(older);
        self.events.push(Event::Start);
    }

    // A late clip has its answer. If reading failed, it could have been "stop".
    fn arrive(&mut self, id: u64) {
        let Some(index) = self.late.iter().position(|c| c.job.id == id && c.job.settled) else { return };
        let clip = self.late.remove(index);
        if !clip.job.has_text() && !clip.job.failed && !clip.job.uncertain {
            return; // only noise
        }
        // Only earlier clips are replaced. The next one may still be "stop".
        self.interject(index);
        self.events.push(Event::Submit { audio: clip.audio, job: Some(clip.job) });
    }

    // The shortest pause is over. A whole command ends the request; else give more time.
    fn decide(&mut self) {
        if self.quiet < self.pause_blocks || self.loud > 0 {
            return;
        }
        let Some(job) = &self.pending else {
            if self.parts.len() <= GUESS_BLOCKS {
                self.hear(true);
            }
            return;
        };
        if !job.settled || job.stale {
            return;
        }
        if job.has_text() {
            let whole = (self.complete)(job.text.as_deref().unwrap_or(""));
            if whole {
                self.end();
            }
        } else if job.last || job.timed_out {
            self.end();
        } else if !job.uncertain {
            self.hear(true);
        }
    }

    // The clip is over.
    fn end(&mut self) {
        if self.pending.as_ref().is_some_and(|j| j.stale) {
            self.discard_transcript();
        }
        let (held, wordless) = (self.held, self.wordless());
        if held && self.pending.is_none() {
            self.hear(true);
        }
        let mut job = self.pending.take(); // the submitted turn now owns its reading
        let audio = wave(&self.parts.concat(), self.rate);
        if let Some(job) = job.as_mut() {
            job.brief = self.sound < BRIEF_BLOCKS;
        }
        self.clear();
        if held {
            let job = job.expect("a held clip is always being read");
            let (id, settled) = (job.id, job.settled);
            self.late.push(Late { audio, job, wordless });
            if settled {
                self.arrive(id);
            }
            return;
        }
        // Local reading may never need a picture, so only direct audio prepares it here.
        if !self.local {
            self.events.push(Event::Prepare);
        }
        if let Some(job) = job.as_ref().filter(|j| !j.settled) {
            self.sent.push(job.clone()); // remember it until its answer comes
        }
        self.events.push(Event::Submit { audio, job });
    }

    fn restart(&mut self) {
        self.clear();
        self.discard_late(usize::MAX);
        // What is said until the next pause belongs to a clip that was cut for length.
        self.overflow = false;
    }

    fn clear(&mut self) {
        self.discard_transcript();
        self.discard_partial();
        self.held = false;
        self.blocks = 0;
        self.steady = 0;
        self.checked = 0;
        self.noises = 0;
        self.partial_blocks = 0;
        self.sound = 0;
        self.skip_previews = false;
        self.attempts = 0;
        self.parts.clear();
        self.loud = 0;
        self.quiet = 0;
        self.active = false;
    }

    // A noisy room starts a clip before anyone knows it is the room. Then keep only what
    // stands out from it, and a moment before that, so a soft first word stays.
    fn settle(&mut self) {
        let previous = self.limit;
        self.limit = self.room.limit;
        // If the room was too quiet to start the clip, keep its opening words.
        if self.room.floor <= previous {
            return;
        }
        let stands_out = self.room.floor * 4.0;
        let clear: Vec<bool> = self.parts.iter().map(|data| power(data, f64::INFINITY) > stands_out).collect();
        let first = clear.windows(2).position(|pair| pair[0] && pair[1]);
        let from = match first {
            Some(first) => first.saturating_sub(14),
            None => self.parts.len().saturating_sub(14),
        };
        self.parts.drain(..from);
        self.sound = if first.is_some() { clear.iter().filter(|loud| **loud).count() as u32 } else { 0 };
    }

    // Keep only the newest `keep` blocks.
    fn keep_last(&mut self, keep: usize) {
        let extra = self.parts.len().saturating_sub(keep);
        self.parts.drain(..extra);
    }

    fn take(&mut self, data: &[u8]) {
        let loud = self.room.loud(data, !self.active && self.local);
        self.parts.push(data.to_vec());
        if self.overflow {
            self.keep_last(14);
            self.quiet = if loud { 0 } else { self.quiet + 1 };
            if self.quiet < THINKING_BLOCKS {
                return;
            }
            self.overflow = false;
            self.quiet = 0;
        } else if !self.active {
            if self.parts.len() > 14 {
                self.parts.remove(0);
            }
            self.loud = if loud { self.loud + 1 } else { 0 };
            if self.loud >= ONSET_BLOCKS {
                let prefix = std::mem::take(&mut self.parts);
                // Work can end while its last interruption is still being read.
                let held = self.local && (self.working || !self.late.is_empty());
                if !held {
                    self.restart();
                    self.events.push(Event::Start);
                }
                self.held = held;
                self.parts = prefix;
                self.active = true;
                self.blocks = ONSET_BLOCKS;
                self.partial_blocks = 0;
                self.sound = ONSET_BLOCKS;
                self.limit = self.room.limit;
            }
        } else {
            self.talk(loud);
        }
    }

    // A block while somebody is speaking.
    fn talk(&mut self, loud: bool) {
        if self.room.limit > 2.0 * self.limit {
            self.settle();
        }
        self.loud = if loud { self.loud + 1 } else { 0 };
        self.blocks += 1;
        if self.loud >= WORD_BLOCKS {
            self.steady = self.blocks;
        }
        if loud {
            self.sound += 1;
        }
        let limit = if self.local { THINKING_BLOCKS } else { self.pause_blocks };
        // Brief noises in a pause are ignored, but not near its end: that may be the next word.
        let talking = loud
            && (self.quiet < self.pause_blocks || self.loud >= ONSET_BLOCKS || self.quiet >= limit.saturating_sub(ONSET_BLOCKS));
        if talking {
            self.discard_transcript();
        } else if loud {
            if let Some(job) = self.pending.as_mut() {
                job.stale = true;
            }
        }
        if !loud && !self.undecided() {
            self.discard_partial();
        }
        if talking && self.partial.is_none() {
            self.partial_blocks += 1;
            // Find out sooner whether to stop the work under way.
            let enough = if self.undecided() && self.quick() { 8 } else { PREVIEW_BLOCKS };
            // Half a word often reads as none, and a slow computer has no time for that.
            let cut = self.loud >= WORD_BLOCKS && self.took.is_some_and(|took| took > SLOW);
            if self.partial_blocks >= enough && !cut {
                self.partial_blocks = 0;
                self.start_partial();
            }
        }
        self.quiet = if talking { 0 } else { self.quiet + 1 };
        // Only local reading starts early. Every action waits for the end of speech.
        let most = if self.took.is_some_and(|took| took > SLOW) { 1 } else if self.undecided() { u32::MAX } else { 2 };
        if self.local
            && self.quiet == self.pause_blocks - 7
            && (self.undecided() || self.parts.len() <= 150)
            && self.attempts < most
        {
            self.attempts += 1;
            self.hear(false);
        }
        let paused = !loud && self.quiet >= limit;
        if paused || self.parts.len() >= LONGEST_BLOCKS {
            self.end();
            self.overflow = !paused;
        } else if self.local {
            self.decide();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*; // the code above

    // One 20 ms block at 24000 samples a second, all at the same level.
    fn block(level: i16) -> Vec<u8> {
        level.to_le_bytes().repeat(480)
    }

    // Push `count` blocks and collect what comes out.
    fn push(speech: &mut Speech, level: i16, count: usize) -> Vec<Event> {
        (0..count).flat_map(|_| speech.push(&block(level))).collect()
    }

    #[test]
    fn direct_audio_is_sent_after_a_pause() {
        let mut speech = Speech::new(24000);
        let start = push(&mut speech, 3000, 10);
        assert!(matches!(start[..], [Event::Start]));
        assert!(push(&mut speech, 0, 59).is_empty()); // still thinking
        let done = push(&mut speech, 0, 1);
        assert!(matches!(done[..], [Event::Prepare, Event::Submit { job: None, .. }]));
    }

    #[test]
    fn a_whole_command_ends_at_the_short_pause() {
        let mut speech = Speech::new(24000);
        speech.use_local_transcription(|text| text == "stop");
        push(&mut speech, 3000, 10);
        let asked = push(&mut speech, 0, 6);
        let Some(Event::Read { id, .. }) = asked.into_iter().find(|e| matches!(e, Event::Read { .. })) else { panic!("no reading") };
        assert!(speech.answered(id, Ok(" stop ".into()), false, 100.0).is_empty()); // pause not long enough yet
        let done = push(&mut speech, 0, 7);
        assert!(done.iter().any(|e| matches!(e, Event::Submit { job: Some(job), .. } if job.text.as_deref() == Some("stop"))));
    }

    #[test]
    fn a_noise_does_not_stop_the_work_under_way() {
        let mut speech = Speech::new(24000);
        speech.use_local_transcription(|_| false);
        speech.working = true;
        let mut events = push(&mut speech, 3000, 6); // a knock: held, so no Start
        events.extend(push(&mut speech, 0, 60));
        assert!(!events.iter().any(|e| matches!(e, Event::Start)));
        let ids: Vec<u64> = events.iter().filter_map(|e| if let Event::Read { id, .. } = e { Some(*id) } else { None }).collect();
        let after: Vec<Event> = ids.into_iter().flat_map(|id| speech.answered(id, Ok(String::new()), false, 100.0)).collect();
        assert!(!after.iter().any(|e| matches!(e, Event::Start | Event::Submit { .. })));
        assert!(!speech.unclear());
    }

    #[test]
    fn words_during_work_take_over() {
        let mut speech = Speech::new(24000);
        speech.use_local_transcription(|_| false);
        speech.working = true;
        let events = push(&mut speech, 3000, 30);
        let Some(Event::Read { id, .. }) = events.into_iter().find(|e| matches!(e, Event::Read { .. })) else { panic!("no guess") };
        let after = speech.answered(id, Ok("open the mail".into()), false, 100.0);
        assert!(matches!(after[..], [Event::Start, Event::Partial(_)]));
    }

    #[test]
    fn one_more_try_only_when_it_is_safe() {
        let empty = Job { settled: true, ..Job::default() };
        assert_eq!(verdict(&empty), Verdict::ReadAgain);
        assert_eq!(verdict(&Job { failed: true, timed_out: true, ..Job::default() }), Verdict::Fail);
        assert_eq!(verdict(&Job { text: Some("yes".into()), ..Job::default() }), Verdict::Use(Some("yes".into())));
    }
}
