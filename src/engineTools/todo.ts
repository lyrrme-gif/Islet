// todo.ts (engine tools): THE TO-DO AND LIST TOOLS OF THE VOICE ENGINE (task 139, P3): add things (one or several, to the plain to-do list or to a named list like Shopping), tick them, remove them, read a list. They work on the same store as the To-do tab (tabs/todoStore.ts), so the tab shows every change at once. Each gives its answer a chip on the island ("Added to Shopping", "Done", ...). The matching rows are in enginepage.rs.

// Register an action with the bridge.
import { registerEngineAction } from "../engineActions";
// The to-do store: add, find, tick, remove, read.
import { addTodo, findTodo, setTodoDone, removeTodo, clearDoneIn, todosOf, TODO_MAX, LIST_MAX } from "../tabs/todoStore";
// The view on the island.
import { viewsOn, showList } from "./views";
// Reading the model's arguments.
import { str } from "./args";

// The most things one "add" may carry (a safety net against a runaway answer).
const MAX_ITEMS = 20;
// The most things a read-out lists (the answer is shown as a subtitle).
const MAX_READ = 12;

// The words of a list for people: "Shopping", or "your to-do list" for the plain list.
function listWords(list: string): string {
  return list || "your to-do list";
}

// The list name from the arguments, cut to the longest allowed.
function listOf(args: Record<string, unknown>): string {
  return str(args, "list").slice(0, LIST_MAX);
}

// todo_add: one or several things, to a list.
registerEngineAction("todo_add", (args) => {
  // The things: an "items" list, or a single "text".
  const raw = Array.isArray(args.items) ? args.items : [];
  const many = raw.filter((x): x is string => typeof x === "string").map((x) => x.trim()).filter(Boolean);
  const one = str(args, "text");
  const things = (many.length > 0 ? many : one ? [one] : []).slice(0, MAX_ITEMS);
  // Nothing to add.
  if (things.length === 0) return { ok: false, text: "I need to know what to add." };
  const list = listOf(args);
  // Add each one.
  let added = 0;
  const ids: string[] = [];
  for (const thing of things) {
    const todo = addTodo(thing.slice(0, TODO_MAX), undefined, list);
    if (todo) {
      added++;
      ids.push(todo.id);
    }
  }
  // The chip says how many and where.
  const where = list || "to-do";
  const chip = { text: added === 1 ? `Added to ${where}` : `Added ${added} to ${where}`, icon: "list", tone: "good" as const };
  return { ok: true, text: `Added ${added === 1 ? `"${things[0]}"` : `${added} things`} to ${listWords(list)}.`, chip, undo: () => { for (const id of ids) removeTodo(id); return { ok: true, text: "Undone. The added things are removed.", chip: { text: "Removed", icon: "cross", tone: "info" as const } }; } };
});

// todo_done: tick one thing (or untick it with done: false).
registerEngineAction("todo_done", (args) => {
  const list = listOf(args);
  const done = args.done !== false;
  // Find it (an unticked one to tick it, a ticked one to untick it).
  const found = findTodo(str(args, "text"), list || undefined, !done);
  if (!found || found.done === done) return { ok: false, text: `I did not find "${str(args, "text")}" on ${listWords(list)}.` };
  setTodoDone(found.id, done);
  return { ok: true, text: `${done ? "Ticked" : "Unticked"} "${found.text}".`, chip: { text: done ? "Done" : "Back on the list", icon: "check", tone: "good" }, undo: () => { setTodoDone(found.id, !done); return { ok: true, text: `Undone. "${found.text}" is ${done ? "open again" : "ticked"}.`, chip: { text: done ? "Back on the list" : "Done", icon: "check", tone: "info" as const } }; } };
});

// todo_remove: delete one thing, or clear the ticked ones.
registerEngineAction("todo_remove", (args) => {
  const list = listOf(args);
  // Clear the ticked ones.
  if (args.clear_done === true) {
    const removed = clearDoneIn(list || undefined);
    return removed > 0 ? { ok: true, text: `Cleared ${removed} done.`, chip: { text: `Cleared ${removed} done`, icon: "check", tone: "info" } } : { ok: false, text: "Nothing was ticked." };
  }
  // Delete one (ticked ones too).
  const found = findTodo(str(args, "text"), list || undefined, true);
  if (!found) return { ok: false, text: `I did not find "${str(args, "text")}" on ${listWords(list)}.` };
  removeTodo(found.id);
  return { ok: true, text: `Removed "${found.text}".`, chip: { text: "Removed", icon: "cross", tone: "info" } };
});

// todo_list: read what is on a list (open things).
registerEngineAction("todo_list", (args) => {
  const list = listOf(args);
  // Only the open ones, in the order the tab shows them.
  const open = todosOf(list || undefined).filter((it) => !it.done);
  if (viewsOn()) showList(list || "To-do", open.map((it) => ({ text: it.text, note: list ? "" : it.list })), "Nothing to do.", "todo");
  if (open.length === 0) return { ok: true, text: `${listWords(list)} is empty.`, chip: viewsOn() ? undefined : { text: "Nothing to do", icon: "check", tone: "info" as const } };
  // The first ones, with their list name when no list was asked.
  const lines = open.slice(0, MAX_READ).map((it) => (list || !it.list ? it.text : `${it.text} (${it.list})`));
  const more = open.length > MAX_READ ? `, and ${open.length - MAX_READ} more` : "";
  return { ok: true, text: `${open.length} open: ${lines.join(", ")}${more}.`, chip: viewsOn() ? undefined : { text: `${open.length} to do`, icon: "list", tone: "info" as const } };
});
