// voiceStatus.ts: LISTENING / THINKING ON THE ISLAND. While you talk (voice command or dictation) and while Islet works on it, the island shows a small glowing animation, one word, and (when there are words) what you said, word by word.

// The activity manager: who gets the island, and "my size changed".
import { registerActivity, showActivity, endActivity, updateActivity } from "../activities";
// The engine's events: an answer that arrives ends "Thinking".
import { onEngine } from "../engine";
// The subtitles, used instead when the person prefers them.
import { showSubtitle, clearSubtitle } from "../subtitles";
// The setting: island or subtitles.
import { getSetting } from "../settingsStore";
// Is the island open? An open island has no main pill, so it has no room for words.
import { state } from "../state";

// The five things that can be shown.
export type VoiceStatus = "listening" | "thinking" | "dictating" | "handsfree" | "writing";

// The word of each one.
const TEXT: Record<VoiceStatus, string> = {
  listening: "Listening", // a voice command is being recorded
  thinking: "Thinking", // the words are being worked on
  dictating: "Dictating", // dictation is being recorded
  handsfree: "Tap the key to finish", // hands-free dictation
  writing: "Writing", // dictation is being turned into text
};
// The ones where the microphone is open.
const HEARING: VoiceStatus[] = ["listening", "dictating", "handsfree"];
// The width of the pill without words, and with words (pixels).
const WIDTH = 236;
const WIDE = 420;
// The height of one line of spoken words (pixels), the same as in voiceStatus.css.
const LINE = 19;
// How long the final sentence stays readable before the pill may leave (milliseconds).
const HOLD_MS = 2200;

// The one shown now (null = none).
let current: VoiceStatus | null = null;
// True when it went to the subtitles instead of the island.
let asSubtitle = false;
// The spoken words on the pill now ("" = none), and whether they are the final sentence.
let spoken = "";
let isFinal = false;
// When the final sentence appeared (performance.now).
let finalAt = 0;
// A waiting "hide" (so the final sentence can be read). 0 = none.
let hideTimer = 0;
// When the microphone opened, and the timer that counts the seconds.
let since = 0;
let clockTimer = 0;

// The box on the island: the top row (lights, word, seconds) and under it the spoken words.
const box = document.createElement("div");
box.id = "voice-status"; // voiceStatus.css styles it
box.innerHTML = '<div class="vs-row"><span class="vs-anim" aria-hidden="true"><i></i><i></i><i></i><i></i><i></i></span><span class="vs-text" role="status"></span><span class="vs-clock" aria-hidden="true"></span></div><div class="vs-said"><p></p></div>';
const label = box.querySelector<HTMLElement>(".vs-text")!; // the word
const clock = box.querySelector<HTMLElement>(".vs-clock")!; // the seconds
const said = box.querySelector<HTMLElement>(".vs-said")!; // the window that shows the words
const line = said.querySelector<HTMLElement>("p")!; // the words themselves

// While the microphone is open the status is strong (60: above messages). While Islet thinks it is weaker (7), so the "done" chip and answer cards can take the island.
const priority = () => (current === "thinking" || current === "writing" ? 7 : 60);

// The small form for the side pill (the island is open, or something stronger took it): the same lights and word.
const sideBox = document.createElement("div");
sideBox.id = "voice-side"; // voiceStatus.css styles it
sideBox.innerHTML = '<span class="vs-anim" aria-hidden="true"><i></i><i></i><i></i><i></i><i></i></span><span class="vs-text" role="status"></span>';
const sideLabel = sideBox.querySelector<HTMLElement>(".vs-text")!; // its word
const pen = document.createElement("canvas").getContext("2d")!; // to measure words
function sideWidth(): number {
  pen.font = '600 12px system-ui, "Segoe UI", sans-serif'; // the same font as in voiceStatus.css
  return Math.ceil(pen.measureText(sideLabel.textContent ?? "").width) + 55; // 11 edge + 22 picture + 8 gap + word + 14 edge
}

// How many lines the spoken words need (never more than the limit: 2 while talking, 3 for the final sentence).
function lines(): number {
  pen.font = '500 14px system-ui, "Segoe UI", sans-serif'; // the same font as the words
  let count = 1; // at least one line
  let row = ""; // the line being filled
  for (const word of spoken.split(/\s+/)) {
    const next = row ? `${row} ${word}` : word; // the line with one more word
    if (row && pen.measureText(next).width > WIDE - 40) { // too wide: start a new line
      count++;
      row = word;
    } else row = next;
  }
  return Math.min(count, isFinal ? 3 : 2);
}

// The size of the main pill right now.
function size(): { width: number; height: number } {
  if (!spoken) return { width: WIDTH, height: 36 }; // just the top row
  return { width: WIDE, height: 36 + lines() * LINE + 12 }; // the row, the words and some room below
}

registerActivity({ id: "voice-status", priority, strong: true, side: { element: sideBox, width: sideWidth, tap: () => true }, waits: true, ms: null, element: box, size }); // tell the manager

