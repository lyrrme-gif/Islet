// speech.ts: SOUND TO WORDS. One place for the voice commands, the live words and dictation. It sends the recording to Rust, which asks Groq / OpenAI (enginestt.rs) or runs Parakeet on this PC (parakeet.rs).

// invoke = call a Rust command.
import { invoke } from "@tauri-apps/api/core";
// The settings: which speech service is chosen.
import { getSetting } from "./settingsStore";
// Turns a recording into base64 text.
import { blobToBase64 } from "./voice";

// Parakeet wants plain sound: 16000 samples a second, one channel.
const RATE = 16000;

// Turn the browser's recording (webm) into a WAV file.
async function toWav(sound: Blob): Promise<Blob> {
  // The browser unpacks the sound and changes it to our rate (an "offline" audio context plays nothing).
  const audio = await new OfflineAudioContext(1, 1, RATE).decodeAudioData(await sound.arrayBuffer());
  const samples = audio.getChannelData(0); // the first channel is enough for a voice
  const view = new DataView(new ArrayBuffer(44 + samples.length * 2)); // 44 bytes of header, then 2 per sample
  const word = (at: number, text: string) => [...text].forEach((c, i) => view.setUint8(at + i, c.charCodeAt(0))); // write letters
  word(0, "RIFF");
  view.setUint32(4, 36 + samples.length * 2, true); // size of what follows
  word(8, "WAVEfmt ");
  view.setUint32(16, 16, true); // size of the format part
  view.setUint16(20, 1, true); // plain numbers, not packed
  view.setUint16(22, 1, true); // one channel
  view.setUint32(24, RATE, true); // samples a second
  view.setUint32(28, RATE * 2, true); // bytes a second
  view.setUint16(32, 2, true); // bytes per sample
  view.setUint16(34, 16, true); // bits per sample
  word(36, "data");
  view.setUint32(40, samples.length * 2, true); // size of the sound
  // Each sample from -1..1 to a whole number.
  samples.forEach((s, i) => view.setInt16(44 + i * 2, Math.max(-1, Math.min(1, s)) * 32767, true));
  return new Blob([view], { type: "audio/wav" });
}

// Ask one service. "hint" = send app and song names (voice commands only).
async function ask(sound: Blob, service: string, hint: boolean): Promise<string> {
  const upload = service === "parakeet" ? await toWav(sound) : sound;
  return invoke<string>("engine_transcribe", { audioBase64: await blobToBase64(upload), mime: upload.type, service, hint, language: String(getSetting("skyLanguage")) }); // "auto" = the service guesses
}

// The words of a recording, with the chosen service. No internet = try Parakeet on this PC.
export async function speechToText(sound: Blob, hint: boolean): Promise<string> {
  const service = String(getSetting("voiceService"));
  try {
    return await ask(sound, service, hint);
  } catch (error) {
    // Only "no answer at all" falls back; a wrong key and the like are shown to the user.
    if (service === "parakeet" || !String(error).startsWith("Could not reach")) throw error;
    return ask(sound, "parakeet", false).catch(() => {
      throw error; // no model either: tell the first problem
    });
  }
}