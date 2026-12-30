// dictate.ts: DICTATION, the page side (task 142). Rust (dictation.rs) watches the dictation key and says "start", "handsfree", "stop" or "cancel". Here the microphone is recorded, turned into words (the same Whisper service as the voice commands) and handed back to Rust, which writes them into the app.

// invoke = call a Rust command; listen = hear the events Rust pushes.
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
// The settings.
import { getSetting, onSettingChange } from "./settingsStore";
// The subtitles show live words and problems.
import { showSubtitle, clearSubtitle } from "./subtitles";
// Dictating / Writing on the island.
import { showVoiceStatus, hideVoiceStatus, showVoiceWords, followMic, type VoiceStatus } from "./popups/voiceStatus";
// History and statistics.
import { recordDictation } from "./dictationLog";
// Shared with the voice commands.
import { blobToBase64, micMessage, liveWords } from "./voice";

// The recording that runs now: the recorder (arrives when the microphone is open) and its pieces of sound.
type Take = { ready: Promise<MediaRecorder>; chunks: Blob[]; label: number; shown: boolean; live: () => void; meter: () => void; started: number };
// Null = not recording.
let take: Take | null = null;

// Is a switch on?
const on = (id: string) => getSetting(id) !== "off";
// A status on the island, when the switch allows it (errors are shown either way).
function status(kind: VoiceStatus): void {
  if (on("dictationStatus")) showVoiceStatus(kind);
}

// Sound to words with the chosen speech service.
async function transcribe(sound: Blob): Promise<string> {
  return invoke<string>("engine_transcribe", { audioBase64: await blobToBase64(sound), mime: sound.type, service: String(getSetting("voiceService")) });
}

// Live words (optional): show what was said so far, on the pill or else as a subtitle.
function watchLive(mine: Take): void {
  mine.live = liveWords(
    () => (mine.chunks.length ? new Blob(mine.chunks, { type: mine.chunks[0].type || "audio/webm" }) : null),
    (words) => {
      if (take !== mine) return; // that recording is over
      mine.shown = true;
      if (!showVoiceWords(words)) showSubtitle(words, true);
    },
    3000,
    40,
  );
}

// Stop the timers of a recording.
function stopTimers(mine: Take): void {
  window.clearTimeout(mine.label);
  mine.live();
  mine.meter();
}

// Start recording.
function begin(): void {
  if (take) return;
  const chunks: Blob[] = [];
  // Open the microphone; a low bit rate is plenty for speech and keeps long takes small.
  const ready = navigator.mediaDevices.getUserMedia({ audio: true }).then((stream) => {
    const recorder = new MediaRecorder(stream, { audioBitsPerSecond: 32000 });
    recorder.ondataavailable = (e) => {
      if (e.data.size > 0) chunks.push(e.data);
    };
    // A piece every second, so the live words have something to read.
    recorder.start(1000);
    // The lights follow your voice (not when the take is already over).
    if (take === mine) mine.meter = followMic(stream);
    return recorder;
  });
  const mine: Take = { ready, chunks, label: 0, shown: false, live: () => {}, meter: () => {}, started: Date.now() };
  take = mine;
  // The label waits a moment, so a quick Alt+Tab never flashes it.
  mine.label = window.setTimeout(() => status("dictating"), 400);
  if (getSetting("dictationLive") === "on") watchLive(mine);
  // A blocked or missing microphone: say why.
  ready.catch((error) => {
    if (take === mine) take = null;
    stopTimers(mine);
    hideVoiceStatus("dictating", "handsfree");
    showSubtitle(micMessage(error));
  });
}

// Stop the microphone and give back the sound.
async function close(mine: Take): Promise<Blob> {
  const recorder = await mine.ready;
  // Wait for the last piece.
  const stopped = new Promise<void>((resolve) => (recorder.onstop = () => resolve()));
  recorder.stop();
  await stopped;
  // Give the microphone back to Windows.
  recorder.stream.getTracks().forEach((track) => track.stop());
  return new Blob(mine.chunks, { type: recorder.mimeType || "audio/webm" });
}

// Throw the recording away.
function cancel(): void {
  const mine = take;
  if (!mine) return;
  take = null;
  stopTimers(mine);
  // Only take away our own status and live words, not another subtitle.
  hideVoiceStatus("dictating", "handsfree");
  if (mine.shown) clearSubtitle();
  close(mine).catch(() => {});
}

// Finish: sound to words, words into the app.
async function finish(): Promise<void> {
  const mine = take;
  if (!mine) return;
  // Free at once, so the next dictation can start while this one is written.
  take = null;
  stopTimers(mine);
  const seconds = (Date.now() - mine.started) / 1000;
  hideVoiceStatus("dictating", "handsfree");
  status("writing");
  try {
    const sound = await close(mine);
    const text = await transcribe(sound);
    // The clean-up uses the same provider and model as the engine.
    const provider = String(getSetting("engineProvider"));
    const [outcome, words] = await invoke<[string, string]>("dictation_write", { text, polish: on("dictationPolish"), corrections: on("dictationCorrections"), lists: on("dictationLists"), keepClipboard: on("dictationKeepClipboard"), pasteAnywhere: getSetting("dictationIfMoved") === "paste", provider, model: String(getSetting("engineModel_" + provider)) });
    recordDictation(words, seconds);
    // Written: the words themselves are the answer. Copied: explain why.
    // The finished sentence takes the place of the live words.
    if (mine.shown) showVoiceWords(words, true);
    hideVoiceStatus("writing");
    if (outcome === "copied") showSubtitle("You changed window: the words are in the Clipboard tab.");
    else clearSubtitle();
  } catch (error) {
    hideVoiceStatus("writing");
    showSubtitle(typeof error === "string" ? error : "Dictation failed.");
  }
}

// Start dictation. Called once from main.ts.
export function initDictation(): void {
  // Hear the key from Rust.
  listen<string>("dictation-state", (e) => {
    if (e.payload === "start") begin();
    else if (e.payload === "handsfree") {
      // The late "Dictating" label must not replace this one.
      if (take) window.clearTimeout(take.label);
      status("handsfree");
    }
    else if (e.payload === "stop") void finish();
    else cancel();
  }).catch(() => {});
  // Tell Rust which key, now and whenever the setting changes (no Rust in a browser test is fine).
  const apply = () => void invoke("dictation_set_key", { key: String(getSetting("dictationKey")), handsFree: on("dictationHandsFree"), esc: on("dictationEsc") }).catch(() => {});
  apply();
  onSettingChange((id) => {
    if (id === "dictationKey" || id === "dictationHandsFree" || id === "dictationEsc") apply();
  });
}