// Put the words on the pill. Words that did not change stay; new ones fade in one after the other.
function paintWords(): void {
  const words = spoken ? spoken.split(/\s+/) : []; // the sentence in pieces
  let fresh = 0; // how many new ones so far (each waits a bit longer)
  words.forEach((word, index) => {
    const old = line.children[index] as HTMLElement | undefined; // the word that stands there now
    if (old && old.dataset.word === word) return; // the same word: leave it alone
    const span = document.createElement("span"); // a new word
    span.dataset.word = word;
    span.textContent = `${word} `;
    span.style.animationDelay = `${fresh++ * (isFinal ? 25 : 90)}ms`; // one after the other (the final sentence runs faster)
    if (old) old.replaceWith(span);
    else line.append(span);
  });
  while (line.children.length > words.length) line.lastElementChild!.remove(); // words that are gone
  box.dataset.words = spoken ? "true" : "false"; // the style shows or hides the words
  box.dataset.final = String(isFinal); // grey while talking, white when final
  said.style.height = spoken ? `${lines() * LINE}px` : "0px"; // the window over the words
}

// Forget the words.
function clearWords(): void {
  spoken = "";
  isFinal = false;
  line.replaceChildren();
  paintWords();
}

// Show what was said so far (final = the finished sentence). Gives back false when the pill cannot show it, so the caller can use a subtitle.
export function showVoiceWords(words: string, final = false): boolean {
  if (!current || asSubtitle || state.mode === "open") return false; // no main pill to write on
  if (HEARING.includes(current) === final) return false; // a late answer that belongs to an older recording
  if (final) {
    line.replaceChildren(); // the whole sentence is written again
    finalAt = performance.now(); // remember when, so it can be read
  }
  spoken = words.trim();
  isFinal = final;
  paintWords();
  updateActivity("voice-status"); // the pill grows to fit
  return true;
}

// Write the seconds since the microphone opened.
function tick(): void {
  const seconds = Math.floor((performance.now() - since) / 1000);
  clock.textContent = `${Math.floor(seconds / 60)}:${String(seconds % 60).padStart(2, "0")}`;
}

// Show one status (it replaces the one before).
export function showVoiceStatus(kind: VoiceStatus): void {
  window.clearTimeout(hideTimer); // a waiting "hide" belongs to the old status
  const hearing = HEARING.includes(kind); // is the microphone open now?
  const wasHearing = current !== null && HEARING.includes(current); // and before?
  // Words stay only when the same recording moves on to "Thinking" or "Writing".
  if (!(wasHearing && !hearing)) clearWords();
  if (hearing && !wasHearing) since = performance.now(); // a new recording starts counting
  window.clearInterval(clockTimer); // stop the old counting
  clock.textContent = "";
  if (hearing) {
    tick();
    clockTimer = window.setInterval(tick, 250);
  }
  current = kind; // remember it
  box.dataset.kind = kind; // the style picks the animation and colour
  label.textContent = TEXT[kind]; // the word
  sideBox.dataset.kind = kind; // the side pill follows
  sideLabel.textContent = TEXT[kind];
  asSubtitle = getSetting("voiceStatusPlace") === "subtitles"; // only when the person prefers subtitles (on an open island it is a side pill)
  if (asSubtitle) {
    endActivity("voice-status"); // nothing stays behind on the island
    showSubtitle(TEXT[kind], true); // say it as a subtitle
  } else showActivity("voice-status", null); // otherwise on the island, until hidden
}

// Take it away. With names given, only when one of those is showing (so an old job cannot hide a newer one).
export function hideVoiceStatus(...kinds: VoiceStatus[]): void {
  if (!current || (kinds.length && !kinds.includes(current))) return; // nothing to hide
  window.clearTimeout(hideTimer);
  const wait = isFinal && kinds.length ? finalAt + HOLD_MS - performance.now() : 0; // let the final sentence be read
  if (wait > 0) {
    hideTimer = window.setTimeout(() => hideVoiceStatus(...kinds), wait);
    return;
  }
  current = null; // none now
  window.clearInterval(clockTimer); // stop counting
  if (asSubtitle) clearSubtitle(); // take the subtitle away too
  asSubtitle = false; // forget that
  endActivity("voice-status"); // free the island
}

// Make the lights follow the real loudness of the microphone. Gives back a function that stops it.
export function followMic(stream: MediaStream): () => void {
  const audio = new AudioContext(); // the browser's sound measuring tool
  void audio.resume(); // wake it up in case the browser made it asleep
  const meter = audio.createAnalyser(); // reads the sound wave
  meter.fftSize = 256; // a short piece is enough
  audio.createMediaStreamSource(stream).connect(meter); // only listens, nothing is played
  const wave = new Uint8Array(meter.fftSize); // the piece of sound
  let level = 0; // the smoothed loudness, 0 to 1
  let frame = 0; // the running frame request
  const measure = () => {
    meter.getByteTimeDomainData(wave);
    const power = Math.sqrt(wave.reduce((sum, v) => sum + (v - 128) ** 2, 0) / wave.length) / 128; // how strong the wave is
    level += (Math.min(1, power * 7) - level) * 0.3; // glide, so the lights never twitch
    for (const part of [box, sideBox]) part.style.setProperty("--vs-level", level.toFixed(3));
    frame = requestAnimationFrame(measure);
  };
  for (const part of [box, sideBox]) part.dataset.live = "true"; // the style now uses the loudness
  measure();
  return () => {
    cancelAnimationFrame(frame);
    void audio.close();
    for (const part of [box, sideBox]) delete part.dataset.live;
  };
}

// Follow the engine: the first piece of the answer, its end or an error ends "Thinking". Called once from main.ts.
export function initVoiceStatus(): void {
  onEngine((event) => {
    if (event.kind === "tool" || current !== "thinking") return; // a tool that ran is not the end yet
    asSubtitle = false; // the answer or error now owns the subtitle box: do not wipe it
    hideVoiceStatus("thinking");
  });
}
