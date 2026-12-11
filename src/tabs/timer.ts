// timer.ts: the Timer tab, a countdown. Left: a small caption, the big time and a status line ("25 min · Ready", "Rings at 14:32" ...), with a thin progress bar under it. Right: the Start / Pause button, a round Reset button and five quick choices (5 10 25 45 60 minutes). Scrolling on the page sets single minutes (1 to 180). Ideas taken from Lyra's timer tab (quick minutes, scroll, "Rings at"), but here it all runs in the page (no backend) and has its own look (timer.css).
// The timer itself (its state and what changes it) lives in timerStore.ts, shared with the Timer widget on Home. This file only draws it and sends the button presses to the store. The page is only painted while it is on screen.

// Bring in the Tab type, so the checker knows what a tab must have.
import type { Tab } from "./tabs";
// Bring in the shared timer.
import { PRESETS, choose, clockText, defaultMinutes, initTimer, onTimer, pressGo, pressReset, progress, remaining, ringText, timerState } from "./timerStore";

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

// Write a text only when it changed (painting runs about 60 times a second, most of the time nothing changes).
function put(el: HTMLElement, text: string): void {
  // Only touch the page when the text is different.
  if (el.textContent !== text) el.textContent = text;
}

// Show the timer on the page: the time, the status, the progress bar and the buttons.
function paint(): void {
  // Nothing to paint before the page is built.
  if (!page) return;
  // The state of the shared timer.
  const { face, minutes, totalMs, endAt } = timerState();
  // The face as a data-attribute, so timer.css can colour things (for example the bar while paused).
  page.dataset.face = face;
  // The big time.
  put(timeText, clockText(remaining()));
  // Stretch the coloured bar to the part of the width that has passed (scaleX only: cheap to animate).
  barFill.style.transform = `scaleX(${progress().toFixed(4)})`;
  // The length of the timer in whole minutes, for the status line.
  const len = Math.round((face === "setup" ? minutes * 60_000 : totalMs) / 60_000);
  // The caption, the status line and the main button's word, per face.
  if (face === "setup") {
    // Waiting: show the length and "Ready".
    put(capText, "Timer");
    put(statText, `${len} min \u00b7 Ready`);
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
  // Screen readers read the Reset button's name, and its job changes: it cancels a timer, or puts the length back to the default in setup.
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
  const want = active && timerState().face === "run";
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
    // Take the default length from the settings (once for the whole app).
    initTimer();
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
        const { face, minutes } = timerState();
        if (face === "run" || face === "paused") return;
        // Do not scroll anything else.
        event.preventDefault();
        // Down = shorter, up = longer.
        choose(minutes + (event.deltaY + event.deltaX > 0 ? -1 : 1));
      },
      { passive: false },
    );
    // Whenever the shared timer changes (here, in the widget, or because it reached zero): start or stop the loop and paint.
    onTimer(syncLoop);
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
