// whatsappVoice.ts: VOICE MESSAGES from the WhatsApp reply bar (task 147 step 5). The microphone button shows while nothing is typed; while recording there is a bin, a red time and the send button.

// Calling Rust.
import { invoke } from "@tauri-apps/api/core";
// The pop-up this adds to.
import { box, part, currentChat, actions, note, touch } from "./whatsapp";
// The Ogg packer.
import { oggOpus } from "./oggOpus";

// The longest voice message, in seconds.
const LONGEST = 300;

// Turn the recorded sound into an Ogg / Opus file. Exported so a test can use it.
export async function toVoiceFile(recording: Blob): Promise<{ file: Uint8Array<ArrayBuffer>; seconds: number }> {
  // Unpack it to plain numbers at 48000 a second.
  const audio = await new OfflineAudioContext(1, 1, 48000).decodeAudioData(await recording.arrayBuffer());
  const samples = audio.getChannelData(0);
  // The browser's Opus encoder gives packets one by one.
  const packets: { data: Uint8Array; samples: number }[] = [];
  let failed: unknown;
  const encoder = new AudioEncoder({
    output: (chunk) => {
      const data = new Uint8Array(chunk.byteLength);
      chunk.copyTo(data);
      // Its length in samples (microseconds * 48 / 1000); 20 ms when not told.
      packets.push({ data, samples: Math.round(((chunk.duration ?? 20000) * 48) / 1000) });
    },
    error: (error) => (failed = error),
  });
  // One channel, 32 thousand bits a second is plenty for a voice.
  encoder.configure({ codec: "opus", sampleRate: 48000, numberOfChannels: 1, bitrate: 32000 });
  const block = new AudioData({ format: "f32-planar", sampleRate: 48000, numberOfFrames: samples.length, numberOfChannels: 1, timestamp: 0, data: new Float32Array(samples) });
  encoder.encode(block);
  block.close();
  // Wait for the last packet.
  await encoder.flush();
  encoder.close();
  if (failed || packets.length === 0) throw new Error("Could not pack the recording");
  return { file: oggOpus(packets), seconds: Math.max(1, Math.round(audio.duration)) };
}

// Bytes as base64 text, in slices so a long message does not overflow.
function base64(bytes: Uint8Array): string {
  let text = "";
  for (let at = 0; at < bytes.length; at += 0x8000) text += String.fromCharCode(...bytes.subarray(at, at + 0x8000));
  return btoa(text);
}

// Add the microphone parts to the reply bar. Called once, after initWhatsappAttach.
export function initWhatsappVoice(): void {
  const input = part<HTMLInputElement>(".wa-input");
  const bar = part(".wa-bar");
  // A round button with a line picture.
  const button = (name: string, title: string, inside: string): HTMLButtonElement => {
    const made = document.createElement("button");
    made.type = "button";
    made.className = name;
    made.title = title;
    made.innerHTML = inside;
    return made;
  };
  const mic = button("wa-mic", "Record a voice message", `<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M12 4a3 3 0 013 3v4a3 3 0 01-6 0V7a3 3 0 013-3zM6 11a6 6 0 0012 0M12 17v3"/></svg>`);
  const bin = button("wa-bin", "Throw the recording away", `<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M5 7h14M10 7V5h4v2M7 7l1 12h8l1-12"/></svg>`);
  // The red dot and the time.
  const clock = document.createElement("span");
  clock.className = "wa-rec";
  bar.prepend(bin, clock);
  bar.append(mic);
  // What is being recorded now (null = nothing).
  let recorder: MediaRecorder | null = null;
  // Where it goes.
  let to = "";
  // The pieces of sound.
  let pieces: Blob[] = [];
  let timer: number | undefined;
  // True between the click and the microphone answering.
  let starting = false;
  // A number that grows when a recording is given up, so a late microphone is closed again.
  let turn = 0;

  // Stop. send = true sends it, false throws it away.
  const finish = (send: boolean): void => {
    turn++;
    window.clearInterval(timer);
    box.classList.remove("recording");
    const current = recorder;
    recorder = null;
    if (!current) return;
    const chat = to;
    current.onstop = () => {
      // Let go of the microphone.
      current.stream.getTracks().forEach((track) => track.stop());
      if (!send) return;
      toVoiceFile(new Blob(pieces, { type: current.mimeType }))
        .then(({ file, seconds }) => invoke("whatsapp_send_voice", { to: chat, data: base64(file), seconds }))
        .catch((error) => note("Not sent: " + String(error)));
    };
    current.stop();
    touch();
  };

  // Start recording for the chat on the island.
  mic.addEventListener("click", () => {
    const head = currentChat();
    if (!head || recorder || starting) return;
    starting = true;
    const mine = ++turn;
    navigator.mediaDevices
      .getUserMedia({ audio: true })
      .then((stream) => {
        // The bar was closed meanwhile.
        if (mine !== turn) return stream.getTracks().forEach((track) => track.stop());
        to = head.last.chat;
        pieces = [];
        recorder = new MediaRecorder(stream);
        recorder.ondataavailable = (event) => pieces.push(event.data);
        recorder.start();
        box.classList.add("recording");
        // The time, counted up every quarter second.
        const began = Date.now();
        const tick = (): void => {
          const passed = Math.floor((Date.now() - began) / 1000);
          clock.textContent = `${Math.floor(passed / 60)}:${String(passed % 60).padStart(2, "0")}`;
          // Too long: send what there is.
          if (passed >= LONGEST) finish(true);
        };
        tick();
        timer = window.setInterval(tick, 250);
      })
      .catch(() => note("The microphone is blocked"))
      .finally(() => (starting = false));
  });
  bin.addEventListener("click", () => finish(false));
  // Send: the recording when one runs, else what came before (file or text).
  const before = actions.send;
  actions.send = () => (recorder ? finish(true) : before());
  // Words typed: the send button replaces the microphone.
  input.addEventListener("input", () => box.classList.toggle("typed", input.value.trim() !== ""));
  window.addEventListener("whatsapp-closed", () => {
    finish(false);
    box.classList.remove("typed");
  });
}
