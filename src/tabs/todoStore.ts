// todoStore.ts: the to-do list, kept in ONE place so the To-do tab and (later) the To-do widget on Home always show the same list. The list is saved in the browser's storage, so it is still there after a restart. Everything here is plain data: no drawing.

// One to-do: a number that never repeats (its id), the words, whether it is ticked, and when it was added (milliseconds on the computer's clock).
export interface Todo {
  id: string; // a name that is different for every to-do
  text: string; // what the person typed
  done: boolean; // true = ticked
  at: number; // when it was added (used to keep the order)
}

// The name the list is saved under in the browser's storage.
const KEY = "lyrrs-notch-todos";
// The longest text a to-do can have (the typing field stops at the same number).
export const TODO_MAX = 120;

// The list in memory (the saved text is read once, at start).
let items: Todo[] = load();
// The functions that want to hear when the list changes (the tab, the widget).
const listeners = new Set<() => void>();

// Read the saved list. If nothing is saved, or the saved text is broken, start with an empty list (never stop the app because of it).
function load(): Todo[] {
  try {
    // Get the saved text (null when there is none).
    const raw = localStorage.getItem(KEY);
    if (!raw) return [];
    // Turn the text back into a list.
    const data: unknown = JSON.parse(raw);
    if (!Array.isArray(data)) return [];
    // Keep only the entries that look right (so one broken entry cannot break the rest).
    return data
      .filter((it): it is Todo => !!it && typeof it.id === "string" && typeof it.text === "string" && typeof it.done === "boolean" && typeof it.at === "number")
      .map((it) => ({ id: it.id, text: it.text.slice(0, TODO_MAX), done: it.done, at: it.at }));
  } catch {
    // Storage is not available or the text was broken: start empty.
    return [];
  }
}

// Save the list and tell everybody who is listening.
function commit(): void {
  try {
    // Write the list as text.
    localStorage.setItem(KEY, JSON.stringify(items));
  } catch {
    // Storage is full or blocked: the list still works until the app closes.
  }
  // Tell the tab and the widget so they paint the new list.
  listeners.forEach((fn) => fn());
}

// The list, in the order it is shown: open to-dos first (newest at the bottom, like a normal list), then the ticked ones. A copy, so nobody can change the real list by accident.
export function getTodos(): Todo[] {
  // sort keeps the order of "at" inside each group (ticked = 1 goes after open = 0).
  return [...items].sort((a, b) => Number(a.done) - Number(b.done) || a.at - b.at);
}

// How many are open (not ticked) and how many there are in all.
export function todoCounts(): { open: number; total: number } {
  // Count the ones that are not ticked.
  const open = items.filter((it) => !it.done).length;
  return { open, total: items.length };
}

// Add a to-do. Empty text is ignored. The same words twice are allowed (two "call mum" days apart are two things).
export function addTodo(text: string): void {
  // Remove the spaces around the words and cut it to the longest allowed text.
  const clean = text.trim().slice(0, TODO_MAX);
  // Nothing typed: nothing to add.
  if (!clean) return;
  // The time doubles as the id; the random part keeps two quick adds apart.
  const now = Date.now();
  items.push({ id: `${now}-${Math.random().toString(36).slice(2, 7)}`, text: clean, done: false, at: now });
  commit();
}

// Tick or untick one to-do.
export function setTodoDone(id: string, done: boolean): void {
  // Find it.
  const it = items.find((x) => x.id === id);
  // Not there (already deleted) or nothing changes: do nothing.
  if (!it || it.done === done) return;
  it.done = done;
  commit();
}

// Delete one to-do.
export function removeTodo(id: string): void {
  // Keep every to-do except that one.
  const next = items.filter((x) => x.id !== id);
  // Nothing was removed: do nothing.
  if (next.length === items.length) return;
  items = next;
  commit();
}

// Delete every ticked to-do ("Clear done").
export function clearDone(): void {
  // Keep only the open ones.
  const next = items.filter((x) => !x.done);
  // Nothing was ticked: do nothing.
  if (next.length === items.length) return;
  items = next;
  commit();
}

// Ask to be told when the list changes. Gives back a function that stops the listening.
export function onTodos(fn: () => void): () => void {
  // Remember the function.
  listeners.add(fn);
  // The stop function.
  return () => listeners.delete(fn);
}
