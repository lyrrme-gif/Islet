// timer.ts: the Timer tab, a countdown. Left: a small caption, the big time and a status line ("25 min · Ready", "Rings at 14:32" ...), with a thin progress bar under it. Right: the Start / Pause button, a round Reset button and five quick choices (5 10 25 45 60 minutes). Scrolling on the page sets single minutes (1 to 180). Ideas taken from Lyra's timer tab (quick minutes, scroll, "Rings at"), but here it all runs in the page (no backend) and has its own look (timer.css).
// The countdown is kept as an END TIME (a moment on the clock), not as a counter, so it stays correct while the tab is hidden or the island is closed. The page is only painted while it is on screen.

// Bring in the Tab type, so the checker knows what a tab must have.
import type { Tab } from "./tabs";
// Bring in getSetting (read one setting), so "Rings at" uses the same 12 / 24-hour format as the Clock tab and the default length comes from the settings, and onSettingChange (hear when a setting changes).
import { getSetting, onSettingChange } from "../settingsStore";

// The quick choices on the right, in minutes.
const PRESETS = [5, 10, 25, 45, 60];
// The longest timer that can be set (3 hours), in minutes.
const MAX_MIN = 180;

// The default length from the settings (Tabs > "Timer: default length"), as a whole number of minutes between 1 and the longest timer. It is what the timer starts with and what the round button goes back to in setup.
function defaultMinutes(): number {
  // Number() turns the stored value into a number, round() makes it whole, and a missing value falls back to 25.
  const wanted = Math.round(Number(getSetting("timerMinutes")) || 25);
  // Keep it between 1 minute and 3 hours.
  return Math.min(MAX_MIN, Math.max(1, wanted));
}

// The four faces of the timer: "setup" = waiting to start, "run" = counting down, "paused" = stopped in the middle, "done" = reached zero.
type Face = "setup" | "run" | "paused" | "done";

// The timer's state. Everything else is worked out from these.
// The chosen length in minutes (what Start uses).
let minutes = 25;
// The face right now.
let face: Face = "setup";
// The length of the timer that is running or paused, in milliseconds.
let totalMs = 0;
// When it reaches zero (milliseconds on the computer's clock). Only used while it runs.
let endAt = 0;
// How much was left when it was paused, in milliseconds. Only used while paused.
let leftMs = 0;
// The id of the waiting "reached zero" alarm (so Pause or Reset can cancel it). 0 = none.
let doneTimer = 0;

// The page's parts. They are found once, in build(), and then only their text and size change.
// The box of the whole page (the face is written on it as a data-attribute for timer.css).
let page: HTMLElement;
// The small caption above the time ("Timer").
let capText: HTMLElement;
// The big time ("25:00").
let timeText: HTMLElement;
// The status line under the time.
let statText: HTMLElement;
// The coloured part of the progress bar (it is stretched from 0 to full width).
let barFill: HTMLElement;
// The Start / Pause / Resume button.
let goBtn: HTMLButtonElement;
// The round Reset button.
let resetBtn: HTMLButtonElement;
// The five quick-choice buttons.
const presetBtns: HTMLButtonElement[] = [];

// Is the tab on screen right now? Only then does it paint.
let active = false;
// The browser's number for the waiting animation frame (0 = the paint loop is not running).
let frame = 0;

// Write a number with two digits (7 becomes "07").
function two(value: number): string {
  // padStart adds a "0" in front until the text is 2 characters long.
  return String(value).padStart(2, "0");
}

// Turn milliseconds into the time on the page: "M:SS"-style "25:00", or "1:05:00" when it is an hour or more. Seconds are rounded UP, so a fresh 25-minute timer shows 25:00 (not 24:59) and 00:00 only shows at the very end.
function clockText(ms: number): string {
  // Whole seconds left, rounded up, never below 0.
  const total = Math.max(0, Math.ceil(ms / 1000));
  // Split them into hours, minutes and seconds.
  const h = Math.floor(total / 3600);
  const m = Math.floor((total % 3600) / 60);
  const s = total % 60;
  // With hours: "1:05:00". Without: "25:00".
  return h > 0 ? `${h}:${two(m)}:${two(s)}` : `${two(m)}:${two(s)}`;
}

// The clock time of a moment, for "Rings at", in the Clock tab's format (24-hour "14:32" or 12-hour "2:32 PM").
function ringText(ms: number): string {
  // Is the 12-hour format chosen in the settings?
  const h12 = getSetting("clockFormat") === "12";
  // Let the browser write hours and minutes in that format.
  return new Date(ms).toLocaleTimeString("en-GB", { hour: h12 ? "numeric" : "2-digit", minute: "2-digit", hour12: h12 });
}

// Milliseconds left right now (for each face).
function remaining(): number {
  // Running: the end time minus now. Paused: what was left. Done: nothing. Setup: the whole chosen length.
  if (face === "run") return Math.max(0, endAt - Date.now());
  if (face === "paused") return leftMs;
  if (face === "done") return 0;
  return minutes * 60_000;
}

