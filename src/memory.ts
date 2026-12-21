// memory.ts: WHAT ISLET REMEMBERS ABOUT YOU (task 143). "Remember that my sister is called Sara" is kept here, on this PC, and given to the AI with every question. Settings shows the list, where you can add, change and delete.

// The settings.
import { getSetting } from "./settingsStore";

// One remembered thing: its number, the sentence, when it was saved, and pinned = never dropped when the list is full.
export type Fact = { id: number; text: string; pinned: boolean; at: number };
// Where the list is kept (the backup file copies it too).
const KEY = "islet.memory";

// The list, newest last. Anything damaged counts as empty.
export function facts(): Fact[] {
  try {
    const list = JSON.parse(localStorage.getItem(KEY) ?? "[]");
    return Array.isArray(list) ? list : [];
  } catch {
    return [];
  }
}

// Save the list.
export function saveFacts(list: Fact[]): void {
  localStorage.setItem(KEY, JSON.stringify(list));
}

// The words of a sentence, for matching.
const words = (text: string) => new Set(text.toLowerCase().split(/[^\p{L}\p{N}]+/u).filter((w) => w.length > 1));

// Add a sentence. A full list drops the oldest one that is not pinned; false = everything is pinned.
export function addFact(text: string): boolean {
  const clean = text.trim().slice(0, 300);
  const list = facts().filter((f) => f.text.toLowerCase() !== clean.toLowerCase());
  const max = Number(getSetting("memoryMax")) || 100;
  while (list.length >= max) {
    const old = list.findIndex((f) => !f.pinned);
    if (old < 0) return false;
    list.splice(old, 1);
  }
  list.push({ id: Date.now(), text: clean, pinned: false, at: Date.now() });
  saveFacts(list);
  return true;
}

// The sentences that share the most words with what was said (for "forget ...").
export function findFacts(query: string): Fact[] {
  const wanted = words(query);
  const scored = facts().map((f) => ({ f, score: [...words(f.text)].filter((w) => wanted.has(w)).length }));
  const best = Math.max(0, ...scored.map((s) => s.score));
  return best === 0 ? [] : scored.filter((s) => s.score === best).map((s) => s.f);
}

// What goes to the AI with a question (nothing when memory is off).
export function memoryLines(): string[] {
  return getSetting("memoryEnabled") === "off" ? [] : facts().map((f) => f.text);
}

// The panel in Settings: a box to add, then every sentence (editable) with Pin and Delete, and Forget everything.
export function makeMemoryPanel(): HTMLElement {
  const box = document.createElement("div");
  box.className = "keybox dictlog";
  // One small button.
  const button = (label: string, click: () => void) => {
    const b = document.createElement("button");
    b.type = "button";
    b.className = "reset";
    b.textContent = label;
    b.onclick = click;
    return b;
  };
  // One row with a text box and its buttons.
  const row = (value: string, ...buttons: HTMLElement[]) => {
    const line = document.createElement("div");
    line.className = "dictrow";
    const input = document.createElement("input");
    input.className = "dicttext";
    input.dir = "auto";
    input.maxLength = 300;
    input.value = value;
    line.append(input, ...buttons);
    return { line, input };
  };
  // Draw everything again.
  const draw = () => {
    // The add box.
    const add = row("", button("Add", () => {
      if (add.input.value.trim()) addFact(add.input.value);
      draw();
    }));
    add.input.placeholder = "Something Islet should know about you";
    const lines = [add.line];
    for (const fact of [...facts()].reverse()) {
      // Change one sentence by typing in it.
      const change = (patch: Partial<Fact>) => saveFacts(facts().map((f) => (f.id === fact.id ? { ...f, ...patch } : f)));
      const item = row(fact.text, button(fact.pinned ? "Unpin" : "Pin", () => { change({ pinned: !fact.pinned }); draw(); }), button("Delete", () => { saveFacts(facts().filter((f) => f.id !== fact.id)); draw(); }));
      item.input.onchange = () => { if (item.input.value.trim()) change({ text: item.input.value.trim() }); };
      lines.push(item.line);
    }
    // Forget everything asks once more.
    const clear = button("Forget everything", () => {
      if (clear.textContent === "Click again to forget everything") {
        saveFacts([]);
        draw();
      } else clear.textContent = "Click again to forget everything";
    });
    box.replaceChildren(...lines, clear);
  };
  draw();
  return box;
}
