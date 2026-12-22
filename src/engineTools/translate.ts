// translate.ts (engine tool): THE TRANSLATION CARD (task 141, step 1). The model translates the words itself (no extra model call, so it is fast), then calls the tool `translate` with the original text and the finished translation. This file draws them as a card on the island: the direction (French to Arabic), the translation big, the original small, a Copy button and a Close button. The row for the model is in enginepage.rs.

// invoke = call a Rust command (used to put the translation on the clipboard).
import { invoke } from "@tauri-apps/api/core";
// The island manager: register the card, show it, end it.
import { registerActivity, showActivity, endActivity } from "../activities";
// The chip that says the session ended.
import { showEngineChip } from "../popups/engineChip";
// Register the tool with the bridge.
import { registerEngineAction } from "../engineActions";
// Read the settings.
import { getSetting } from "../settingsStore";
// Read the model's arguments.
import { str } from "./args";

// The interpreter session that runs now (null = none): the two languages. Step 3 of task 141.
let session: { a: string; b: string } | null = null;
// What is on the card now (kept so the size follows the text).
let shown = { original: "", translation: "", showOriginal: true, size: 18 };
// A reloaded page has no session, so Rust must not keep an old one.
tellRust();
// Tell the engine which session runs (nothing = none): it reminds the model and pauses the fast commands.
function tellRust(): void {
  // A failed call only means there is no app (a plain browser test).
  invoke("engine_interpreter", { a: session?.a ?? null, b: session?.b ?? null }).catch(() => {});
}
// The card's box.
const box = document.createElement("div");
// Its name for the style sheet.
box.id = "translate-card";
// A short "wait" and a limit of one card at a time: a new translation replaces the old one.
registerActivity({
  // Unique name.
  id: "translate-card",
  // A little above the search cards (9): a translation was just asked for.
  priority: 10,
  answer: true,
  // Not worth coming back to when something stronger took the island.
  waits: false,
  // The time is set on every show (the setting), so this is only the first default.
  ms: 20000,
  // The box above.
  element: box,
  // The island size follows the amount of text.
  size: () => {
    // The card is 420 wide; one line holds about 34 letters at 18 px, so scale with the letter size.
    const perLine = Math.max(12, Math.floor(34 * (18 / shown.size)));
    // Lines the translation needs (at most 8, then the text scrolls).
    const lines = Math.min(8, Math.max(1, Math.ceil(shown.translation.length / perLine)));
    // Lines the small original needs (at most 3).
    const small = shown.showOriginal ? Math.min(3, Math.max(1, Math.ceil(shown.original.length / 46))) : 0;
    // Heading + translation + original + buttons + padding.
    return { width: 420, height: 34 + lines * Math.round(shown.size * 1.35) + (small ? small * 17 + 12 : 0) + 46 };
  },
});

// One element with plain text (textContent, so text from the model can never run as code).
function el(tag: string, cls: string, text = ""): HTMLElement {
  // Make it.
  const e = document.createElement(tag);
  // Name and text.
  e.className = cls;
  e.textContent = text;
  return e;
}

