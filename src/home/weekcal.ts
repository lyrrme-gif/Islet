// weekcal.ts: the CALENDAR Home widget. The month on top with two arrows, one week of days under it, and the chosen day's events at the bottom.
import type { Widget } from "./widgets"; // what a widget is
import { eventsBetween, onEvents, type CalEvent } from "../calendarStore"; // the saved events

let box: HTMLElement; // the widget's box
let picked = new Date(); // the chosen day (red circle)
let followToday = true; // true until the person chooses another day
let timer = 0; // looks for a new day once a minute

// Midnight of the day that is "add" days after "date".
const dayAt = (date: Date, add = 0): Date => new Date(date.getFullYear(), date.getMonth(), date.getDate() + add);
// The events of one day.
const eventsOf = (day: Date): CalEvent[] => eventsBetween(day.getTime(), dayAt(day, 1).getTime());
// A clock time like 15:30.
const clock = (ms: number): string => new Date(ms).toLocaleTimeString("en-GB", { hour: "2-digit", minute: "2-digit" });

// The small size has two faces: the big date, or the week with its events. Chosen by a button in edit mode.
const FACE = "islet-cal-face"; // where the choice is kept
let draft: string | null = null; // chosen in edit mode, not saved yet
export const smallFace = (): string => {
  try { return draft ?? localStorage.getItem(FACE) ?? "date"; } catch { return "date"; } // blocked: the date
};
// The button: switch to the other face (only remembered for now).
export function nextFace(): void {
  draft = smallFace() === "date" ? "week" : "date";
  paint();
}
// Edit mode ends: Done keeps the choice, Escape forgets it.
export function endFace(keep: boolean): void {
  if (keep && draft) {
    try { localStorage.setItem(FACE, draft); } catch { /* blocked: lost at the next start */ }
  }
  draft = null;
  if (box) paint();
}

// Draw the month, the week and the events.
function paint(): void {
  if (followToday) picked = new Date(); // midnight passed: move with it
  box.dataset.face = smallFace(); // which face the small size shows
  // The small size: weekday, month and day number only.
  box.querySelector(".wkc-date em")!.textContent = picked.toLocaleDateString("en-US", { weekday: "short" });
  box.querySelector(".wkc-date span")!.textContent = picked.toLocaleDateString("en-US", { month: "short" });
  box.querySelector(".wkc-date strong")!.textContent = String(picked.getDate());
  box.querySelector("b")!.textContent = picked.toLocaleDateString("en-US", { month: "short", year: "numeric" });
  const sunday = dayAt(picked, -picked.getDay()); // the week starts on Sunday
  box.querySelector(".wkc-week")!.replaceChildren(...Array.from({ length: 7 }, (_, i) => {
    const day = dayAt(sunday, i); // one day of the week
    const cell = document.createElement("button"); // a press chooses it
    cell.type = "button";
    cell.dataset.on = String(day.getDate() === picked.getDate()); // the chosen one is red
    cell.dataset.busy = String(eventsOf(day).length > 0); // has a dot
    cell.innerHTML = `<i>${"SMTWTFS"[i]}</i><span>${day.getDate()}</span>`;
    cell.addEventListener("click", () => choose(day));
    return cell;
  }));
  const rows = eventsOf(dayAt(picked)).map((event) => {
    const row = document.createElement("div"); // one event: a bar, the title, the time
    row.className = "wkc-event";
    row.innerHTML = `<strong></strong><small></small>`;
    row.querySelector("strong")!.textContent = event.title;
    row.querySelector("small")!.textContent = event.allDay ? "All day" : `${clock(event.start)} - ${clock(event.end)}`;
    return row;
  });
  const none = Object.assign(document.createElement("div"), { className: "wkc-none", textContent: "No events" });
  box.querySelector(".wkc-list")!.replaceChildren(...(rows.length ? rows : [none]));
}

// Choose a day. Choosing today starts following the date again.
function choose(day: Date): void {
  picked = day;
  followToday = day.toDateString() === new Date().toDateString();
  paint();
}

// One arrow button: it moves a whole week back (-7) or on (7).
const arrow = (days: number, name: string, path: string): string =>
  `<button type="button" class="wkc-arrow" data-days="${days}" aria-label="${name}"><svg viewBox="0 0 12 12" aria-hidden="true"><path d="${path}" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"/></svg></button>`;

export const weekCalWidget: Widget = {
  id: "weekcal", // saved in the layout, never change
  label: "Calendar",
  // square, wider, widest.
  sizes: [{ id: "small", cols: 2, rows: 2 }, { id: "medium", cols: 3, rows: 2 }, { id: "big", cols: 4, rows: 2 }],
  limits: { minCols: 2, minRows: 2, maxCols: 4, maxRows: 2 },
  build: () => {
    box = document.createElement("div");
    box.className = "wkc";
    box.innerHTML = `<div class="wkc-date"><div><em></em> <span></span></div><strong></strong></div><div class="wkc-head"><b></b>${arrow(-7, "Previous week", "M7.5 2.5 4 6l3.500 3.500")}${arrow(7, "Next week", "M4.500 2.500 8 6l-3.500 3.500")}</div><div class="wkc-week"></div><div class="wkc-list"></div>`;
    box.querySelectorAll<HTMLElement>(".wkc-arrow").forEach((button) => button.addEventListener("click", () => choose(dayAt(picked, Number(button.dataset.days)))));
    onEvents(paint); // an event was added or removed
    paint();
    return box;
  },
  // On screen: draw now and once a minute. Off screen: nothing runs, and next time it shows today again.
  setActive: (on) => {
    clearInterval(timer);
    if (!on) { followToday = true; return; }
    paint();
    timer = window.setInterval(paint, 60_000);
  },
};