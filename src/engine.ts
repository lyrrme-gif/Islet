// engine.ts: THE PAGE'S DOOR TO THE ENGINE (task 103, step E3).
// The engine itself lives in Rust (engine.rs, engineapi.rs, enginestream.rs). This small file is all the page needs: ask a question, stop an answer, start a new conversation, and hear the answer as it arrives.
// It does not draw anything. The words the engine says are shown by subtitles.ts; the voice (voice.ts) is what asks.

// invoke = call a Rust command; listen = hear the events Rust pushes.
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
// Read the chosen provider and model from the settings.
import { getSetting } from "./settingsStore";
// What Islet remembers about the user.
import { memoryLines } from "./memory";

// Everything that can happen to a question, in one type. "turn" is the question's number (the same number engine_ask gave back).
export type EngineEvent =
  // A new piece of the answer.
  | { kind: "token"; turn: number; text: string }
  // The answer is complete (cancelled = the user pressed stop, the text is what came so far).
  | { kind: "done"; turn: number; text: string; cancelled: boolean }
  // Something went wrong; "message" is a short plain text (no key, no internet, a provider error ...).
  | { kind: "error"; turn: number; message: string }
  // A tool ran (the volume changed, the music paused ...). "ok" says whether it worked.
  | { kind: "tool"; turn: number; name: string; ok: boolean; text: string };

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
export function askEngine(text: string, spoken = false, editor: number | null = null): Promise<number> { // editor: the workflow draft it came from // spoken: heard, not typed
  // Make sure we will hear the answer.
  startListening();
  // The chosen provider, and the model name that goes with it.
  const provider = String(getSetting("engineProvider"));
  const model = String(getSetting("engineModel_" + provider));
  // Rust does the rest.
  // The fast path switch (plain commands run without the model).
  const fastPath = getSetting("engineFastPath") !== "off";
  // The tools the user switched off.
  const off = (id: string) => getSetting(id) === "off";
  const offTools: string[] = [];
  if (off("engineSelectedText")) offTools.push("selected_text");
  // Reading the window's buttons is off unless the user switched it on.
  if (off("engineScreenControls")) offTools.push("screen_controls");
  // Pressing buttons is off unless the user switched it on.
  if (off("engineScreenPress")) offTools.push("screen_press");
  if (off("engineScreenType")) offTools.push("screen_type"); // typing into another app
  if (off("engineCheckedPress")) offTools.push("screen_press_checked"); // not a tool: the new checked way of pressing
  if (off("engineScreenTask")) offTools.push("screen_task");
  if (getSetting("skyOneWindow") === "on") offTools.push("screen_one_window"); // not a tool: screen tasks see one window
  if (off("skySlow")) offTools.push("screen_slow"); // not a tool: Opensky's slower mouse
  if (getSetting("skyAsk") === "every") offTools.push("screen_ask_every"); // not a tool: ask before every step
  if (getSetting("skyAsk") === "never") offTools.push("screen_ask_never"); // not a tool: never ask
  if (off("engineScreenNames")) offTools.push("screen_names"); // not a tool: share control names in screen tasks
  // Listening switched off: not offered.
  if (off("listenEnabled")) offTools.push("listen_summary");
  // Stats and speed test switched off: not offered.
  if (off("statsEnabled")) offTools.push("pc_stats");
  if (off("speedTestEnabled")) offTools.push("speed_test");
  // The interpreter needs the translation card, so translation off turns both off.
  if (off("translateEnabled")) offTools.push("translate", "translate_mode");
  else if (off("interpreterEnabled")) offTools.push("translate_mode");
  // Memory switched off: its tools are not offered.
  if (off("memoryEnabled")) offTools.push("memory_remember", "memory_list", "memory_forget");
  // Spare providers for when the chosen one is busy (Rust skips those without a key). None when the setting is off.
  const spares = off("engineSpare") ? [] : ["openrouter", "gemini", "openai", "claude", "groq"].map((id) => [id, String(getSetting("engineModel_" + id))]);
  // The remembered facts travel with the question (none when memory is off).
  return invoke<number>("engine_ask", { text, provider, model, fastPath, offTools, memory: memoryLines(), spares, screenInstructions: String(getSetting("skyInstructions")), spoken, editor }); // the last one: the person's own wishes for screen tasks
}

// Stop the answer that is being written (what came so far stays).
export function cancelEngine(): Promise<void> {
  return invoke<void>("engine_cancel");
}

// Forget the conversation and start a new one.
export function resetEngine(): Promise<void> {
  return invoke<void>("engine_reset");
}
