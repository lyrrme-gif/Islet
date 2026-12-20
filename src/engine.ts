// engine.ts: THE PAGE'S DOOR TO THE ENGINE (task 103, step E3).
// The engine itself lives in Rust (engine.rs, engineapi.rs, enginestream.rs). This small file is all the page needs: ask a question, stop an answer, start a new conversation, and hear the answer as it arrives.
// It does not draw anything. The words the engine says are shown by subtitles.ts; the voice (voice.ts) is what asks.

// invoke = call a Rust command; listen = hear the events Rust pushes.
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
// Read the chosen provider and model from the settings.
import { getSetting, setSetting } from "./settingsStore";

// Everything that can happen to a question, in one type. "turn" is the question's number (the same number engine_ask gave back).
export type EngineEvent =
  // A new piece of the answer.
  | { kind: "token"; turn: number; text: string }
  // The answer is complete (cancelled = the user pressed stop, the text is what came so far).
  | { kind: "done"; turn: number; text: string; cancelled: boolean }
  // Something went wrong; "message" is a short plain text (no key, no internet, a provider error ...).
  | { kind: "error"; turn: number; message: string }
  // A tool ran (the volume changed, the music paused ...). "ok" says whether it worked.
  | { kind: "tool"; turn: number; name: string; ok: boolean; text: string }
  // A tool needs a spoken yes before it runs; "question" is what to show ("Turn Wi-Fi off?").
  | { kind: "approval"; turn: number; question: string };

// Everyone who wants to hear about the engine.
const listeners = new Set<(event: EngineEvent) => void>();
// True once we are listening to Rust (done lazily, the first time somebody asks to hear).
let listening = false;

// Pass one event on to every listener (one broken listener must not stop the others).
function emit(event: EngineEvent): void {
  for (const listener of listeners) {
    try {
      listener(event);
    } catch (error) {
      console.error("engine listener failed", error);
    }
  }
}

// Start listening to the three events of Rust, once.
function startListening(): void {
  // Already done.
  if (listening) return;
  listening = true;
  // A new piece of the answer.
  listen<{ turn: number; text: string }>("engine-token", (e) => emit({ kind: "token", ...e.payload })).catch(() => {});
  // The answer is complete.
  listen<{ turn: number; text: string; cancelled: boolean }>("engine-done", (e) => emit({ kind: "done", ...e.payload })).catch(() => {});
  // The answer failed.
  listen<{ turn: number; message: string }>("engine-error", (e) => emit({ kind: "error", ...e.payload })).catch(() => {});
  // A tool ran.
  listen<{ turn: number; name: string; ok: boolean; text: string }>("engine-tool", (e) => emit({ kind: "tool", ...e.payload })).catch(() => {});
  // A tool waits for a spoken yes.
  listen<{ turn: number; question: string }>("engine-approval", (e) => emit({ kind: "approval", ...e.payload })).catch(() => {});
  // The user said "always" to a tool: remember it in the settings (names separated by |), so it is never asked again.
  listen<{ tool: string }>("engine-always", (e) => {
    // The tools allowed so far.
    const list = String(getSetting("engineAlways")).split("|").map((s) => s.trim()).filter(Boolean);
    // Add this one once.
    if (!list.includes(e.payload.tool)) setSetting("engineAlways", [...list, e.payload.tool].join("|"));
  }).catch(() => {});
}

// Hear every engine event. Gives back a function that stops listening.
export function onEngine(listener: (event: EngineEvent) => void): () => void {
  // Make sure Rust's events reach us.
  startListening();
  // Add the listener.
  listeners.add(listener);
  // The way to remove it again.
  return () => listeners.delete(listener);
}

// Ask a question with the provider and model chosen in Settings > Engine. Gives back the question's number; the answer comes as events. Fails (rejects) with a short text, for example when the last question is still being answered.
export function askEngine(text: string): Promise<number> {
  // Make sure we will hear the answer.
  startListening();
  // The chosen provider, and the model name that goes with it.
  const provider = String(getSetting("engineProvider"));
  const model = String(getSetting("engineModel_" + provider));
  // Rust does the rest.
  // The tools allowed for good (names separated by |) and the fast path switch (plain commands run without the model).
  const alwaysAllow = String(getSetting("engineAlways"));
  const fastPath = getSetting("engineFastPath") !== "off";
  return invoke<number>("engine_ask", { text, provider, model, alwaysAllow, fastPath });
}

// Stop the answer that is being written (what came so far stays).
export function cancelEngine(): Promise<void> {
  return invoke<void>("engine_cancel");
}

// Forget the conversation and start a new one.
export function resetEngine(): Promise<void> {
  return invoke<void>("engine_reset");
}
