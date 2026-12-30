// voice.ts: THE VOICE (task 103, step E4b). The user HOLDS the RIGHT CTRL key and talks; letting go sends the words to the engine. No text box anywhere: the only answer is what Islet does, plus subtitles at the bottom of the screen when it has to say something.
// How it works: Rust (ptt.rs) watches the key and sends "ptt-state". While the key is held we record the microphone here in the page (the browser part of the window can do that without any extra program). On release the recording goes to Rust (enginestt.rs), which turns it into words with a Whisper service, and the words go to the engine (engine.ts askEngine).
// The microphone is opened only while the key is held and closed again right after, so Windows' "microphone in use" light is on only while you talk.

// invoke = call a Rust command; listen = hear the events Rust pushes.
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
// The settings: read now and hear about changes.
import { getSetting, onSettingChange } from "./settingsStore";
// Ask the engine, and stop an answer that is still being written.
import { askEngine, cancelEngine } from "./engine";
// The subtitles: the only place where Islet "says" anything.
import { showSubtitle, clearSubtitle } from "./subtitles";
// Listening / Thinking on the island.
import { showVoiceStatus, hideVoiceStatus, showVoiceWords, followMic } from "./popups/voiceStatus";

// A hold shorter than this (milliseconds) is an accidental tap of the key, not a command: it is thrown away without a word.
const MIN_HOLD_MS = 400;
// A recording longer than this (milliseconds) is stopped by itself (a command is a few seconds; this also protects the key from being stuck).
const MAX_HOLD_MS = 30000;

// What the voice is doing right now: "idle" (nothing), "starting" (asking the microphone), "recording" (key held, sound being kept), "working" (turning the sound into words).
let phase: "idle" | "starting" | "recording" | "working" = "idle";
// True when the key came up while we were still "starting" (the microphone was not ready yet).
let released = false;
// The moment the key went down (milliseconds), to measure how long it was held.
let pressedAt = 0;
// The open microphone and the recorder that listens to it (null when closed).
let stream: MediaStream | null = null;
let recorder: MediaRecorder | null = null;
// The pieces of sound the recorder hands over while it runs.
let chunks: Blob[] = [];
// The timer that stops a too long recording.
let limitTimer = 0;
// Stops the lights that follow the microphone, and the live words.
let stopMeter = () => {};
let stopWords = () => {};

// Live words: every few seconds, turn what was said so far into words. One request at a time, at most "most" requests, and the first problem stops it (the final pass still runs).
export function liveWords(sound: () => Blob | null, show: (words: string) => void, everyMs: number, most: number): () => void {
  let busy = false; // a request is on its way
  let sent = 0; // how many we made
  let over = false; // stopped: late answers are thrown away
  const timer = window.setInterval(() => {
    const blob = sound(); // everything recorded so far
    if (busy || !blob) return;
    if (++sent >= most) window.clearInterval(timer); // this is the last one
    busy = true;
    blobToBase64(blob)
      .then((audioBase64) => invoke<string>("engine_transcribe", { audioBase64, mime: blob.type, service: String(getSetting("voiceService")), hint: true })) // hint = send app and song names
      .then((words) => {
        if (!over && words.trim()) show(words.trim());
      })
      .catch(() => window.clearInterval(timer)) // too many requests or no internet
      .finally(() => (busy = false));
  }, everyMs);
  return () => {
    over = true;
    window.clearInterval(timer);
  };
}

// Give the microphone back to Windows (the light goes off) and forget the recorder.
function closeMic(): void {
  // The lights and the live words stop with the microphone.
  stopMeter();
  stopWords();
  stopMeter = stopWords = () => {};
  // Stop every sound track of the open stream.
  stream?.getTracks().forEach((track) => track.stop());
  // Forget them.
  stream = null;
  recorder = null;
  // Stop the "too long" timer.
  if (limitTimer) window.clearTimeout(limitTimer);
  limitTimer = 0;
}

// Turn a Blob (the recording) into base64 text, the way Rust wants it (the part after the comma of a data address).
export function blobToBase64(blob: Blob): Promise<string> {
  // A promise = "the answer comes later".
  return new Promise((resolve, reject) => {
    // A reader that can turn a Blob into a data address.
    const reader = new FileReader();
    // Done: keep only what is after "base64,".
    reader.onload = () => resolve(String(reader.result).split(",")[1] ?? "");
    // Failed.
    reader.onerror = () => reject(new Error("Could not read the recording."));
    // Start reading.
    reader.readAsDataURL(blob);
  });
}

// A short plain sentence for a microphone problem.
export function micMessage(error: unknown): string {
  // The browser's error name tells what went wrong.
  const name = error instanceof DOMException ? error.name : "";
  // The user or Windows said no.
  if (name === "NotAllowedError" || name === "SecurityError") return "The microphone is blocked. Allow it in Windows Settings > Privacy > Microphone.";
  // No microphone at all.
  if (name === "NotFoundError") return "No microphone found.";
  // Anything else.
  return "The microphone did not start.";
}

