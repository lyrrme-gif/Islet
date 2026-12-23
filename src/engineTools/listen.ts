// listen.ts (engine tool): SUMMARIZE WHAT I AM HEARING (task 144). Record the PC's sound, turn it into words, ask the AI for a summary, show it on a card. The sound and the words are not kept.

// Call Rust commands.
import { invoke } from "@tauri-apps/api/core";
// The island manager.
import { registerActivity, showActivity, endActivity } from "../activities";
// Register the tool.
import { registerEngineAction } from "../engineActions";
// The settings.
import { getSetting } from "../settingsStore";
// Read the model's arguments.
import { num, str } from "./args";

// The number of the job that runs now (0 = none). A cancelled job sees another number and keeps quiet.
let job = 0;
let count = 0;

// The card: a heading, the text, and the buttons.
const box = document.createElement("div");
box.id = "listen-card";
const title = document.createElement("b");
const body = document.createElement("p");
body.dir = "auto";
const buttons = document.createElement("div");
box.append(title, body, buttons);

registerActivity({ id: "listen-card", priority: 10, waits: true, answer: true, ms: 30000, element: box, size: () => ({ width: 420, height: Math.min(260, 90 + Math.ceil(body.textContent!.length / 48) * 19) }) });

// One button (stopPropagation: the island must not treat the click as its own).
function button(label: string, click: () => void): HTMLButtonElement {
  const b = document.createElement("button");
  b.type = "button";
  b.textContent = label;
  b.onclick = (e) => {
    e.stopPropagation();
    click();
  };
  return b;
}

// Fill the card and show it. ms = how long (null = until closed).
function show(head: string, text: string, ms: number | null, ...list: HTMLButtonElement[]): void {
  title.textContent = head;
  body.textContent = text;
  buttons.replaceChildren(...list);
  window.dispatchEvent(new CustomEvent("listen-state", { detail: { head, text, running: ms === null } }));
  showActivity("listen-card", ms);
}

// The settings preview shows a finished card with made-up words (nothing is recorded).
export function previewSummary(): void {
  show("Summary", "The meeting moves to Friday. Sara sends the plan tonight.", 30000, button("Copy", () => {}), button("Close", () => {}));
}

// Drop the job and the card.
function cancel(): void {
  job = 0;
  invoke("listen_stop").catch(() => {});
  endActivity("listen-card");
  window.dispatchEvent(new CustomEvent("listen-state", { detail: null }));
}

// The whole work, in the background.
async function run(mine: number, seconds: number): Promise<void> {
  const finish = () => void invoke("listen_stop");
  show("Listening", `Up to ${seconds} seconds of your PC's sound.`, null, button("Summarize now", finish), button("Cancel", cancel));
  const close = button("Close", () => endActivity("listen-card"));
  try {
    const audioBase64 = await invoke<string>("listen_record", { seconds });
    if (job !== mine) return;
    show("Summarizing", "Turning the sound into words.", null, button("Cancel", cancel));
    const service = String(getSetting("voiceService"));
    const text = await invoke<string>("engine_transcribe", { audioBase64, mime: "audio/wav", service });
    if (job !== mine) return;
    if (text.trim().length < 40) throw "I did not hear enough speech (music or silence?).";
    const provider = String(getSetting("engineProvider"));
    const summary = await invoke<string>("listen_summarize", { text, provider, model: String(getSetting("engineModel_" + provider)) });
    if (job !== mine) return;
    job = 0;
    const copy = button("Copy", () => void invoke("clipboard_write_text", { text: summary }));
    show("Summary", summary || "The AI gave no summary.", null, copy, close);
  } catch (error) {
    if (job !== mine) return;
    job = 0;
    show("Could not summarize", String(error), 15000, close);
  }
}

registerEngineAction("listen_summary", (args) => {
  const action = str(args, "action");
  if (action === "cancel") {
    cancel();
    return { ok: true, text: "Stopped listening." };
  }
  if (action === "finish") {
    invoke("listen_stop").catch(() => {});
    return { ok: true, text: "Summarizing what was heard so far." };
  }
  if (getSetting("listenEnabled") === "off") return { ok: false, text: "That is turned off in Settings." };
  if (job) return { ok: false, text: "I am already listening." };
  const seconds = Math.min(300, Math.max(15, Math.round(num(args, "seconds") ?? Number(getSetting("listenSeconds")))));
  job = ++count;
  void run(job, seconds);
  return { ok: true, text: "Listening now. The card will show the summary; say nothing more." };
});
