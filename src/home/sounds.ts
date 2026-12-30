// sounds.ts: the SOUND PLAYER Home widget: calm Rain or Fire. The sound is made here by the program itself (no audio files).
import type { Widget } from "./widgets"; // what a widget is

type Kind = "rain" | "fire"; // the two sounds
const KEY = "islet.sound"; // where the chosen sound and volume are kept
const NAMES: Record<Kind, string> = { rain: "Rain", fire: "Fire" }; // the names on the card
const PLAY = `<svg viewBox="0 0 24 24"><path d="M8 5l11 7-11 7z"/></svg>`; // the triangle
const PAUSE = `<svg viewBox="0 0 24 24"><path d="M7 5h3.5v14H7zM13.5 5H17v14h-3.5z"/></svg>`; // the two bars
const SPEAKER = `<svg viewBox="0 0 24 24"><path d="M4 9h4l5-4v14l-5-4H4z"/></svg>`; // the small speaker

let box: HTMLElement; // the widget's box
let kind: Kind = "rain"; // the chosen sound
let volume = 0.5; // 0 to 1
let audio: AudioContext | null = null; // the sound machine, only while something plays
let gain: GainNode; // the volume knob of the sound machine
let watch = 0; // checks that the widget is still on the page

// Read the saved choice.
function load(): void {
  try {
    const kept = JSON.parse(localStorage.getItem(KEY) ?? "{}"); // what was saved
    if (kept.kind === "rain" || kept.kind === "fire") kind = kept.kind; // only a known sound
    if (typeof kept.volume === "number") volume = Math.min(1, Math.max(0, kept.volume)); // only 0 to 1
  } catch { /* broken or blocked: keep the normal values */ }
}

// Save the choice.
function save(): void {
  try { localStorage.setItem(KEY, JSON.stringify({ kind, volume })); } catch { /* storage full: nothing breaks */ }
}

// Six seconds of rain or fire, as numbers, played round and round.
function makeNoise(context: AudioContext, which: Kind): AudioBuffer {
  const rate = context.sampleRate; // numbers per second
  const buffer = context.createBuffer(1, rate * 6, rate); // one channel, six seconds
  const out = buffer.getChannelData(0); // the numbers to fill
  let low = 0; // the slow, deep part
  let pop = 0; // how loud the current drop or crackle still is
  for (let i = 0; i < out.length; i++) {
    const white = Math.random() * 2 - 1; // pure hiss
    low = (low + white * 0.02) / 1.02; // the same hiss smoothed into a rumble
    if (Math.random() < (which === "rain" ? 40 : 7) / rate) pop = Math.random(); // a new drop (often) or crackle (rarely)
    pop *= which === "rain" ? 0.99 : 0.996; // it dies away quickly
    out[i] = which === "rain"
      ? white * 0.18 + low * 0.8 + white * pop * 0.25 // hiss, body and drops
      : low * 2.6 + white * pop * pop * 0.7; // deep burning and sharp crackles
    out[i] = Math.max(-1, Math.min(1, out[i])); // never louder than the limit
  }
  return buffer;
}

// Stop the sound and free the sound machine.
function quiet(): void {
  clearInterval(watch);
  void audio?.close();
  audio = null;
}

// Start the chosen sound.
function play(): void {
  quiet(); // never two at once
  audio = new AudioContext();
  const source = audio.createBufferSource(); // plays the numbers
  source.buffer = makeNoise(audio, kind);
  source.loop = true; // forever
  const soften = audio.createBiquadFilter(); // takes the harsh top off
  soften.type = "lowpass";
  soften.frequency.value = kind === "rain" ? 6000 : 3500;
  gain = audio.createGain();
  gain.gain.value = volume;
  source.connect(soften).connect(gain).connect(audio.destination); // source -> soften -> volume -> speakers
  source.start();
  watch = window.setInterval(() => { if (!box.isConnected) { quiet(); paint(); } }, 1000); // the widget was removed: be quiet
}

// Show the chosen sound and whether it plays.
function paint(): void {
  const card = box.querySelector<HTMLElement>(".snd")!;
  card.dataset.kind = kind; // picks the colour
  const button = card.querySelector<HTMLButtonElement>(".snd-play")!;
  button.innerHTML = audio ? PAUSE : PLAY;
  button.setAttribute("aria-label", audio ? "Pause" : "Play");
  card.querySelector(".snd-name span")!.textContent = NAMES[kind];
  const slider = card.querySelector<HTMLInputElement>("input")!;
  slider.value = String(volume * 100);
  slider.style.setProperty("--part", `${volume * 100}%`); // how much of the line is filled
}

export const soundWidget: Widget = {
  id: "sound",
  label: "Sounds",
  sizes: [{ id: "small", cols: 1, rows: 1 }, { id: "medium", cols: 2, rows: 1 }, { id: "big", cols: 2, rows: 2 }],
  limits: { minCols: 1, minRows: 1, maxCols: 3, maxRows: 2 },
  build: () => {
    load();
    box = document.createElement("div");
    box.className = "snd-box";
    box.innerHTML = `<div class="snd"><button type="button" class="snd-play"></button><div class="snd-side"><button type="button" class="snd-name" title="Change sound"><span></span><i></i></button><label>${SPEAKER}<input type="range" min="0" max="100" aria-label="Volume"></label></div></div>`;
    box.querySelector(".snd-play")!.addEventListener("click", () => { if (audio) quiet(); else play(); paint(); });
    box.querySelector(".snd-name")!.addEventListener("click", () => {
      kind = kind === "rain" ? "fire" : "rain"; // the other sound
      save();
      if (audio) play(); // already playing: change at once
      paint();
    });
    const slider = box.querySelector<HTMLInputElement>("input")!;
    slider.addEventListener("input", () => {
      volume = Number(slider.value) / 100;
      if (audio) gain.gain.value = volume; // hear it while dragging
      slider.style.setProperty("--part", `${slider.value}%`);
      save();
    });
    paint();
    return box;
  },
  // The sound keeps playing when the island closes; nothing on the card moves, so there is no work to stop.
  setActive: (on) => { if (on) paint(); },
};
