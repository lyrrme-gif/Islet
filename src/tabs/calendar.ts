// calendar.ts: the Calendar tab. Left: one month with arrows. Right: the chosen day's events, and a button that opens a small form to add one.
import type { Tab } from "./tabs"; // what a tab is
import { addEvent, eventsBetween, onEvents, removeEvent, EVENT_TITLE_MAX } from "../calendarStore"; // the saved events (the widget reads the same list)

let page: HTMLElement; // the whole tab page
let picked = new Date(); // the chosen day
let adding = false; // is the add form open?
let active = false; // is the tab on screen?
const time = { hour: 9, minute: 0 }; // the start time in the form
let minutesLong = 60; // how long the new event lasts
const LENGTHS = [30, 60, 120, 180]; // the choices of the length bar, in minutes

// Midnight of the day "add" days after "date".
const dayAt = (date: Date, add = 0): Date => new Date(date.getFullYear(), date.getMonth(), date.getDate() + add);
// The events of one day.
const eventsOf = (day: Date) => eventsBetween(day.getTime(), dayAt(day, 1).getTime());
// A clock time like 15:30.
const clock = (ms: number): string => new Date(ms).toLocaleTimeString("en-GB", { hour: "2-digit", minute: "2-digit" });
// One part of the page, found by its class.
const part = <T extends HTMLElement = HTMLElement>(name: string): T => page.querySelector<T>(name)!;
// A small line picture on a 12 x 12 grid.
const icon = (path: string): string => `<svg viewBox="0 0 12 12" aria-hidden="true"><path d="${path}" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"/></svg>`;

// Two digits, like 07.
const two = (value: number): string => String(value).padStart(2, "0");

// Show the chosen time and light the chosen length.
function paintFields(): void {
  part<HTMLInputElement>('[data-unit="hour"]').value = two(time.hour); // the hours
  part<HTMLInputElement>('[data-unit="minute"]').value = two(time.minute); // the minutes
  part(".cal-lengths").style.setProperty("--at", String(LENGTHS.indexOf(minutesLong))); // the pill slides there
  page.querySelectorAll<HTMLElement>("[data-long]").forEach((button) => button.setAttribute("aria-pressed", String(Number(button.dataset.long) === minutesLong))); // the chosen one
}

// Move the hours or the minutes one step up (1) or down (-1). Both go round, minutes in steps of 5.
function step(unit: "hour" | "minute", way: number): void {
  if (unit === "hour") time.hour = (time.hour + way + 24) % 24; // 23 then 0
  else time.minute = ((way > 0 ? Math.floor(time.minute / 5) + 1 : Math.ceil(time.minute / 5) - 1) * 5 + 60) % 60; // the next 5 up or down
  paintFields(); // show it
}

// One part of the time: minus, the number (it can be typed too), plus.
const stepper = (unit: string, name: string): string =>
  `<span class="cal-step" data-step="${unit}"><button type="button" data-way="-1" aria-label="${name} down">${icon("M7.5 2.500 4 6l3.500 3.500")}</button><input data-unit="${unit}" inputmode="numeric" maxlength="2" aria-label="${name}" autocomplete="off" /><button type="button" data-way="1" aria-label="${name} up">${icon("M4.500 2.500 8 6l-3.500 3.500")}</button></span>`;

