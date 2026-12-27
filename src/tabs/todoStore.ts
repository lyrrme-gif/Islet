// todoStore.ts: the to-do list, kept in ONE place so the To-do tab and (later) the To-do widget on Home always show the same list. The list is saved in the browser's storage, so it is still there after a restart. Everything here is plain data: no drawing.

// One to-do: a number that never repeats (its id), the words, whether it is ticked, and when it was added (milliseconds on the computer's clock).
export interface Todo {
  id: string; // a name that is different for every to-do
  text: string; // what the person typed
  done: boolean; // true = ticked
  at: number; // when it was added (used to keep the order)
  due?: number; // optional: the moment it is due (milliseconds on the computer's clock)
  reminded?: boolean; // true once the reminder pop-up was shown for it (so it shows only once)
  list?: string; // optional: the name of the list it belongs to ("Shopping"); no name = the plain to-do list
}

// The name the list is saved under in the browser's storage.
const KEY = "islet-todos";
// The longest text a to-do can have (the typing field stops at the same number).
export const TODO_MAX = 120;
// The longest list name.
export const LIST_MAX = 24;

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
      
      .map((it) => ({ id: it.id, text: it.text.slice(0, TODO_MAX), done: it.done, at: it.at, ...(typeof (it as Todo).list === "string" && (it as Todo).list ? { list: ((it as Todo).list as string).slice(0, LIST_MAX) } : {}), ...(typeof it.due === "number" ? { due: it.due, reminded: it.reminded === true } : {}) }));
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
export function addTodo(text: string, due?: number, list?: string): Todo | undefined {
  // Remove the spaces around the words and cut it to the longest allowed text.
  const clean = text.trim().slice(0, TODO_MAX);
  // Nothing typed: nothing to add.
  if (!clean) return undefined;
  // The list name (none = the plain to-do list).
  const listName = (list ?? "").trim().slice(0, LIST_MAX);
  // The time doubles as the id; the random part keeps two quick adds apart.
  const now = Date.now();
  const item: Todo = { id: `${now}-${Math.random().toString(36).slice(2, 7)}`, text: clean, done: false, at: now, ...(listName ? { list: listName } : {}), ...(typeof due === "number" && Number.isFinite(due) ? { due, reminded: false } : {}) };
  items.push(item);
  commit();
  return item;
}

// Lower case and no spaces around, so "Milk " and "milk" match.
function norm(text: string): string {
  return text.trim().toLowerCase();
}

// Does a to-do belong to the asked list? (No list asked = every list matches.)
function inList(it: Todo, list?: string): boolean {
  return !list || norm(it.list ?? "") === norm(list);
}

// The names of all lists that have at least one to-do (without the plain list).
export function listNames(): string[] {
  const names = new Map<string, string>();
  for (const it of items) if (it.list && !names.has(norm(it.list))) names.set(norm(it.list), it.list);
  return [...names.values()];
}

// Find the to-do a person means by some words: an exact match first, then one that contains the words (or the words contain it). Only open ones, unless includeDone. Gives the best one, or undefined.
export function findTodo(query: string, list?: string, includeDone = false): Todo | undefined {
  // The words to look for.
  const q = norm(query);
  if (!q) return undefined;
  // The candidates: in the list, open (or all).
  const pool = items.filter((it) => (includeDone || !it.done) && inList(it, list));
  // Exact first.
  const exact = pool.find((it) => norm(it.text) === q);
  if (exact) return exact;
  // Then the shortest that contains the words (the closest one), or is contained in them.
  const loose = pool.filter((it) => norm(it.text).includes(q) || q.includes(norm(it.text)));
  return loose.sort((a, b) => a.text.length - b.text.length)[0];
}

// The to-dos of one list (or of every list when none is asked), open ones first, like the tab shows them.
export function todosOf(list?: string): Todo[] {
  return getTodos().filter((it) => inList(it, list));
}

// Delete every ticked to-do of one list only (the tab's "Clear done" clears all lists).
export function clearDoneIn(list?: string): number {
  const next = items.filter((x) => !(x.done && inList(x, list)));
  const removed = items.length - next.length;
  if (removed === 0) return 0;
  items = next;
  commit();
  return removed;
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

// Mark one to-do as reminded (the pop-up was shown), and save. Ticking it does not need this.
export function markReminded(id: string): void {
  // Find it.
  const it = items.find((x) => x.id === id);
  // Not there, or already marked: nothing to do.
  if (!it || it.reminded) return;
  it.reminded = true;
  commit();
}

// The open to-dos that have a due time and were not reminded yet, soonest first. The reminder pop-up uses this.
export function pendingReminders(): Todo[] {
  return items.filter((x) => !x.done && typeof x.due === "number" && !x.reminded).sort((a, b) => (a.due as number) - (b.due as number));
}

// A short text for a due time: "18:30" for today, "Tomorrow 18:30", or "14 Dec 18:30".
export function dueLabel(due: number): string {
  const d = new Date(due);
  const time = d.toLocaleTimeString([], { hour: "2-digit", minute: "2-digit", hour12: false });
  const start = new Date(); start.setHours(0, 0, 0, 0);
  const days = Math.round((new Date(d.getFullYear(), d.getMonth(), d.getDate()).getTime() - start.getTime()) / 86400000);
  if (days === 0) return time;
  if (days === 1) return `Tomorrow ${time}`;
  return ` ${d.toLocaleString([], { month: "short" })} ${time}`;
}

// Another window (a desktop widget or the island) saved the list: read it again, so neither overwrites the other.
window.addEventListener("storage", (e) => { if (e.key === KEY) { items = load(); listeners.forEach((fn) => fn()); } });
