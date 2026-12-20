// calendarStore.ts: the CALENDAR'S EVENTS, kept in one place (task 139, P5). The Calendar widget on Home reads it (a small dot under every day that has an event, and the next event beside today's date) and the voice engine writes to it ("put the dentist on Friday at 3"). The list is saved in the browser's storage, so it is still there after a restart. Everything here is plain data: no drawing.

// One event: an id that never repeats, its title, when it starts and ends (milliseconds on the computer's clock), and whether it lasts the whole day.
export interface CalEvent {
  id: string;
  title: string;
  start: number;
  end: number;
  allDay: boolean;
}

// The name the list is saved under in the browser's storage.
const KEY = "islet-events";
// The longest title.
export const EVENT_TITLE_MAX = 80;

// The events in memory (the saved text is read once, at start).
let items: CalEvent[] = load();
// The functions that want to hear when the events change (the widget).
const listeners = new Set<() => void>();

// Read the saved events. Nothing saved, or broken text: start empty (never stop the app because of it).
function load(): CalEvent[] {
  try {
    const raw = localStorage.getItem(KEY);
    if (!raw) return [];
    const data: unknown = JSON.parse(raw);
    if (!Array.isArray(data)) return [];
    // Keep only the entries that look right.
    return data
      .filter((e): e is CalEvent => !!e && typeof e.id === "string" && typeof e.title === "string" && typeof e.start === "number" && typeof e.end === "number")
      .map((e) => ({ id: e.id, title: e.title.slice(0, EVENT_TITLE_MAX), start: e.start, end: Math.max(e.start, e.end), allDay: e.allDay === true }));
  } catch {
    return [];
  }
}

// Save the events and tell everybody who is listening.
function commit(): void {
  try {
    localStorage.setItem(KEY, JSON.stringify(items));
  } catch {
    // Storage is full or blocked: the events still work until the app closes.
  }
  listeners.forEach((fn) => fn());
}

// Ask to be told when the events change. Gives back a function that stops the listening.
export function onEvents(fn: () => void): () => void {
  listeners.add(fn);
  return () => listeners.delete(fn);
}

// Add an event. A normal event lasts "minutes" (60 when not said); an all-day event covers the whole day of "start". Gives the new event, or undefined when the title is empty.
export function addEvent(title: string, start: number, minutes = 60, allDay = false): CalEvent | undefined {
  const clean = title.trim().slice(0, EVENT_TITLE_MAX);
  if (!clean || !Number.isFinite(start)) return undefined;
  // An all-day event starts at midnight and ends at the next midnight.
  const from = allDay ? new Date(new Date(start).setHours(0, 0, 0, 0)).getTime() : start;
  const end = allDay ? from + 86_400_000 : from + Math.max(1, minutes) * 60_000;
  const event: CalEvent = { id: `${Date.now()}-${Math.random().toString(36).slice(2, 7)}`, title: clean, start: from, end, allDay };
  items.push(event);
  commit();
  return event;
}

// Delete one event.
export function removeEvent(id: string): boolean {
  const next = items.filter((e) => e.id !== id);
  if (next.length === items.length) return false;
  items = next;
  commit();
  return true;
}

// The events that touch the time between "from" (included) and "to" (not included), earliest first.
export function eventsBetween(from: number, to: number): CalEvent[] {
  return items.filter((e) => e.start < to && e.end > from).sort((a, b) => a.start - b.start);
}

// The next event that has not ended yet (earliest first), or undefined.
export function nextEvent(now: number = Date.now()): CalEvent | undefined {
  return items.filter((e) => e.end > now).sort((a, b) => a.start - b.start)[0];
}

// The days (1 to 31) of one month (0 to 11) that have at least one event. The widget puts a dot under them.
export function eventDays(year: number, month: number): Set<number> {
  const days = new Set<number>();
  const from = new Date(year, month, 1).getTime();
  const to = new Date(year, month + 1, 1).getTime();
  for (const e of eventsBetween(from, to)) {
    // Every day the event touches inside the month.
    const first = Math.max(e.start, from);
    const last = Math.min(e.end - 1, to - 1);
    for (let d = new Date(first); d.getTime() <= last; d.setDate(d.getDate() + 1)) days.add(d.getDate());
  }
  return days;
}

// Find the event a person means by some words (an exact title first, then a title that contains the words), among the events that have not ended. Gives the nearest one.
export function findEvent(query: string, now: number = Date.now()): CalEvent | undefined {
  const q = query.trim().toLowerCase();
  if (!q) return undefined;
  const pool = items.filter((e) => e.end > now).sort((a, b) => a.start - b.start);
  return pool.find((e) => e.title.toLowerCase() === q) ?? pool.find((e) => e.title.toLowerCase().includes(q) || q.includes(e.title.toLowerCase()));
}

// A short text for a start time: "Today 15:30", "Tomorrow 09:00", "Fri 25 Dec 18:00", or without the time for an all-day event.
export function eventWhen(e: CalEvent, now: number = Date.now()): string {
  const d = new Date(e.start);
  const startOfToday = new Date(now).setHours(0, 0, 0, 0);
  const days = Math.round((new Date(d.getFullYear(), d.getMonth(), d.getDate()).getTime() - startOfToday) / 86_400_000);
  const day = days === 0 ? "Today" : days === 1 ? "Tomorrow" : d.toLocaleDateString("en-GB", { weekday: "short", day: "numeric", month: "short" });
  if (e.allDay) return day;
  const time = d.toLocaleTimeString("en-GB", { hour: "2-digit", minute: "2-digit", hour12: false });
  return `${day} ${time}`;
}