// Write a text only when it changed (painting runs about 60 times a second, most of the time nothing changes).
function put(el: HTMLElement, text: string): void {
  // Only touch the page when the text is different.
  if (el.textContent !== text) el.textContent = text;
}

// Show the timer on the page: the time, the status, the progress bar and the buttons.
function paint(): void {
  // Nothing to paint before the page is built.
  if (!page) return;
  // The face as a data-attribute, so timer.css can colour things (for example the bar while paused).
  page.dataset.face = face;
  // Milliseconds left now.
  const left = remaining();
  // The big time.
  put(timeText, clockText(left));
  // How much of the timer has passed, 0 to 1 (setup = nothing yet).
  const done = face === "setup" ? 0 : totalMs > 0 ? 1 - left / totalMs : 1;
  // Stretch the coloured bar to that part of the width (scaleX only: cheap to animate).
  barFill.style.transform = `scaleX(${Math.min(1, Math.max(0, done)).toFixed(4)})`;
  // The length of the timer in whole minutes, for the status line.
  const len = Math.round((face === "setup" ? minutes * 60_000 : totalMs) / 60_000);
  // The caption, the status line and the main button's word, per face.
  if (face === "setup") {
    // Waiting: show the length and "Ready".
    put(capText, "Timer");
    put(statText, `${len} min · Ready`);
    put(goBtn, "Start");
  } else if (face === "run") {
    // Counting down: show when it will ring.
    put(capText, `${len} min timer`);
    put(statText, `Rings at ${ringText(endAt)}`);
    put(goBtn, "Pause");
  } else if (face === "paused") {
    // Paused.
    put(capText, `${len} min timer`);
    put(statText, "Paused");
    put(goBtn, "Resume");
  } else {
    // Reached zero.
    put(capText, `${len} min timer`);
    put(statText, "Time's up");
    put(goBtn, "Again");
  }
  // Screen readers read the button's word as its name, and the Reset button's job changes: it cancels a timer, or puts the length back to the default in setup.
  resetBtn.setAttribute("aria-label", face === "setup" ? `Back to ${defaultMinutes()} minutes` : "Cancel timer");
  // Light up the quick choice that matches the chosen length (only in setup, where they can be clicked).
  presetBtns.forEach((btn, i) => {
    // This choice is "on" when its minutes are the chosen length.
    btn.dataset.on = String(PRESETS[i] === minutes);
    // The quick choices only work in setup and after Done; they are greyed out otherwise.
    btn.disabled = face === "run" || face === "paused";
  });
}

// One step of the paint loop: ask for the next frame, then paint. It only runs while the tab is on screen AND the timer is counting down (nothing else moves by itself).
function loop(): void {
  // Ask the browser to call this again before the next screen frame.
  frame = requestAnimationFrame(loop);
  // Show the time of this moment.
  paint();
}

// Start or stop the paint loop to match the situation (on screen and running = loop; anything else = no loop, just one paint).
function syncLoop(): void {
  // Should the loop run?
  const want = active && face === "run";
  if (want && frame === 0) {
    // Start it.
    frame = requestAnimationFrame(loop);
  } else if (!want && frame !== 0) {
    // Stop it.
    cancelAnimationFrame(frame);
    frame = 0;
  }
  // Paint once now, so the page is right even when nothing loops.
  if (active) paint();
}

// Set the "reached zero" alarm for the current end time. It fires even while the tab is hidden, so the face becomes "done" on time.
function armDone(): void {
  // Cancel an older alarm first.
  window.clearTimeout(doneTimer);
  // Fire when the end time comes (never with a negative delay).
  doneTimer = window.setTimeout(() => {
    // The alarm is used up.
    doneTimer = 0;
    // The timer reached zero.
    face = "done";
    // The loop stops and the page shows "Time's up".
    syncLoop();
  }, Math.max(0, endAt - Date.now()));
}

// The main button: Start (setup), Pause (run), Resume (paused), Again (done).
function pressGo(): void {
  if (face === "setup" || face === "done") {
    // Start a new timer with the chosen length: it ends that many minutes from now.
    totalMs = minutes * 60_000;
    endAt = Date.now() + totalMs;
    face = "run";
    armDone();
  } else if (face === "run") {
    // Pause: remember what is left and cancel the alarm.
    leftMs = Math.max(0, endAt - Date.now());
    window.clearTimeout(doneTimer);
    doneTimer = 0;
    face = "paused";
  } else {
    // Resume: a new end time = now + what was left.
    endAt = Date.now() + leftMs;
    face = "run";
    armDone();
  }
  // Loop on or off, and paint.
  syncLoop();
}

// The Reset button: cancel a timer (back to setup with the same length), or in setup put the length back to the default length from the settings.
function pressReset(): void {
  // In setup there is no timer to cancel: put the length back to the start value.
  if (face === "setup") minutes = defaultMinutes();
  // Cancel the alarm (harmless if there is none).
  window.clearTimeout(doneTimer);
  doneTimer = 0;
  // Back to waiting.
  face = "setup";
  // Loop off, and paint.
  syncLoop();
}