// Draw the card.
function draw(from: string, to: string): void {
  // Heading: "French → Arabic" and the close button.
  const head = el("div", "tc-head");
  // The direction. When the source language is unknown only the target shows.
  head.append(el("span", "tc-dir", from ? `${from} → ${to}` : `→ ${to}`));
  // Close button.
  const close = el("button", "tc-x", "✕");
  // Clicking it ends the card (stopPropagation: the island must not treat it as a click on itself).
  close.onclick = (e) => {
    e.stopPropagation();
    // During an interpreter session the cross also ends the session (otherwise the next sentence would bring the card back).
    if (session) {
      session = null;
      tellRust();
      // Say so on the island, so the end of the session is not silent.
      showEngineChip({ text: "Interpreter off", icon: "check", tone: "info" });
    }
    endActivity("translate-card");
  };
  head.append(close);
  // The translation, big. dir="auto" lets Arabic and Hebrew read right to left by themselves.
  const result = el("div", "tc-result", shown.translation);
  result.setAttribute("dir", "auto");
  // Its letter size comes from the setting.
  result.style.fontSize = `${shown.size}px`;
  // The row of the card: heading, translation, then (optional) original and Copy.
  const parts: HTMLElement[] = [head, result];
  // The original, small and dim, only when the setting wants it.
  if (shown.showOriginal && shown.original) {
    const original = el("div", "tc-original", shown.original);
    original.setAttribute("dir", "auto");
    parts.push(original);
  }
  // The Copy button.
  const copy = el("button", "tc-copy", "Copy");
  // Put the translation on the clipboard (it becomes a Clipboard tab card too), then say so for a moment.
  copy.onclick = async (e) => {
    e.stopPropagation();
    try {
      await invoke("clipboard_write_text", { text: shown.translation });
      copy.textContent = "Copied ✓";
    } catch {
      copy.textContent = "Could not copy";
    }
  };
  parts.push(copy);
  // Put everything in the box (replaces the old card).
  box.replaceChildren(...parts);
}

// translate: the tool. Arguments: text (original), translation (finished), from (language name, may be empty), to (language name).
registerEngineAction("translate", (args) => {
  // Read the arguments.
  const original = str(args, "text");
  const translation = str(args, "translation");
  const from = str(args, "from");
  const to = str(args, "to") || "the other language";
  // Without a translation there is nothing to show.
  if (!translation) return { ok: false, text: "There was no translation to show. Translate it yourself first, then call translate with the finished text." };
  // Keep the card within reason (very long texts are cut for the card; the model still has the full text).
  shown = {
    original: original.slice(0, 600),
    translation: translation.slice(0, 1500),
    showOriginal: getSetting("translateShowOriginal") !== "off",
    size: Math.min(30, Math.max(14, Number(getSetting("translateSize")) || 18)),
  };
  // Draw it.
  draw(from, to);
  // Seconds on screen (0 = until closed). While an interpreter session runs (and the setting keeps the card) the card stays until the session stops.
  const seconds = session && getSetting("translateModeKeepCard") !== "off" ? 0 : Number(getSetting("translateSeconds"));
  // Show it on the island: milliseconds, or null = stays until the close button.
  showActivity("translate-card", seconds > 0 ? seconds * 1000 : null);
  // Tell the model it is done and that it must not read the translation out again.
  return { ok: true, text: "The translation is on the island card. Do not repeat it in your answer; just say Done." };
});

// translate_mode: start or stop the interpreter session. While it runs, every sentence the user says is translated into the OTHER language of the pair (the model reads the answer below and keeps doing it, because the talk history stays).
registerEngineAction("translate_mode", (args) => {
  // Stop: forget the pair and close the card.
  if (str(args, "action") === "stop") {
    session = null;
    tellRust();
    endActivity("translate-card");
    return { ok: true, text: "Interpreter mode is off. Answer normally again.", chip: { text: "Interpreter off", icon: "check", tone: "info" as const } };
  }
  // Start: the two languages, from the words said or from the settings.
  const a = str(args, "a") || String(getSetting("translateModeA") || "English");
  const b = str(args, "b") || String(getSetting("translateModeB") || "Arabic");
  // Two different languages are needed.
  if (a.toLowerCase() === b.toLowerCase()) return { ok: false, text: "Pick two different languages." };
  session = { a, b };
  tellRust();
  // The instruction for the model, which stays in the talk history.
  return { ok: true, text: `Interpreter mode is ON between ${a} and ${b}. From now on, for EVERY sentence the user says: do not answer it, translate it into the OTHER language of the pair (${a} to ${b} or ${b} to ${a}) and call translate with text, translation, from and to. Say nothing else. Stop only when the user says stop translating (call translate_mode with action stop).`, chip: { text: `${a} ⇄ ${b}`, icon: "check", tone: "info" as const } };
});