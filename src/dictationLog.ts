// dictationLog.ts: DICTATION HISTORY AND STATISTICS (task 142). Both are optional and stay on this PC only (the window's own storage). The settings window shows them.

// The settings.
import { getSetting } from "./settingsStore";

// One finished dictation: when (milliseconds) and the words.
type Entry = { at: number; text: string };
// The totals: how many dictations, words and seconds of talking.
type Totals = { count: number; words: number; seconds: number };

// Where they are kept.
const HISTORY_KEY = "islet.dictationHistory";
const TOTALS_KEY = "islet.dictationTotals";

// Read a saved value; anything missing or damaged gives the fallback.
function read<T>(key: string, fallback: T): T {
  try {
    return (JSON.parse(localStorage.getItem(key) ?? "null") as T) ?? fallback;
  } catch {
    return fallback;
  }
}

// Save a value; a full storage must not break dictation.
function write(key: string, value: unknown): void {
  try {
    localStorage.setItem(key, JSON.stringify(value));
  } catch {
    // Nothing to do.
  }
}

// The kept history, newest first, without entries older than the setting allows (0 days = forever), at most 200.
function history(): Entry[] {
  const days = Number(getSetting("dictationHistoryDays"));
  const oldest = days > 0 ? Date.now() - days * 86_400_000 : 0;
  return read<Entry[]>(HISTORY_KEY, []).filter((e) => e.at >= oldest).slice(0, 200);
}

// Remember one finished dictation, as far as the two switches allow.
export function recordDictation(text: string, seconds: number): void {
  if (getSetting("dictationHistory") !== "off") write(HISTORY_KEY, [{ at: Date.now(), text }, ...history()].slice(0, 200));
  if (getSetting("dictationStats") !== "off") {
    const totals = read<Totals>(TOTALS_KEY, { count: 0, words: 0, seconds: 0 });
    write(TOTALS_KEY, { count: totals.count + 1, words: totals.words + text.split(/\s+/).filter(Boolean).length, seconds: totals.seconds + seconds });
  }
}

// One element with plain text (never read as code).
function el(tag: string, cls: string, text = ""): HTMLElement {
  const e = document.createElement(tag);
  e.className = cls;
  e.textContent = text;
  return e;
}

// The panel in Settings: the totals, the last dictations with Copy, and Clear.
export function makeDictationLog(): HTMLElement {
  const box = el("div", "keybox dictlog");
  // Draw (again after Clear).
  const draw = () => {
    const totals = read<Totals>(TOTALS_KEY, { count: 0, words: 0, seconds: 0 });
    const parts: HTMLElement[] = [];
    if (getSetting("dictationStats") !== "off") parts.push(el("span", "keystatus", `${totals.count} dictations, ${totals.words} words, ${Math.round(totals.seconds / 60)} min of talking`));
    // The 20 newest; Copy puts the whole text on the clipboard.
    for (const entry of history().slice(0, 20)) {
      const row = el("div", "dictrow");
      const copy = el("button", "reset", "Copy") as HTMLButtonElement;
      copy.type = "button";
      copy.onclick = () => void navigator.clipboard.writeText(entry.text).then(() => (copy.textContent = "Copied"));
      const words = el("span", "dicttext", `${new Date(entry.at).toLocaleString()}: ${entry.text}`);
      words.setAttribute("dir", "auto");
      row.append(words, copy);
      parts.push(row);
    }
    const clear = el("button", "reset", "Clear history and totals") as HTMLButtonElement;
    clear.type = "button";
    clear.onclick = () => {
      write(HISTORY_KEY, []);
      write(TOTALS_KEY, { count: 0, words: 0, seconds: 0 });
      draw();
    };
    parts.push(clear);
    box.replaceChildren(...parts);
  };
  draw();
  return box;
}
