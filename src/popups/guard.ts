// guard.ts: THE ALLOW + STOP CARD. Before Islet presses something in another app, Rust (guard.rs) asks here. Only a mouse click on Allow says yes; Stop says no and ends the whole request.
import { invoke } from "@tauri-apps/api/core"; // call Rust
import { listen } from "@tauri-apps/api/event"; // hear Rust
import { registerActivity, showActivity, endActivity, heldPill } from "../activities"; // the pop-up system
import { cancelEngine } from "../engine"; // stop the request
import { closeForDrop, openIsland } from "../notch"; // make room for the card
import { state } from "../state"; // is the island open?
import { getSetting, setSetting } from "../settingsStore"; // the "always allow" choice

const box = document.createElement("div"); // the card
box.id = "guard-popup"; // for guard.css
box.innerHTML = `<span></span><button class="yes">Allow</button><button class="always">Always</button><button class="no">Stop</button>`; // the question and the two buttons
const words = box.querySelector("span")!; // where the question goes
let asked = 0; // the number of the question showing (0 = none)
let reopen = false; // did the card close an open island? Then open it again after

const waitingPill = heldPill("Allow?"); // shown beside an answer while the card waits
// priority 60: above everything. waits: true = never dropped. ms null = stays until answered.
registerActivity({ id: "guard", priority: 60, waits: true, held: () => waitingPill, ms: null, element: box, size: () => ({ width: 450, height: 46 }) });

// Open the island again if the card had closed it.
function back(): void {
  if (reopen) { reopen = false; openIsland(); }
}

// Answer the question and take the card away.
function answer(allow: boolean): void {
  if (asked) invoke("guard_answer", { id: asked, allow }).catch(() => {}); // tell Rust
  if (!allow) cancelEngine().catch(() => {}); // Stop also ends the request
  asked = 0; // no question now
  endActivity("guard"); // hide
  back(); // the island as it was
}
for (const [name, allow] of [["yes", true], ["no", false]] as const) {
  const button = box.querySelector<HTMLElement>("." + name)!; // the button
  button.addEventListener("pointerdown", (e) => e.stopPropagation()); // a press must not open the island
  button.addEventListener("click", (e) => { e.stopPropagation(); if (e.isTrusted) answer(allow); }); // only a real click counts
}

// "Always": remember the choice, then allow this one. Red cards do not show this button.
const always = box.querySelector<HTMLElement>(".always")!; // the button
always.addEventListener("pointerdown", (e) => e.stopPropagation()); // a press must not open the island
always.addEventListener("click", (e) => { e.stopPropagation(); if (e.isTrusted) { setSetting("engineAlwaysAllow", "on"); answer(true); } }); // only a real click counts

// Put a question on the card and show it.
function show(id: number, text: string, danger: boolean): void {
  asked = id; // which question
  if (!danger && getSetting("engineAlwaysAllow") === "on") { answer(true); return; } // always allowed: no card (red ones still ask)
  words.textContent = text; // plain text only: the words come from another app
  words.title = text; // the whole of a long question
  box.classList.toggle("danger", danger); // red for pay, delete, send, run
  if (state.mode === "open") { reopen = true; closeForDrop(); } // an open island hides pop-ups, so close it for the card
  showActivity("guard", null);
}

let reopenAfterTask = false; // did a screen task close an open island? Then open it again after

// A screen task looks at the whole screen, and an open island hides what is under it: close it until the task ends.
function screenTask(busy: boolean): void {
  if (busy && state.mode === "open") { reopenAfterTask = true; closeForDrop(); } // make room
  else if (!busy && reopenAfterTask) { reopenAfterTask = false; openIsland(); } // the island as it was
}

// main.ts calls this once.
export function initGuard(): void {
  listen<boolean>("screen-task", (e) => screenTask(e.payload)).catch(() => {}); // a task starts or ends
  listen<{ id: number; text: string; danger: boolean }>("guard-ask", (e) => show(e.payload.id, e.payload.text, e.payload.danger)).catch(() => {}); // a question
  listen<{ id: number }>("guard-end", (e) => { if (e.payload.id === asked) { asked = 0; endActivity("guard"); back(); } }).catch(() => {}); // answered or too late
}

// Console test: notch.guard("Press Delete in Notepad?", true) shows the card (nothing is pressed).
export function testGuard(text = "Press Send in Discord?", danger = false): void {
  show(0, text, danger);
}
