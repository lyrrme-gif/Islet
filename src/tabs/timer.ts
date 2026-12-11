// timer.ts: the Timer tab. It has three MODES, chosen with the small pill at the top left: Timer (a countdown; quick choices 5 10 25 45 60 minutes, scrolling sets single minutes), Pomodoro (focus time, short breaks and a long break after a few rounds; the lengths are in Settings) and Stopwatch (counts up). Left: the mode pill, the big time, a status line and a thin progress bar. Right: the Start / Pause button, a round Reset button and, under them, the quick choices (Timer), the round dots (Pomodoro) or nothing (Stopwatch). Ideas taken from Lyra's timer tab (quick minutes, scroll, "Rings at"), but here it all runs in the page (no backend) and has its own look (timer.css).
// The timer itself (its state and what changes it) lives in timerStore.ts, shared with the Timer widget on Home. This file only draws it and sends the button presses to the store. The page is only painted while it is on screen.

// Bring in the Tab type, so the checker knows what a tab must have.
import type { Tab } from "./tabs";
// Bring in the shared timer.
import { MODES, MODE_LABELS, PHASE_LABELS, PRESETS, choose, clockText, defaultMinutes, elapsed, initTimer, onTimer, pressGo, pressReset, phaseAfter, progress, remaining, ringText, setMode, stopwatchText, timerState } from "./timerStore";

// The page's parts. They are found once, in build(), and then only their text and size change.
// The box of the whole page (the mode, face and phase are written on it as data-attributes for timer.css).
let page: HTMLElement;
// The three mode buttons of the pill.
const modeBtns: HTMLButtonElement[] = [];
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
// The row of round dots (Pomodoro) and the small text under the buttons.
let dotsBox: HTMLElement;
let hintText: HTMLElement;
// The five quick-choice buttons.
const presetBtns: HTMLButtonElement[] = [];