// Draw the month and the chosen day.
function paint(): void {
  if (!page || !active) return; // nobody sees it
  part(".cal-month b").textContent = picked.toLocaleDateString("en-US", { month: "short", year: "numeric" }); // "Dec 2026", like the widget
  const first = new Date(picked.getFullYear(), picked.getMonth(), 1); // the 1st of the month
  const length = new Date(picked.getFullYear(), picked.getMonth() + 1, 0).getDate(); // how many days it has
  const cells = Math.ceil((first.getDay() + length) / 7) * 7; // whole weeks only
  const today = new Date().toDateString(); // to mark today
  part(".cal-grid").replaceChildren(...Array.from({ length: cells }, (_, i) => {
    const day = dayAt(first, i - first.getDay()); // the first row starts on Sunday
    const cell = document.createElement("button"); // a press chooses it
    cell.type = "button"; // a plain button
    cell.dataset.on = String(day.toDateString() === picked.toDateString()); // chosen: red circle
    cell.dataset.today = String(day.toDateString() === today); // today: red number
    cell.dataset.out = String(day.getMonth() !== picked.getMonth()); // another month: dim
    cell.dataset.busy = String(eventsOf(day).length > 0); // has a dot
    cell.innerHTML = `<span>${day.getDate()}</span>`; // the number
    cell.addEventListener("click", () => { picked = day; paint(); }); // choose it
    return cell; // into the grid
  }));
  part(".cal-day b").textContent = picked.toLocaleDateString("en-GB", { weekday: "long", day: "numeric", month: "short" }); // the chosen day in words
  part(".cal-form").hidden = !adding; // the form only while adding
  part(".cal-list").hidden = adding; // the list steps aside for it
  part(".cal-new").hidden = adding; // and so does the + button
  const rows = eventsOf(dayAt(picked)).map((event) => {
    const row = document.createElement("div"); // one event
    row.className = "cal-event"; // its look
    row.innerHTML = `<p><strong></strong><small></small></p><button type="button" aria-label="Delete event">${icon("M3 3l6 6M9 3l-6 6")}</button>`; // title, time, x
    row.querySelector("strong")!.textContent = event.title; // typed text goes in as text, never as HTML
    row.querySelector("small")!.textContent = event.allDay ? "All day" : `${clock(event.start)} - ${clock(event.end)}`; // when
    row.querySelector("button")!.addEventListener("click", () => removeEvent(event.id)); // delete it
    return row; // into the list
  });
  const none = Object.assign(document.createElement("div"), { className: "cal-none", textContent: "No events" }); // a free day
  part(".cal-list").replaceChildren(...(rows.length ? rows : [none])); // show the events or the words
}

// Go one month back or on. The current month chooses today, any other month its 1st.
function turn(months: number): void {
  const month = new Date(picked.getFullYear(), picked.getMonth() + months, 1); // the 1st of the new month
  const now = new Date(); // today
  picked = month.getMonth() === now.getMonth() && month.getFullYear() === now.getFullYear() ? now : month; // what to choose
  paint(); // show it
}

// Open or close the add form. Opening starts with empty fields and the next full hour.
function setAdding(on: boolean): void {
  adding = on; // remember it
  if (on) { // fresh fields
    part<HTMLInputElement>(".cal-title").value = ""; // no title yet
    part<HTMLInputElement>(".cal-allday").checked = false; // a timed event
    time.hour = (new Date().getHours() + 1) % 24; // the next full hour
    time.minute = 0; // on the hour
    minutesLong = 60; // one hour
    part(".cal-when").inert = false; // usable again
    paintFields(); // show them
  }
  paint(); // show or hide the form
  if (on) part(".cal-title").focus(); // ready to type
}

// Save what the form says on the chosen day.
function save(): void {
  const title = part<HTMLInputElement>(".cal-title"); // the title field
  if (!title.value.trim()) return title.focus(); // no title: stay and ask for one
  const allDay = part<HTMLInputElement>(".cal-allday").checked; // whole day?
  const start = new Date(picked.getFullYear(), picked.getMonth(), picked.getDate(), time.hour, time.minute).getTime(); // day plus time
  addEvent(title.value, start, minutesLong, allDay); // the store saves it and tells everybody
  setAdding(false); // back to the list
}

