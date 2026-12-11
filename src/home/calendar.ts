// calendar.ts: the CALENDAR WIDGET of the Home tab: a small month grid (this month, today marked). 2 columns x 2 rows. The week starts on Monday. It only does work while it is on screen. Its look is in home.css.

// Bring in the Widget type, so the checker knows what a Home widget must have.
import type { Widget } from "./widgets";

// The month title (for example "December 2026").
let titleText: HTMLElement | undefined;
// The 42 day cells (6 weeks x 7 days: the most a month can need).
let cells: HTMLElement[] = [];
// What is written right now (the date as text). We only write again when the day changed.
let last = "";
// The number of the repeating timer (so we can stop it). 0 = no timer is running.
let timer = 0;

// Write this month into the widget (does nothing when the day is the same as before).
function paint(): void {
  // Not built yet: nothing to write.
  if (!titleText) return;
  // Right now.
  const now = new Date();
  // The year, month (0 to 11) and day of today.
  const year = now.getFullYear();
  const month = now.getMonth();
  const today = now.getDate();
  // The same day as last time: the screen is already right.
  const key = `${year}-${month}-${today}`;
  if (key === last) return;
  // Remember it.
  last = key;
  // The title, for example "December 2026".
  titleText.textContent = now.toLocaleDateString("en-GB", { month: "long", year: "numeric" });
  // How many empty cells come before the 1st: getDay() gives Sunday = 0 ... Saturday = 6, and "+ 6, % 7" turns it into Monday = 0 ... Sunday = 6.
  const lead = (new Date(year, month, 1).getDay() + 6) % 7;
  // How many days this month has: day 0 of the NEXT month is the last day of this one.
  const days = new Date(year, month + 1, 0).getDate();
  // Fill every cell: cell number i shows day (i - lead + 1), or nothing when that is before the 1st or after the last day.
  cells.forEach((cell, i) => {
    // The day this cell shows (zero or less, or more than the month has, means "empty").
    const day = i - lead + 1;
    const valid = day >= 1 && day <= days;
    // The text: the number, or nothing.
    cell.textContent = valid ? String(day) : "";
    // Mark today (home.css draws a circle round it).
    cell.dataset.today = valid && day === today ? "true" : "false";
  });
}

// The Calendar widget: its id, its name, its size on the Home grid and the functions that build and run it.
export const calendarWidget: Widget = {
  // The name for the code (also used in the saved layout, so never change it).
  id: "calendar",
  // The name people read.
  label: "Calendar",
  // The three sizes on the Home grid (columns x rows): small 2 x 1 (this week as one strip), medium 2 x 2 (the month), big 4 x 2 (the month and today's date beside it).
  sizes: [
    { id: "small", cols: 2, rows: 1 },
    { id: "medium", cols: 2, rows: 2 },
    { id: "big", cols: 4, rows: 2 },
  ],
  // Builds the box once.
  build: () => {
    // Make the box.
    const box = document.createElement("div");
    // Its class, so home.css can style it.
    box.className = "wcal";
    // The weekday letters (Monday first), one small box each.
    const letters = ["M", "T", "W", "T", "F", "S", "S"].map((letter) => `<span class="wcal-head">${letter}</span>`).join("");
    // 42 empty day boxes (filled by paint()).
    const blanks = Array.from({ length: 42 }, () => `<span class="wcal-day"></span>`).join("");
    // The title on top, then the grid with the weekday letters and the days.
    box.innerHTML = `<div class="wcal-title"></div><div class="wcal-grid">${letters}${blanks}</div>`;
    // Find the title and the 42 day boxes and remember them.
    titleText = box.querySelector<HTMLElement>(".wcal-title") ?? undefined;
    cells = Array.from(box.querySelectorAll<HTMLElement>(".wcal-day"));
    // Write the month once, so the box is never empty.
    paint();
    // Give the box back to home.ts.
    return box;
  },
  // Called by home.ts: true = on screen (check the day every minute, because midnight can pass), false = not (stop the timer).
  setActive: (on) => {
    // Always stop an old timer first, so there is never more than one.
    window.clearInterval(timer);
    // 0 = no timer.
    timer = 0;
    // Not on screen: nothing more to do.
    if (!on) return;
    // Show the month at once, then check again every minute.
    paint();
    timer = window.setInterval(paint, 60000);
  },
};