// Is the tab on screen right now? Only then does it paint.
let active = false;
// The browser's number for the waiting animation frame (0 = the paint loop is not running).
let frame = 0;
// How many dots the dot row has now (so it is only rebuilt when the number of rounds changes).
let dotCount = 0;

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
  const { mode, face, minutes, totalMs, endAt, phase, round, rounds } = timerState();
  // The mode, face and part as data-attributes, so timer.css can colour things (a break is green, a paused bar is dim ...).
  page.dataset.mode = mode;
  page.dataset.face = face;
  page.dataset.phase = phase;
  // The mode pill: the chosen mode is lit.
  modeBtns.forEach((btn, i) => (btn.dataset.on = String(MODES[i] === mode)));
  // The big time: a stopwatch counts up (with tenths), the others count down.
  put(timeText, mode === "stopwatch" ? stopwatchText(elapsed(), true) : clockText(remaining()));
  // Stretch the coloured bar to the part of the width that has passed (scaleX only: cheap to animate).
  barFill.style.transform = `scaleX(${progress().toFixed(4)})`;
  // The length in whole minutes (timer and pomodoro), for the status line.
  const len = Math.round((face === "setup" ? minutes * 60_000 : totalMs) / 60_000);
  if (mode === "stopwatch") {
    // The stopwatch has no end: only "Ready", "Running" and "Paused".
    put(statText, face === "setup" ? "Ready \u00b7 counts up" : face === "run" ? "Running" : "Paused");
    put(goBtn, face === "run" ? "Pause" : face === "paused" ? "Resume" : "Start");
    put(hintText, "");
  } else if (mode === "pomodoro") {
    // The name of the part ("Focus", "Short break") leads the status line.
    const name = PHASE_LABELS[phase];
    if (face === "setup") put(statText, `${name} \u00b7 ${len} min`);
    else if (face === "run") put(statText, `${name} \u00b7 until ${ringText(endAt)}`);
    else if (face === "paused") put(statText, `${name} \u00b7 Paused`);
    else put(statText, `${name} over`);
    // After "over" the button starts the next part.
    put(goBtn, face === "run" ? "Pause" : face === "paused" ? "Resume" : face === "done" ? (phaseAfter() === "focus" ? "Focus" : "Break") : "Start");
    put(hintText, `Round ${round} of ${rounds}`);
    // The dots: one per round; a dot is full when its focus part is finished.
    if (dotCount !== rounds) {
      dotCount = rounds;
      dotsBox.replaceChildren(...Array.from({ length: rounds }, () => document.createElement("i")));
    }
    // Finished focus parts: in a focus part the earlier rounds, in a break this round too, and a focus part that just ended counts as well.
    const finished = Math.min(rounds, (phase === "focus" ? round - 1 : round) + (phase === "focus" && face === "done" ? 1 : 0));
    Array.from(dotsBox.children).forEach((dot, i) => {
      (dot as HTMLElement).dataset.on = String(i < finished);
      // The round that is going on gets a ring.
      (dot as HTMLElement).dataset.now = String(i === Math.min(round, rounds) - 1);
    });
  } else {
    // The plain timer.
    if (face === "setup") put(statText, `${len} min \u00b7 Ready`);
    else if (face === "run") put(statText, `Rings at ${ringText(endAt)}`);
    else if (face === "paused") put(statText, "Paused");
    else put(statText, "Time's up");
    put(goBtn, face === "run" ? "Pause" : face === "paused" ? "Resume" : face === "done" ? "Again" : "Start");
    put(hintText, "Scroll to set minutes");
  }
  // Screen readers read the Reset button's name, and its job changes with the mode and the face.
  resetBtn.setAttribute("aria-label", mode === "stopwatch" ? "Reset to zero" : mode === "pomodoro" ? "Back to the first round" : face === "setup" ? `Back to ${defaultMinutes()} minutes` : "Cancel timer");
  // Light up the quick choice that matches the chosen length (only in the plain timer, where they can be clicked).
  presetBtns.forEach((btn, i) => {
    // This choice is "on" when its minutes are the chosen length.
    btn.dataset.on = String(mode === "timer" && PRESETS[i] === minutes);
    // The quick choices only work in setup and after Done; they are greyed out otherwise.
    btn.disabled = face === "run" || face === "paused";
  });
}

// One step of the paint loop: ask for the next frame, then paint. It only runs while the tab is on screen AND something is counting (nothing else moves by itself).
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
    // The content. Left: mode pill, time, status, progress bar. Right: the Start button and the round Reset button (an arrow going around, on a 20 x 20 grid), then the row of quick choices (Timer) or the dots (Pomodoro), then the small text.
    page.innerHTML = `
      <div class="tmr-left">
        <div class="tmr-modes">${MODES.map((m) => `<button class="tmr-mode" type="button">${MODE_LABELS[m]}</button>`).join("")}</div>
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
        <div class="tmr-dots"></div>
        <div class="tmr-hint"></div>
      </div>`;
    // Find the parts and remember them.
    timeText = find(".tmr-time");
    statText = find(".tmr-stat");
    barFill = find(".tmr-fill");
    goBtn = find(".tmr-go");
    resetBtn = find(".tmr-reset");
    dotsBox = find(".tmr-dots");
    hintText = find(".tmr-hint");
    // The mode pill: a click chooses that mode.
    page.querySelectorAll<HTMLButtonElement>(".tmr-mode").forEach((btn, i) => {
      modeBtns.push(btn);
      btn.addEventListener("click", () => setMode(MODES[i]));
    });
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
    // Scrolling on the page: one minute shorter (scroll down) or longer (scroll up). Only the plain timer has a length to set. passive: false lets us stop the page from scrolling instead.
    page.addEventListener(
      "wheel",
      (event) => {
        // Only while a length can be chosen.
        const { mode, face, minutes } = timerState();
        if (mode !== "timer" || face === "run" || face === "paused") return;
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
