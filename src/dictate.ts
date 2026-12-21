// dictate.ts: DICTATION, the page side (task 142). Rust (dictation.rs) watches the dictation key and says "start", "handsfree", "stop" or "cancel". Here the microphone is recorded, turned into words (the same Whisper service as the voice commands) and handed back to Rust, which writes them into the app.

// invoke = call a Rust command; listen = hear the events Rust pushes.
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
// The settings.
import { getSetting, onSettingChange } from "./settingsStore";
// The subtitles show what dictation is doing.
import { showSubtitle, clearSubtitle } from "./subtitles";
// Shared with the voice commands.
import { blobToBase64, micMessage } from "./voice";

// The recording that runs now: the recorder (arrives when the microphone is open) and its pieces of sound.
type Take = { ready: Promise<MediaRecorder>; chunks: Blob[]; label: number; shown: boolean };
// Null = not recording.
let take: Take | null = null;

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
    recorder.start();
    return recorder;
  });
  const mine: Take = { ready, chunks, label: 0, shown: false };
  take = mine;
  // The label waits a moment, so a quick Alt+Tab never flashes it.
  mine.label = window.setTimeout(() => {
    mine.shown = true;
    showSubtitle("Dictating\u2026", true);
  }, 400);
  // A blocked or missing microphone: say why.
  ready.catch((error) => {
    if (take === mine) take = null;
    window.clearTimeout(mine.label);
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
  window.clearTimeout(mine.label);
  // Only take away our own label, not another subtitle.
  if (mine.shown) clearSubtitle();
  close(mine).catch(() => {});
}

// Finish: sound to words, words into the app.
async function finish(): Promise<void> {
  const mine = take;
  if (!mine) return;
  // Free at once, so the next dictation can start while this one is written.
  take = null;
  window.clearTimeout(mine.label);
  showSubtitle("Writing\u2026", true);
  try {
    const sound = await close(mine);
    const text: string = await invoke("engine_transcribe", { audioBase64: await blobToBase64(sound), mime: sound.type, service: String(getSetting("voiceService")) });
    // The clean-up uses the same provider and model as the engine.
    const provider = String(getSetting("engineProvider"));
    const outcome: string = await invoke("dictation_write", { text, polish: getSetting("dictationPolish") !== "off", provider, model: String(getSetting("engineModel_" + provider)) });
    // Written: the words themselves are the answer. Copied: explain why.
    if (outcome === "copied") showSubtitle("You changed window: the words are in the Clipboard tab.");
    else clearSubtitle();
  } catch (error) {
    showSubtitle(typeof error === "string" ? error : "Dictation failed.");
  }
}

// Start dictation. Called once from main.ts.
export function initDictation(): void {
  // Hear the key from Rust.
  listen<string>("dictation-state", (e) => {
    if (e.payload === "start") begin();
    else if (e.payload === "handsfree") showSubtitle("Dictating hands-free. Tap the key to finish.", true);
    else if (e.payload === "stop") void finish();
    else cancel();
  }).catch(() => {});
  // Tell Rust which key, now and whenever the setting changes (no Rust in a browser test is fine).
  const apply = () => void invoke("dictation_set_key", { key: String(getSetting("dictationKey")) }).catch(() => {});
  apply();
  onSettingChange((id) => {
    if (id === "dictationKey") apply();
  });
}
