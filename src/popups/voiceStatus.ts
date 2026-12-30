// voiceStatus.ts: LISTENING / THINKING ON THE ISLAND. While you talk (voice command or dictation) and while Islet works on it, the island shows a small glowing animation and one word. Real words (what was heard, answers, errors) stay subtitles.

// The activity manager: who gets the island.
import { registerActivity, showActivity, endActivity } from "../activities";
// The engine's events: an answer that arrives ends "Thinking".
import { onEngine } from "../engine";
// The subtitles, used instead when the island is open.
import { showSubtitle, clearSubtitle } from "../subtitles";
// The setting: island or subtitles.
import { getSetting } from "../settingsStore";

// The five things that can be shown.
export type VoiceStatus = "listening" | "thinking" | "dictating" | "handsfree" | "writing";

// The words and the island width of each one.
const LOOKS: Record<VoiceStatus, { text: string; width: number }> = {
  listening: { text: "Listening", width: 160 }, // a voice command is being recorded
  thinking: { text: "Thinking", width: 154 }, // the words are being worked on
  dictating: { text: "Dictating", width: 160 }, // dictation is being recorded
  handsfree: { text: "Tap the key to finish", width: 250 }, // hands-free dictation
  writing: { text: "Writing", width: 146 }, // dictation is being turned into text
};

// The one shown now (null = none).
let current: VoiceStatus | null = null;
// True when it went to the subtitles because the island was open.
let asSubtitle = false;

// The box on the island.
const box = document.createElement("div");
box.id = "voice-status"; // voiceStatus.css styles it
box.innerHTML = '<span class="vs-anim" aria-hidden="true"><i></i><i></i><i></i><i></i><i></i></span><span class="vs-text" role="status"></span>'; // five little lights and the word
const label = box.querySelector<HTMLElement>(".vs-text")!; // the word

// While the microphone is open the status is strong (60: above messages). While Islet thinks it is weaker (7), so the "done" chip and answer cards can take the island.
const priority = () => (current === "thinking" || current === "writing" ? 7 : 60);

// The small form for the side pill (the island is open, or something stronger took it): the same lights and word.
const sideBox = document.createElement("div");
sideBox.id = "voice-side"; // voiceStatus.css styles it
sideBox.innerHTML = box.innerHTML; // the same parts
const sideLabel = sideBox.querySelector<HTMLElement>(".vs-text")!; // its word
const pen = document.createElement("canvas").getContext("2d")!; // to measure the word
function sideWidth(): number {
  pen.font = '600 12px system-ui, "Segoe UI", sans-serif'; // the same font as in voiceStatus.css
  return Math.ceil(pen.measureText(sideLabel.textContent ?? "").width) + 61; // 10 edge + 32 lights + 7 gap + word + 12 edge
}

registerActivity({ id: "voice-status", priority, strong: true, side: { element: sideBox, width: sideWidth, tap: () => true }, waits: true, ms: null, element: box, size: () => ({ width: LOOKS[current ?? "listening"].width, height: 36 }) }); // tell the manager

// Show one status (it replaces the one before).
export function showVoiceStatus(kind: VoiceStatus): void {
  current = kind; // remember it
  box.dataset.kind = kind; // the style picks the animation and colour
  label.textContent = LOOKS[kind].text; // the word
  sideBox.dataset.kind = kind; // the side pill follows
  sideLabel.textContent = LOOKS[kind].text;
  asSubtitle = getSetting("voiceStatusPlace") === "subtitles"; // only when the person prefers subtitles (on an open island it is a side pill)
  if (asSubtitle) {
    endActivity("voice-status"); // nothing stays behind on the island
    showSubtitle(LOOKS[kind].text, true); // say it as a subtitle
  } else showActivity("voice-status", null); // otherwise on the island, until hidden
}

// Take it away. With names given, only when one of those is showing (so an old job cannot hide a newer one).
export function hideVoiceStatus(...kinds: VoiceStatus[]): void {
  if (!current || (kinds.length && !kinds.includes(current))) return; // nothing to hide
  current = null; // none now
  if (asSubtitle) clearSubtitle(); // take the subtitle away too
  asSubtitle = false; // forget that
  endActivity("voice-status"); // free the island
}

// Follow the engine: the first piece of the answer, its end or an error ends "Thinking". Called once from main.ts.
export function initVoiceStatus(): void {
  onEngine((event) => {
    if (event.kind === "tool" || current !== "thinking") return; // a tool that ran is not the end yet
    asSubtitle = false; // the answer or error now owns the subtitle box: do not wipe it
    hideVoiceStatus("thinking");
  });
}