export const calendarTab: Tab = {
  id: "calendar", // the setting is "tabOn_calendar"
  label: "Calendar", // the name people read
  icon: `<svg viewBox="0 0 20 20" aria-hidden="true" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round"><rect x="3" y="4" width="14" height="13" rx="3.5"/><path d="M3 8.500h14M7 2.500v3M13 2.500v3"/></svg>`, // a calendar page
  build: () => {
    page = document.createElement("div"); // the page
    page.className = "cal"; // its look (calendar.css)
    // Two cards. data-keep-open: a press on an empty part of a card must not close the island.
    page.innerHTML = `
      <section class="cal-card cal-month" data-keep-open>
        <header><b></b><button type="button" class="cal-round" data-turn="-1" aria-label="Previous month">${icon("M7.5 2.500 4 6l3.500 3.500")}</button><button type="button" class="cal-round" data-turn="1" aria-label="Next month">${icon("M4.500 2.500 8 6l-3.500 3.500")}</button></header>
        <div class="cal-week">${[..."SMTWTFS"].map((letter) => `<i>${letter}</i>`).join("")}</div>
        <div class="cal-grid"></div>
      </section>
      <section class="cal-card cal-day" data-keep-open>
        <header><b></b><button type="button" class="cal-round cal-new" aria-label="Add event">${icon("M6 2v8M2 6h8")}</button></header>
        <div class="cal-list"></div>
        <div class="cal-form" hidden>
          <input class="cal-title" type="text" maxlength="${EVENT_TITLE_MAX}" placeholder="Event title" aria-label="Event title" spellcheck="false" autocomplete="off" />
          <div class="cal-when">
            <div class="cal-starts"><span>Starts</span>${stepper("hour", "Hour")}<b>:</b>${stepper("minute", "Minute")}</div>
            <div class="cal-lengths" role="group" aria-label="Lasts"><i></i>${LENGTHS.map((long) => `<button type="button" data-long="${long}">${long < 60 ? `${long} min` : `${long / 60} h`}</button>`).join("")}</div>
          </div>
          <footer><label><input class="cal-allday" type="checkbox" />All day</label><button type="button" class="cal-cancel">Cancel</button><button type="button" class="cal-save">Add</button></footer>
        </div>
      </section>`;
    page.querySelectorAll<HTMLElement>("[data-turn]").forEach((button) => button.addEventListener("click", () => turn(Number(button.dataset.turn)))); // the arrows
    part(".cal-new").addEventListener("click", () => setAdding(true)); // + opens the form
    part(".cal-cancel").addEventListener("click", () => setAdding(false)); // Cancel closes it
    part(".cal-save").addEventListener("click", save); // Add saves
    part<HTMLInputElement>(".cal-allday").addEventListener("change", (event) => { // a whole-day event has no time
      const off = (event.target as HTMLInputElement).checked; // ticked?
      part(".cal-when").inert = off; // grey time and length, no clicks or keys
    });
    page.querySelectorAll<HTMLElement>("[data-long]").forEach((button) => button.addEventListener("click", () => { minutesLong = Number(button.dataset.long); paintFields(); })); // the length bar
    page.querySelectorAll<HTMLElement>("[data-step]").forEach((box) => { // the hours and the minutes
      const unit = box.dataset.step as "hour" | "minute"; // which one
      const field = box.querySelector("input")!; // its number
      box.querySelectorAll<HTMLElement>("[data-way]").forEach((button) => button.addEventListener("click", () => step(unit, Number(button.dataset.way)))); // minus and plus
      box.addEventListener("wheel", (event) => { event.preventDefault(); event.stopPropagation(); step(unit, event.deltaY < 0 ? 1 : -1); }, { passive: false }); // the mouse wheel
      field.addEventListener("focus", () => field.select()); // typing replaces the number
      field.addEventListener("input", () => { // a typed number counts at once
        const value = Number(field.value.replace(/\D/g, "")); // digits only
        time[unit] = Math.min(value, unit === "hour" ? 23 : 59); // kept inside the clock
      });
      field.addEventListener("blur", paintFields); // then it is written with two digits
      field.addEventListener("keydown", (event) => { // the arrow keys
        if (event.key !== "ArrowUp" && event.key !== "ArrowDown") return; // other keys type
        event.preventDefault(); // the cursor stays
        step(unit, event.key === "ArrowUp" ? 1 : -1); // one step
      });
    });
    part(".cal-form").addEventListener("keydown", (event) => { // keys in the form
      event.stopPropagation(); // they are not shortcuts for the island
      if (event.key === "Escape") setAdding(false); // Escape cancels
      if (event.key === "Enter" && (event.target as Element).matches("input")) save(); // Enter in a field adds
    });
    onEvents(paint); // an event was added or removed somewhere
    return page; // tabs.ts puts it in the island
  },
  setActive: (on) => {
    if (on === active) return; // nothing changed
    active = on; // remember it
    if (!on) return; // hidden: nothing runs
    picked = new Date(); // every visit starts at today
    adding = false; // with the form closed
    paint(); // draw it
  },
};