// Choose a length (quick choice or scroll), only while no timer is running or paused. After Done, choosing a length goes back to setup.
function choose(newMinutes: number): void {
  // A running or paused timer keeps its length.
  if (face === "run" || face === "paused") return;
  // Keep it between 1 minute and 3 hours.
  minutes = Math.min(MAX_MIN, Math.max(1, newMinutes));
  // Back to waiting with the new length.
  face = "setup";
  // Paint.
  syncLoop();
}

// Find one element inside the page by its CSS selector. If it is missing the page was built wrong, so say so clearly.
function find<T extends Element>(selector: string): T {
  // Ask the page for it.
  const element = page.querySelector<T>(selector);
  // Not there: a mistake in the page text below, stop with a clear message.
  if (!element) throw new Error(`timer.ts: ${selector} is missing in the page`);
  // Give it back.
  return element;
}

// The Timer tab: its id, its name, its icon (a stopwatch, on a 20 x 20 grid) and the functions that build and run its page.
export const timerTab: Tab = {
  // The name for the code.
  id: "timer",
  // The name people read.
  label: "Timer",
  // The icon: a stopwatch (a circle with a small button on top and one hand). "currentColor" means "use the text colour".
  icon: `<svg viewBox="0 0 20 20" aria-hidden="true"><circle cx="10" cy="11.2" r="6.4" fill="none" stroke="currentColor" stroke-width="1.6"/><path d="M8 2.6h4M10 2.6v2.2M10 8v3.4l2 1.2" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"/></svg>`,
  // Builds the page once, at start.
  build: () => {
    // Make the box of the page.
    page = document.createElement("div");
    // Its class, so timer.css can style it.
    page.className = "tmr";
    // The content. Left: caption, time, status, progress bar. Right: the Start button and the round Reset button (an arrow going around, on a 20 x 20 grid), then the row of quick choices.
    page.innerHTML = `
      <div class="tmr-left">
        <div class="tmr-cap"></div>
        <div class="tmr-time" role="timer"></div>
        <div class="tmr-stat"></div>
        <div class="tmr-bar"><b class="tmr-fill"></b></div>
      </div>
      <div class="tmr-right">
        <div class="tmr-controls">
          <button class="tmr-go" type="button"></button>
          <button class="tmr-reset" type="button"><svg viewBox="0 0 20 20" aria-hidden="true"><path d="M3.5 10a6.5 6.5 0 1 0 2-4.7L3.5 7.2M3.5 3.5v3.7h3.7" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round"/></svg></button>
        </div>
        <div class="tmr-presets">${PRESETS.map((m) => `<button class="tmr-preset" type="button" aria-label="${m} minutes">${m}</button>`).join("")}</div>
        <div class="tmr-hint">Scroll to set minutes</div>
      </div>`;
    // Find the parts and remember them.
    capText = find(".tmr-cap");
    timeText = find(".tmr-time");
    statText = find(".tmr-stat");
    barFill = find(".tmr-fill");
    goBtn = find(".tmr-go");
    resetBtn = find(".tmr-reset");
    // The quick choices: remember each one and make a click choose its minutes.
    page.querySelectorAll<HTMLButtonElement>(".tmr-preset").forEach((btn, i) => {
      // Remember it (paint lights up the chosen one).
      presetBtns.push(btn);
      // A click chooses its length.
      btn.addEventListener("click", () => choose(PRESETS[i]));
    });
    // The main button and the Reset button.
    goBtn.addEventListener("click", pressGo);
    resetBtn.addEventListener("click", pressReset);
    // Scrolling on the page: one minute shorter (scroll down) or longer (scroll up). passive: false lets us stop the page from scrolling instead.
    page.addEventListener(
      "wheel",
      (event) => {
        // Only while a length can be chosen.
        if (face === "run" || face === "paused") return;
        // Do not scroll anything else.
        event.preventDefault();
        // Down = shorter, up = longer.
        choose(minutes + (event.deltaY + event.deltaX > 0 ? -1 : 1));
      },
      { passive: false },
    );
    // Start with the default length from the settings.
    minutes = defaultMinutes();
    // When the default length is changed in the settings window, use it at once. Only in setup (where the length is chosen): a running, paused or finished timer keeps its own length.
    onSettingChange((id) => {
      // Only the default length setting matters here, and only while waiting to start.
      if (id !== "timerMinutes" || face !== "setup") return;
      // Take the new default.
      minutes = defaultMinutes();
      // Show it (the page paints only while it is on screen).
      syncLoop();
    });
    // Show the starting look once, so the page is never empty.
    paint();
    // Give the page back to tabs.ts.
    return page;
  },
  // Called by tabs.ts: true = the Timer is on screen, false = it is not. The countdown itself keeps going either way (it is an end time); only the painting stops.
  setActive: (on) => {
    // Remember it.
    active = on;
    // Loop on or off to match.
    syncLoop();
  },
};
