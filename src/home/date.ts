// date.ts: the DATE WIDGET of the Home tab: the weekday on top (small) and the day and month below (big). 2 columns x 1 row. It only does work while it is on screen. Its look is in home.css.

// Bring in the Widget type, so the checker knows what a Home widget must have.
import type { Widget } from "./widgets";

// The text with the weekday (for example "Friday").
let weekdayText: HTMLElement | undefined;
// The text with the day and month (for example "11 December").
let dayText: HTMLElement | undefined;
// What is written right now. We only write again when it is different.
let last = "";
// The number of the repeating timer (so we can stop it). 0 = no timer is running.
let timer = 0;

// Write today's date into the widget (does nothing when it is the same as before).
function paint(): void {
  // Not built yet: nothing to write.
  if (!weekdayText || !dayText) return;
  // Right now.
  const now = new Date();
  // The weekday in full, for example "Friday".
  const weekday = now.toLocaleDateString("en-GB", { weekday: "long" });
  // The day and month, for example "11 December".
  const day = now.toLocaleDateString("en-GB", { day: "numeric", month: "long" });
  // The two texts together are the "key": the same key means the screen is already right.
  const key = `${weekday}|${day}`;
  // Same as before: nothing to do.
  if (key === last) return;
  // Remember it and write both texts.
  last = key;
  weekdayText.textContent = weekday;
  dayText.textContent = day;
}

// The Date widget: its id, its name, its size on the Home grid and the functions that build and run it.
export const dateWidget: Widget = {
  // The name for the code (also used in the saved layout, so never change it).
  id: "date",
  // The name people read.
  label: "Date",
  // The three sizes on the Home grid (columns x rows): small 1 x 1 (weekday and day number), medium 2 x 1, big 2 x 2 (a huge day number).
  sizes: [
    { id: "small", cols: 1, rows: 1 },
    { id: "medium", cols: 2, rows: 1 },
    { id: "big", cols: 2, rows: 2 },
  ],
  // Builds the box once.
  build: () => {
    // Make the box.
    const box = document.createElement("div");
    // Its class, so home.css can style it.
    box.className = "wdate";
    // Two lines: the weekday and the day with the month.
    box.innerHTML = `<div class="wdate-weekday"></div><div class="wdate-day"></div>`;
    // Find the two lines and remember them.
    weekdayText = box.querySelector<HTMLElement>(".wdate-weekday") ?? undefined;
    dayText = box.querySelector<HTMLElement>(".wdate-day") ?? undefined;
    // Write the date once, so the box is never empty.
    paint();
    // Give the box back to home.ts.
    return box;
  },
  // Called by home.ts: true = on screen (check the date every 30 seconds, because midnight can pass), false = not (stop the timer).
  setActive: (on) => {
    // Always stop an old timer first, so there is never more than one.
    window.clearInterval(timer);
    // 0 = no timer.
    timer = 0;
    // Not on screen: nothing more to do.
    if (!on) return;
    // Show the date at once, then check again every 30 seconds.
    paint();
    timer = window.setInterval(paint, 30000);
  },
};
