// morewidgets.ts: the Next up Home widget (what is coming).
import { el, widget } from "./islandwidgets"; // the shared widget frame
import { nextEvent } from "../calendarStore"; // the next calendar event
import { pendingReminders } from "../tabs/todoStore"; // to-dos with a reminder still to come
import { timerState } from "../tabs/timerStore"; // the running timer
import { readPrayers } from "../engineTools/prayer"; // the prayer times

// ---- Next up: everything that is coming, nearest first ----
let nextBox: HTMLElement; // the widget's box
let prayer: { name: string; at: number } | null = null; // the next prayer, kept until it passes
let prayerAsked = 0; // when the times were last asked for

// "in 5 min", "in 2h 10m", or the day for something far away.
function until(at: number): string {
  const minutes = Math.max(0, Math.ceil((at - Date.now()) / 60_000)); // whole minutes left
  if (minutes < 60) return `${minutes} min`; // under an hour
  if (minutes < 1440) return `${Math.floor(minutes / 60)}h ${minutes % 60}m`; // under a day
  return new Date(at).toLocaleDateString("en", { weekday: "short", day: "numeric" }); // later
}

function paintNext(): void {
  const now = Date.now(); // this moment
  // Ask for the prayer times again when the kept one has passed (at most once a minute).
  if ((!prayer || prayer.at <= now) && now - prayerAsked > 60_000) {
    prayerAsked = now; // remember that we asked
    void readPrayers().then((read) => { prayer = read.next; paintNext(); }).catch(() => {}); // no internet: try again later
  }
  const items: { title: string; at: number }[] = []; // everything that is coming
  if (prayer && prayer.at > now) items.push({ title: prayer.name, at: prayer.at }); // the prayer
  const event = nextEvent(now); // the calendar
  if (event) items.push({ title: event.title, at: event.start });
  for (const todo of pendingReminders()) if (todo.due && todo.due > now) items.push({ title: todo.text, at: todo.due }); // reminders
  const timer = timerState(); // the timer
  if (timer.endAt > now) items.push({ title: "Timer", at: timer.endAt });
  items.sort((a, b) => a.at - b.at); // nearest first
  // One row each; the words are set as plain text because the user typed them.
  const rows = items.slice(0, 4).map((item) => {
    const row = el("div", "iw-next-row", "<span></span><b></b>");
    row.querySelector("span")!.textContent = item.title;
    row.querySelector("b")!.textContent = until(item.at);
    return row;
  });
  nextBox.replaceChildren(el("span", "iw-sub", "Next up"), ...(rows.length ? rows : [el("span", "iw-sub", "Nothing coming")]));
}
export const nextWidget = widget("nextup", "Next up", () => (nextBox = el("div", "iw iw-next")), 5000, paintNext);