// The key went down: open the microphone and start recording.
async function onDown(): Promise<void> {
  // One thing at a time: ignore a new press while we are busy.
  if (phase !== "idle") return;
  // New press: it is not released yet.
  phase = "starting";
  released = false;
  pressedAt = Date.now();
  // Talking over an answer: stop that answer first.
  cancelEngine().catch(() => {});
  // Take away an old answer, then show that we are listening.
  clearSubtitle();
  showVoiceStatus("listening");
  try {
    // Ask for the microphone (the first time Windows may ask the user; the answer is remembered).
    stream = await navigator.mediaDevices.getUserMedia({ audio: true });
    // Pick a sound format the browser can make and Whisper understands (webm is the usual one).
    const type = ["audio/webm;codecs=opus", "audio/webm", "audio/ogg;codecs=opus", "audio/mp4"].find((t) => MediaRecorder.isTypeSupported(t));
    // The recorder: it turns the microphone into small pieces of compressed sound.
    recorder = new MediaRecorder(stream, type ? { mimeType: type } : undefined);
    // Start with no pieces.
    chunks = [];
    // Keep every piece that arrives.
    recorder.ondataavailable = (e) => {
      if (e.data.size > 0) chunks.push(e.data);
    };
    // The key may have come up while the microphone was starting: then stop at once.
    if (released) {
      closeMic();
      phase = "idle";
      hideVoiceStatus("listening");
      return;
    }
    // Go.
    // A piece every second, so the live words have something to read.
    recorder.start(1000);
    phase = "recording";
    // The lights follow your voice.
    stopMeter = followMic(stream);
    // Your words on the pill while you talk (a setting; at most 8 extra requests).
    const kind = recorder.mimeType || "audio/webm";
    if (getSetting("voiceLiveWords") !== "off") stopWords = liveWords(() => (chunks.length ? new Blob(chunks, { type: kind }) : null), (words) => void showVoiceWords(words), 2000, 8);
    // A stuck key must not record forever.
    limitTimer = window.setTimeout(() => void onUp(), MAX_HOLD_MS);
  } catch (error) {
    // The microphone did not open: say why and go back to rest.
    closeMic();
    phase = "idle";
    hideVoiceStatus("listening");
    showSubtitle(micMessage(error));
  }
}

// The key came up: finish the recording, turn it into words and give them to the engine.
async function onUp(): Promise<void> {
  // Still opening the microphone: remember the release, onDown will stop by itself.
  if (phase === "starting") {
    released = true;
    return;
  }
  // Not recording: nothing to finish.
  if (phase !== "recording" || !recorder) return;
  // From now on we are busy with this recording.
  phase = "working";
  // How long the key was held.
  const held = Date.now() - pressedAt;
  // The recorder we stop (kept in a local name because closeMic forgets the global one).
  const active = recorder;
  // The format of the sound (the recorder knows it).
  const mime = active.mimeType || "audio/webm";
  // Wait for the recorder to hand over its last piece, then go on.
  const stopped = new Promise<void>((resolve) => {
    active.onstop = () => resolve();
  });
  // Stop recording.
  active.stop();
  await stopped;
  // The microphone is not needed any more.
  closeMic();
  // A tap, not a command: forget it quietly.
  if (held < MIN_HOLD_MS) {
    phase = "idle";
    hideVoiceStatus("listening");
    return;
  }
  // Tell the user the sound is being worked on.
  showVoiceStatus("thinking");
  try {
    // All the pieces as one sound, then as text for Rust.
    const audio = await blobToBase64(new Blob(chunks, { type: mime }));
    // Rust sends it to the chosen Whisper service and gives back the words.
    const words: string = await invoke("engine_transcribe", { audioBase64: audio, mime, service: String(getSetting("voiceService")), hint: true }); // hint = send app and song names
    // Nothing understood.
    if (!words.trim()) {
      hideVoiceStatus("thinking");
      showSubtitle("I did not catch that.");
    } else {
      // Show what was heard (setting), then give it to the engine. The engine's own words (if any) replace it.
      // On the pill when it can, else as a subtitle.
      if (getSetting("voiceShowHeard") !== "off" && !showVoiceWords(words, true)) showSubtitle("\u201C" + words.trim() + "\u201D", true);
      // Free the voice before asking, so a new press during a long answer works.
      phase = "idle";
      await askEngine(words);
    }
  } catch (error) {
    // Any failure (no key, no internet, a refused question) becomes a subtitle.
    hideVoiceStatus("listening", "thinking");
    showSubtitle(typeof error === "string" ? error : error instanceof Error ? error.message : "Something went wrong.");
  } finally {
    // Back to rest, whatever happened.
    phase = "idle";
  }
}

// Tell Rust whether the key watcher should run (the setting "voiceMode").
function applyMode(): void {
  // On = hold Right Ctrl. Anything else = off.
  const on = getSetting("voiceMode") === "ptt";
  // If there is no Rust (a plain browser test) the call fails, which is fine.
  invoke("ptt_set_enabled", { on }).catch(() => {});
}

// Start the voice. Called once from main.ts.
export function initVoice(): void {
  // Hear the key from Rust.
  listen<{ down: boolean }>("ptt-state", (e) => {
    // Down starts a recording, up finishes it.
    if (e.payload.down) void onDown();
    else void onUp();
  }).catch(() => {});
  // Follow the setting now and whenever it changes.
  applyMode();
  onSettingChange((id) => {
    if (id === "voiceMode") applyMode();
  });
}