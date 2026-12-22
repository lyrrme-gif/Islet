// calendar.ts (engine tools): THE CALENDAR TOOLS OF THE VOICE ENGINE (task 139, P5): put an event in the calendar, read what is coming, delete an event. They work on calendarStore.ts, which the Calendar widget on Home shows (a dot under the day, the next event beside the date). An event can also ask for a reminder some minutes before it starts: that is a to-do with a due time, so the existing reminder pop-up rings it. The rows are in enginepage.rs.

// Register an action with the bridge.
import { registerEngineAction } from "../engineActions";
// The calendar's events.
import { addEvent, removeEvent, eventsBetween, findEvent, eventWhen, EVENT_TITLE_MAX } from "../calendarStore";
// A reminder is a to-do with a due time.
import { addTodo, removeTodo } from "../tabs/todoStore";
// The view on the island.
import { viewsOn, showList } from "./views";
// Reading the model's arguments.
import { num, str, parseWhen, parseDay } from "./args";

// The most events one read-out lists (the answer is shown as a subtitle).
const MAX_READ = 8;
// The longest stretch a read-out covers, in days.
const MAX_DAYS = 31;

// event_add: an event with a start time ("YYYY-MM-DD HH:MM") or a whole day ("YYYY-MM-DD").
registerEngineAction("event_add", (args) => {
  // The title.
  const title = str(args, "title").slice(0, EVENT_TITLE_MAX);
  if (!title) return { ok: false, text: "I need a title for the event." };
  // The time: a day and a clock time, or a whole day.
  const when = str(args, "when");
  const day = parseDay(when);
  const start = day ?? parseWhen(when);
  if (start === undefined) return { ok: false, text: 'I need "when" as YYYY-MM-DD HH:MM, or YYYY-MM-DD for a whole day.' };
  // How long (60 minutes when not said).
  const minutes = Math.min(24 * 60, Math.max(1, num(args, "duration_minutes") ?? 60));
  const event = addEvent(title, start, minutes, day !== undefined);
  if (!event) return { ok: false, text: "The event could not be saved." };
  // An optional reminder before it starts (not for whole-day events, and not in the past).
  const before = num(args, "remind_minutes_before");
  let reminded = "";
  let reminderId: string | undefined;
  if (before !== undefined && before >= 0 && !event.allDay && event.start - before * 60_000 > Date.now()) {
    reminderId = addTodo(title, event.start - before * 60_000)?.id;
    reminded = ` with a reminder ${before} minutes before`;
  }
  const label = eventWhen(event);
  return { ok: true, text: `Added "${title}" on ${label}${reminded}.`, chip: { text: `${title} · ${label}`, icon: "calendar", tone: "good" }, undo: () => { removeEvent(event.id); if (reminderId) removeTodo(reminderId); return { ok: true, text: "Undone. The event is removed.", chip: { text: "Event removed", icon: "cross", tone: "info" as const } }; } };
});

// event_list: what is in the calendar from a day on, for a number of days (today, 1 day, when not said).
registerEngineAction("event_list", (args) => {
  // The first day (today when not said).
  const from = parseDay(str(args, "from")) ?? new Date().setHours(0, 0, 0, 0);
  const days = Math.min(MAX_DAYS, Math.max(1, Math.round(num(args, "days") ?? 1)));
  const found = eventsBetween(from, from + days * 86_400_000);
  if (viewsOn()) showList("Planned", found.map((e) => ({ text: e.title, note: eventWhen(e) })), "Nothing is planned then.", "calendar");
  if (found.length === 0) return { ok: true, text: "Nothing is planned then.", chip: viewsOn() ? undefined : { text: "Nothing planned", icon: "calendar", tone: "info" as const } };
  const lines = found.slice(0, MAX_READ).map((e) => `${e.title} (${eventWhen(e)})`);
  const more = found.length > MAX_READ ? `, and ${found.length - MAX_READ} more` : "";
  return { ok: true, text: `${found.length} planned: ${lines.join(", ")}${more}.`, chip: viewsOn() ? undefined : { text: `${found.length} planned`, icon: "calendar", tone: "info" as const } };
});

// event_remove: delete the event that fits the words (the nearest one that has not ended).
registerEngineAction("event_remove", (args) => {
  const found = findEvent(str(args, "title"));
  if (!found) return { ok: false, text: `I did not find an event called "${str(args, "title")}".` };
  removeEvent(found.id);
  return { ok: true, text: `Removed "${found.title}".`, chip: { text: "Event removed", icon: "cross", tone: "info" } };
});
