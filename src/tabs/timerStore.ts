// timerStore.ts: the TIMER's state and the things that change it, in one place. The Timer tab (tabs/timer.ts) and the Timer widget on Home (home/timerwidget.ts) both read it, so they always show the same timer: start it in one, and the other already counts. Later the closed pill can read it too.
// The countdown is kept as an END TIME (a moment on the computer's clock), not as a counter, so it stays correct while nothing is on screen.

// Read one setting (the default length) and hear when it changes.
import { getSetting, onSettingChange } from "../settingsStore";

// The quick choices, in minutes.
export const PRESETS = [5, 10, 25, 45, 60];
// The longest timer that can be set (3 hours), in minutes.
export const MAX_MIN = 180;

// The four faces of the timer: "setup" = waiting to start, "run" = counting down, "paused" = stopped in the middle, "done" = reached zero.
export type Face = "setup" | "run" | "paused" | "done";

// The default length from the settings (Tabs > "Timer: default length"), a whole number of minutes between 1 and the longest timer.
export function defaultMinutes(): number {
  // Number() turns the stored value into a number, round() makes it whole, and a missing value falls back to 25.
  const wanted = Math.round(Number(getSetting("timerMinutes")) || 25);
  // Keep it between 1 minute and 3 hours.
  return Math.min(MAX_MIN, Math.max(1, wanted));
}

// The timer's state. Everything else is worked out from these.
// The chosen length in minutes (what Start uses). It starts at 25 and takes the real default in initTimer() (the settings are not loaded yet when this file is first read).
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

// Everyone who wants to hear about a change (the tab, the widget).
const listeners = new Set<() => void>();

// Has initTimer() run?
let started = false;
// Take the default length from the settings, once. The tab and the widget both call this when they are built (the settings are loaded by then).
export function initTimer(): void {
  if (started) return;
  started = true;
  minutes = defaultMinutes();
}

// Tell everybody that something changed.
function emit(): void {
  for (const listener of listeners) listener();
}

// Listen for changes. Gives back a function that stops listening.
export function onTimer(listener: () => void): () => void {
  listeners.add(listener);
  return () => listeners.delete(listener);
}

// A read-only look at the state, for painting.
export function timerState(): { face: Face; minutes: number; totalMs: number; endAt: number } {
  return { face, minutes, totalMs, endAt };
}

// Milliseconds left right now (for each face).
export function remaining(): number {
  // Running: the end time minus now. Paused: what was left. Done: nothing. Setup: the whole chosen length.
  if (face === "run") return Math.max(0, endAt - Date.now());
  if (face === "paused") return leftMs;
  if (face === "done") return 0;
  return minutes * 60_000;
}

// How much of the timer has passed, 0 to 1 (setup = nothing yet).
export function progress(): number {
  if (face === "setup") return 0;
  if (totalMs <= 0) return 1;
  return Math.min(1, Math.max(0, 1 - remaining() / totalMs));
}

// Write a number with two digits (7 becomes "07").
function two(value: number): string {
  return String(value).padStart(2, "0");
}

// Turn milliseconds into the time on the page: "25:00", or "1:05:00" when it is an hour or more. Seconds are rounded UP, so a fresh 25-minute timer shows 25:00 (not 24:59) and 00:00 only shows at the very end.
export function clockText(ms: number): string {
  // Whole seconds left, rounded up, never below 0.
  const total = Math.max(0, Math.ceil(ms / 1000));
  // Split them into hours, minutes and seconds.
  const h = Math.floor(total / 3600);
  const m = Math.floor((total % 3600) / 60);
  const s = total % 60;
  // With hours: "1:05:00". Without: "25:00".
  return h > 0 ? `${h}:${two(m)}:${two(s)}` : `${two(m)}:${two(s)}`;
}

// The clock time of a moment, for "Rings at", in the Clock's format (24-hour "14:32" or 12-hour "2:32 PM").
export function ringText(ms: number): string {
  // Is the 12-hour format chosen in the settings?
  const h12 = getSetting("clockFormat") === "12";
  // Let the browser write hours and minutes in that format.
  return new Date(ms).toLocaleTimeString("en-GB", { hour: h12 ? "numeric" : "2-digit", minute: "2-digit", hour12: h12 });
}

// Set the "reached zero" alarm for the current end time. It fires even while nothing is on screen, so the face becomes "done" on time.
function armDone(): void {
  // Cancel an older alarm first.
  window.clearTimeout(doneTimer);
  // Fire when the end time comes (never with a negative delay).
  doneTimer = window.setTimeout(() => {
    // The alarm is used up.
    doneTimer = 0;
    // The timer reached zero.
    face = "done";
    emit();
  }, Math.max(0, endAt - Date.now()));
}

// The main button: Start (setup), Pause (run), Resume (paused), Again (done).
export function pressGo(): void {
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
  emit();
}

// The Reset button: cancel a timer (back to setup with the same length), or in setup put the length back to the default length from the settings.
export function pressReset(): void {
  // In setup there is no timer to cancel: put the length back to the start value.
  if (face === "setup") minutes = defaultMinutes();
  // Cancel the alarm (harmless if there is none).
  window.clearTimeout(doneTimer);
  doneTimer = 0;
  // Back to waiting.
  face = "setup";
  emit();
}

// Choose a length (quick choice or scroll), only while no timer is running or paused. After Done, choosing a length goes back to setup.
export function choose(newMinutes: number): void {
  // A running or paused timer keeps its length.
  if (face === "run" || face === "paused") return;
  // Keep it between 1 minute and 3 hours.
  minutes = Math.min(MAX_MIN, Math.max(1, newMinutes));
  // Back to waiting with the new length.
  face = "setup";
  emit();
}

// When the default length is changed in the settings window, use it at once. Only in setup (where the length is chosen): a running, paused or finished timer keeps its own length.
onSettingChange((id) => {
  if (id !== "timerMinutes" || face !== "setup") return;
  minutes = defaultMinutes();
  emit();
});
