// chat.ts: the Chat tab. Type a request instead of saying it, and see the answer and what every tool did.

import type { Tab } from "./tabs"; // what a tab must have
import { invoke } from "@tauri-apps/api/core"; // call Rust
import { listen } from "@tauri-apps/api/event"; // messages from Rust
import { askEngine, cancelEngine, onEngine } from "../engine"; // the same door the voice uses

let log: HTMLElement; // the list of lines
let input: HTMLInputElement; // the typing field
let editor: number | null = null; // the workflow draft in the field (null = none)
let answer: HTMLElement | null = null; // the answer line being written (null = none)

let started = 0; // when the typed request was sent (0 = not timing)

// Write under the answer how long it took.
function took(): void {
  if (!started) return; // a spoken request: its start is not seen here
  add("time", ((performance.now() - started) / 1000).toFixed(1) + " s"); // seconds since Enter
  started = 0; // once per request
}

// Add one line. "kind" picks its colour: me, bot, tool or bad.
function add(kind: string, text: string): HTMLElement {
  const line = document.createElement("div"); // the line
  line.className = "chat-line " + kind; // for chat.css
  line.textContent = text; // plain text only, never HTML
  log.append(line); // at the bottom
  while (log.children.length > 60) log.firstElementChild!.remove(); // keep the list short
  log.scrollTop = log.scrollHeight; // show the newest
  return line; // the answer line grows later
}

// Send what is typed.
async function send(): Promise<void> {
  const text = input.value.trim(); // what was typed
  if (!text) return; // no empty requests
  input.value = ""; // ready for the next one
  const before = started; // a request may still be running
  started = performance.now(); // the clock starts at Enter
  answer = null; // a new answer starts
  add("me", text); // show it
  await invoke("focus_last_app").catch(() => {}); // give the app you were in the keyboard back, so "press 5" finds it
  await new Promise((done) => setTimeout(done, 250)); // let it take it
  askEngine(text, false, editor).catch((error) => { add("bad", String(error)); started = before; }); // for example: still busy, so the running one keeps its clock
}

// Build the page (once).
function build(): HTMLElement {
  const page = document.createElement("div"); // the page
  page.className = "chat"; // for chat.css
  page.innerHTML = `<div class="chat-log"></div><div class="chat-row"><input type="text" placeholder="Type a request, then Enter" spellcheck="false"><button class="chat-stop">Stop</button></div>`; // lines, then the field
  log = page.querySelector(".chat-log")!; // the list
  input = page.querySelector("input")!; // the field
  input.addEventListener("keydown", (event) => {
    event.stopPropagation(); // the keys are for the field only
    if (event.key === "Enter") void send(); // Enter sends
    if (event.key === "Escape" && editor !== null) { // throw the workflow draft away
      input.value = "cancel workflow";
      void send();
    }
  });
  page.querySelector(".chat-stop")!.addEventListener("click", () => cancelEngine().catch(() => {})); // Stop ends the answer
  // "review workflow" puts the save command here to be edited; a null number closes it.
  listen<{ text: string; editor: number | null }>("workflow-draft", (event) => {
    editor = event.payload.editor;
    input.value = event.payload.text;
    if (editor !== null) input.focus();
  }).catch(() => {});
  // Everything the engine does, typed or spoken.
  onEngine((event) => {
    if (event.kind === "token") { // a piece of the answer
      answer ??= add("bot", ""); // the first piece makes the line
      answer.textContent += event.text; // grow it
      log.scrollTop = log.scrollHeight; // follow it
    } else if (event.kind === "tool") { // a tool ran
      add(event.ok ? "tool" : "bad", `${event.name}: ${event.text}`); // the tool's own words, so a failure shows why
      answer = null; // words after a tool start a new line
    } else if (event.kind === "error") { // something went wrong
      add("bad", event.message); // show the real text
      took(); // a failure took time too
      answer = null; // no answer is being written
    } else { // done
      if (!answer && event.text) add("bot", event.text); // an answer that never streamed
      answer = null; // ready for the next
      took(); // the time, under the answer
    }
  });
  return page; // tabs.ts puts it in the island
}

// What tabs.ts needs to know about this tab.
export const chatTab: Tab = {
  id: "chat", // its short name
  label: "Chat", // the tooltip
  icon: '<svg viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linejoin="round"><path d="M4 4.5h12a1.5 1.5 0 0 1 1.5 1.5v6.5A1.5 1.5 0 0 1 16 14H9l-4 3v-3H4a1.5 1.5 0 0 1-1.5-1.5V6A1.5 1.5 0 0 1 4 4.5z"/></svg>', // a speech bubble
  build, // makes the page
};
