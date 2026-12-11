// timerwidget.ts: the TIMER WIDGET of the Home tab. It shows the same timer as the Timer tab (the state lives in tabs/timerStore.ts), so starting it here also starts it there. Three looks (home.ts writes the size name on the box as data-size, timerwidget.css shows the right parts): small (1 x 1: only the ring with the time, a click starts / pauses), medium (2 x 2: the ring, the status and the Start / Reset buttons) and big (3 x 2: the ring on the left; status, quick minutes and buttons on the right). It only does work while it is on screen.

// Bring in the Widget type, so the checker knows what a Home widget must have.
import type { Widget } from "./widgets";
// Bring in the shared timer.
import { PRESETS, choose, clockText, initTimer, onTimer, pressGo, pressReset, progress, remaining, ringText, timerState } from "../tabs/timerStore";

// The length of the ring's line: a circle with radius 44 (in a 100 x 100 picture) is 2 x pi x 44 long.
const RING = 2 * Math.PI * 44;

// The box and its parts (found once, in build()).
let box: HTMLElement | undefined;
let fill: SVGCircleElement | undefined;
let timeText: HTMLElement | undefined;
let statText: HTMLElement | undefined;
let goBtn: HTMLButtonElement | undefined;
const presetBtns: HTMLButtonElement[] = [];
// Is the widget on screen? Only then it paints.
let active = false;
// The number of the waiting animation frame (0 = the loop is not running).
let frame = 0;

// Write a text only when it changed.
function put(el: HTMLElement, text: string): void {
  if (el.textContent !== text) el.textContent = text;
}

// Show the timer: the ring, the time, the status, the buttons.
function paint(): void {
  if (!box || !fill || !timeText || !statText || !goBtn) return;
  const { face, minutes, totalMs, endAt } = timerState();
  // The face as a data-attribute for the CSS (paused = dim ring, done = full ring).
  box.dataset.face = face;
  put(timeText, clockText(remaining()));
  // The ring empties while the time runs down: the part of the line that is hidden is the part that has passed.
  fill.style.strokeDashoffset = (RING * progress()).toFixed(2);
  // The status line.
  const len = Math.round((face === "setup" ? minutes * 60_000 : totalMs) / 60_000);
  if (face === "setup") put(statText, `${len} min \u00b7 Ready`);
  else if (face === "run") put(statText, `Rings at ${ringText(endAt)}`);
  else if (face === "paused") put(statText, "Paused");
  else put(statText, "Time's up");
  // The main button's word.
  put(goBtn, face === "setup" ? "Start" : face === "run" ? "Pause" : face === "paused" ? "Resume" : "Again");
  // The quick choices: the chosen one is lit, and they only work while no timer runs.
  presetBtns.forEach((btn, i) => {
    btn.dataset.on = String(PRESETS[i] === minutes);
    btn.disabled = face === "run" || face === "paused";
  });
}

// One step of the paint loop (only while on screen and counting down).
function loop(): void {
  frame = requestAnimationFrame(loop);
  paint();
}

// Start or stop the loop to match the situation, and paint once.
function syncLoop(): void {
  const want = active && timerState().face === "run";
  if (want && frame === 0) frame = requestAnimationFrame(loop);
  else if (!want && frame !== 0) {
    cancelAnimationFrame(frame);
    frame = 0;
  }
  if (active) paint();
}

// The Timer widget: its id, its name, its sizes on the Home grid and the functions that build and run it.
export const timerWidget: Widget = {
  // The name for the code (also used in the saved layout, so never change it).
  id: "timer",
  // The name people read.
  label: "Timer",
  // The three sizes (columns x rows): small 1 x 1 (the ring), medium 2 x 2 (ring and buttons), big 3 x 2 (ring, quick minutes and buttons).
  sizes: [
    { id: "small", cols: 1, rows: 1 },
    { id: "medium", cols: 2, rows: 2 },
    { id: "big", cols: 3, rows: 2 },
  ],
  // The smallest (one cell: just the ring) and the biggest (3 x 2 cells) the timer widget may be made.
  limits: { minCols: 1, minRows: 1, maxCols: 3, maxRows: 2 },
  // Builds the box once.
  build: () => {
    // Take the default length from the settings (once for the whole app).
    initTimer();
    box = document.createElement("div");
    box.className = "wtm";
    // The ring (a faint full circle, and the orange part on top), the time in its middle, then the side: status, quick minutes, buttons.
    box.innerHTML = `
      <div class="wtm-dial">
        <svg viewBox="0 0 100 100" aria-hidden="true"><circle class="wtm-back" cx="50" cy="50" r="44"/><circle class="wtm-fill" cx="50" cy="50" r="44" transform="rotate(-90 50 50)"/></svg>
        <div class="wtm-time" role="timer"></div>
      </div>
      <div class="wtm-side">
        <div class="wtm-stat"></div>
        <div class="wtm-presets">${PRESETS.map((m) => `<button type="button" class="wtm-preset" aria-label="${m} minutes">${m}</button>`).join("")}</div>
        <div class="wtm-btns">
          <button type="button" class="wtm-go"></button>
          <button type="button" class="wtm-reset" aria-label="Reset"><svg viewBox="0 0 20 20" aria-hidden="true"><path d="M3.5 10a6.5 6.5 0 1 0 2-4.7L3.5 7.2M3.5 3.5v3.7h3.7" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round"/></svg></button>
        </div>
      </div>`;
    // Find the parts and remember them.
    fill = box.querySelector<SVGCircleElement>(".wtm-fill") ?? undefined;
    timeText = box.querySelector<HTMLElement>(".wtm-time") ?? undefined;
    statText = box.querySelector<HTMLElement>(".wtm-stat") ?? undefined;
    goBtn = box.querySelector<HTMLButtonElement>(".wtm-go") ?? undefined;
    // The ring is one long line; the dash settings let us hide the part that has passed.
    if (fill) fill.style.strokeDasharray = RING.toFixed(2);
    // The quick minutes.
    box.querySelectorAll<HTMLButtonElement>(".wtm-preset").forEach((btn, i) => {
      presetBtns.push(btn);
      btn.addEventListener("click", () => choose(PRESETS[i]));
    });
    // Buttons.
    goBtn?.addEventListener("click", pressGo);
    box.querySelector(".wtm-reset")?.addEventListener("click", pressReset);
    // In the small look the ring is all there is, so a click on it starts or pauses.
    box.querySelector(".wtm-dial")?.addEventListener("click", () => {
      if (box?.dataset.size === "small") pressGo();
    });
    // Any change of the shared timer (here, in the tab, or reaching zero) repaints and starts / stops the loop.
    onTimer(syncLoop);
    paint();
    return box;
  },
  // Called by home.ts: true = on screen, false = not. The countdown itself keeps going either way.
  setActive: (on) => {
    active = on;
    syncLoop();
  },
};
