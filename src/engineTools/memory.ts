// memory.ts (engine tools): remember, list and forget what the user told Islet about themselves (task 143).

// The settings.
import { getSetting } from "../settingsStore";
// Register the tools with the bridge.
import { registerEngineAction } from "../engineActions";
// The store.
import { addFact, facts, findFacts, saveFacts } from "../memory";
// Read the model's arguments.
import { str } from "./args";

// The chip on the island, when the switch allows it.
const chip = (text: string) => (getSetting("memoryChip") === "off" ? undefined : { text, icon: "check", tone: "good" as const });
// The answer when memory is switched off.
const OFF = { ok: false, text: "Memory is turned off in Settings." };

// Save one sentence.
registerEngineAction("memory_remember", (args) => {
  if (getSetting("memoryEnabled") === "off") return OFF;
  const text = str(args, "text");
  if (!text) return { ok: false, text: "There was nothing to remember." };
  const before = facts();
  if (!addFact(text)) return { ok: false, text: "The memory is full of pinned things. Delete some in Settings." };
  // "Undo that" puts the old list back.
  return { ok: true, text: "Remembered.", chip: chip("Remembered"), undo: () => (saveFacts(before), { ok: true, text: "Forgotten again." }) };
});

// Read the list.
registerEngineAction("memory_list", () => {
  if (getSetting("memoryEnabled") === "off") return OFF;
  const list = facts();
  return { ok: true, text: list.length ? list.map((f) => f.text).join("; ") : "Nothing is remembered yet." };
});

// Forget what matches.
registerEngineAction("memory_forget", (args) => {
  if (getSetting("memoryEnabled") === "off") return OFF;
  const found = findFacts(str(args, "about"));
  if (found.length === 0) return { ok: false, text: "I do not remember anything about that." };
  // Several equally good matches: do not guess.
  if (found.length > 1) return { ok: false, text: `Several things match: ${found.map((f) => f.text).join("; ")}. Ask which one.` };
  const before = facts();
  saveFacts(before.filter((f) => f.id !== found[0].id));
  return { ok: true, text: `Forgot: ${found[0].text}`, chip: chip("Forgotten"), undo: () => (saveFacts(before), { ok: true, text: "Remembered again." }) };
});
