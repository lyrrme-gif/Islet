// timer.ts: the TIMER ON THE PILL. While a timer, a pomodoro or a stopwatch RUNS, the closed island shows it: a small ring and the time. It is ONE activity called "timer" that has two forms: the MAIN form (the pill itself, ring + time + the name of the mode) and the SIDE form (a small round dial beside the main pill) for when something stronger owns the main pill. A paused or waiting timer is not shown (it lives on the Timer tab). When a countdown reaches zero the pill shows "Time's up" and plays a chime. The state itself lives in tabs/timerStore.ts; this file only READS it (and listens when it changes), it never starts or stops a timer.

// Bring in the activity manager: registerActivity tells it this activity exists, showActivity / endActivity / updateActivity ask it to show, end or refresh it.
import { registerActivity, showActivity, endActivity, updateActivity } from "../activities";
// Bring in getSetting (read a setting) and onSettingChange (hear when a setting changes).
import { getSetting, onSettingChange } from "../settingsStore";
// Bring in the timer's state: allRuns / runInfo look at the modes, onTimer tells us about every change, initTimer fills in the default length, the rest turns numbers into text.
import { allRuns, runInfo, stopMode, onTimer, initTimer, clockText, stopwatchText, MODE_LABELS, PHASE_LABELS } from "../tabs/timerStore";
// Bring in the types only (they are erased when the page is built).
import type { RunInfo, Mode, Face } from "../tabs/timerStore";

// The font of the page, written once. It must be the same as in timer.css, because the width of the pill is worked out by measuring text in this font.
const FONT = 'system-ui, "Segoe UI", sans-serif';
// The last minute: from here on a countdown counts as urgent (a stronger priority, and an amber colour).
const URGENT_MS = 60_000;

// What the activity is showing right now: "run" = a running timer, "alert" = the "Time's up" message, null = nothing (the activity is not alive).
let kind: "run" | "alert" | null = null;
// The mode that just reached zero and is shown as the "Time's up" message, or null.
let alertMode: Mode | null = null;
// The mode that is shown right now (the last one painted). The priority and the colours read it.
let current: RunInfo | null = null;
// The text of the time and of the mode name as painted last. The width of the pill is measured from them.
let shownTime = "";
let shownLabel = "";
// The browser's number for the once-in-a-while update, so it can be stopped. 0 = it is not running.
let ticker = 0;
// A short description of the size and the priority as they were last given to the manager, to notice when they change.
let lastSig = "";
// The face every mode had at the last change, to notice when a countdown has JUST reached zero.
const lastFace: Record<Mode, Face> = { timer: "setup", pomodoro: "setup", stopwatch: "setup" };
// The sound maker of the browser, made the first time it is needed.
let audio: AudioContext | null = null;

// The ring of the main form: a dim track and a bright arc on top. pathLength 100 makes the arc length a plain percent. The arc starts at the top (the rotate turns it a quarter back).
function ringHtml(): string {
  // One drawing on a 24 x 24 grid: the track circle, and the arc circle that is turned to start at 12 o'clock.
  return `<svg class="tp-ring" viewBox="0 0 24 24" aria-hidden="true"><circle class="tp-track" cx="12" cy="12" r="9" /><circle class="tp-arc" cx="12" cy="12" r="9" pathLength="100" transform="rotate(-90 12 12)" /></svg>`;
}

// The Stop button of the main form: a small round button with a square.
function stopHtml(): string {
  return `<button class="tp-stop" type="button" aria-label="Stop timer" title="Stop"><svg viewBox="0 0 10 10" aria-hidden="true"><rect x="1" y="1" width="8" height="8" rx="2" fill="currentColor" /></svg></button>`;
}

// The MAIN form: ring, time, and the name of the mode. It is the box the manager puts inside the island.
const mainBox = document.createElement("div");
// Its id, so timer.css can style it.
mainBox.id = "timer-pill";
// Its content.
mainBox.innerHTML = `${ringHtml()}<span class="tp-time"></span><span class="tp-label"></span>${stopHtml()}`;

// The SIDE form: a round dial only (no time, no button). The side pills layer puts it in a small black circle.
const sideBox = document.createElement("div");
// Its class, so timer.css can style it.
sideBox.className = "tp-side";
// Its content, drawn on a 26 x 26 grid (the size of the pill): a dim ring, a bright arc for the time that has passed, and a short hand that points at the end of the arc. The arc is turned to start at 12 o'clock.
sideBox.innerHTML = `<svg class="tp-dial" viewBox="0 0 26 26" aria-hidden="true"><circle class="tp-dial-track" cx="13" cy="13" r="7.7" /><circle class="tp-dial-arc" cx="13" cy="13" r="7.7" pathLength="100" transform="rotate(-90 13 13)" /><line class="tp-dial-hand" x1="13" y1="11.4" x2="13" y2="8.5" /></svg>`;

// Stop what the pill shows now.
function stopShown(): void {
  if (current) stopMode(current.mode);
}
// Main pill: the click stays on the button, so it does not open the island too.
mainBox.querySelector(".tp-stop")!.addEventListener("click", (event) => { event.stopPropagation(); stopShown(); });
// The pieces that change while the time runs: the time text, the name and the arc of the main form, and the arc and hand of the side dial.
const timeText = mainBox.querySelector<HTMLElement>(".tp-time")!;
const labelText = mainBox.querySelector<HTMLElement>(".tp-label")!;
const arc = mainBox.querySelector<SVGElement>(".tp-arc")!;
const dialArc = sideBox.querySelector<SVGElement>(".tp-dial-arc")!;
const dialHand = sideBox.querySelector<SVGElement>(".tp-dial-hand")!;

// A hidden canvas used only to measure how wide a text is.
const measure = document.createElement("canvas").getContext("2d")!;
// How wide a text is, in pixels, in the given font style (for example "600 15px"). Every digit is measured as a 0, the widest digit, so the width does not change while the digits change.
function textWidth(text: string, style: string): number {
  // Set the font to measure with.
  measure.font = `${style} ${FONT}`;
  // Measure it, rounded up to whole pixels.
  return Math.ceil(measure.measureText(text.replace(/\d/g, "0")).width);
}

// Put a text into an element, only when it really changed (so the page does no needless work 4 times a second).
function put(element: HTMLElement, text: string): void {
  // Same text already: nothing to do.
  if (element.textContent !== text) element.textContent = text;
}

// The name shown next to the time: the mode ("Timer", "Stopwatch"), or the part of a pomodoro ("Focus", "Short break", "Long break").
function labelFor(info: RunInfo): string {
  // A pomodoro shows its part.
  if (info.mode === "pomodoro" && info.phase) return PHASE_LABELS[info.phase];
  // The other modes show their own name.
  return MODE_LABELS[info.mode];
}

// The message of the alert, for a countdown that reached zero.
function alertText(info: RunInfo): string {
  // A pomodoro says what ended: the focus time, or a break.
  if (info.mode === "pomodoro") return info.phase === "focus" ? "Focus done" : "Break over";
  // A plain timer.
  return "Time's up";
}

// The time as text: a stopwatch counts up (seconds rounded down), a countdown counts down (seconds rounded up).
function timeFor(info: RunInfo): string {
  // The stopwatch.
  if (info.mode === "stopwatch") return stopwatchText(info.ms, false);
  // A countdown.
  return clockText(info.ms);
}

// Is this countdown in its last minute and still running?
function urgent(info: RunInfo): boolean {
  // Only a running countdown can be urgent (the stopwatch never is).
  return info.mode !== "stopwatch" && info.face === "run" && info.ms <= URGENT_MS;
}

// The mode that should be shown while things run: the countdown that ends first, or the stopwatch when no countdown runs. null when nothing runs.
function pickRun(): RunInfo | null {
  // Every mode that is running now.
  const running = allRuns().filter((info) => info.face === "run");
  // The countdowns among them, the one with the least time left first.
  const countdowns = running.filter((info) => info.mode !== "stopwatch").sort((a, b) => a.ms - b.ms);
  // The first countdown, else whatever else runs (the stopwatch), else nothing.
  return countdowns[0] ?? running[0] ?? null;
}

// How strong this activity is right now (the manager asks again every time it decides who is the main pill): the "Time's up" message is strong, the last minute of a countdown is strong, a plain running timer is weak.
function priorityNow(): number {
  // The alert beats everything that has a small form.
  if (kind === "alert") return 45;
  // The last minute.
  if (current && urgent(current)) return 35;
  // A timer that just runs (above music, below a call).
  return 18;
}

// The colour mood of the pill: "alert" and "urgent" are amber, a pomodoro break is green, the rest is white.
function toneFor(info: RunInfo): string {
  // The "Time's up" message.
  if (kind === "alert") return "alert";
  // The last minute.
  if (urgent(info)) return "urgent";
  // A break of a pomodoro.
  if (info.mode === "pomodoro" && info.phase !== "focus") return "break";
  // Everything else.
  return "normal";
}

// Look at the timer and write what it says into the two forms (the text, the ring, the colour). Does nothing when there is nothing to show.
function paint(): void {
  // What to show: the mode that finished (while the alert shows), else the running one.
  const info = kind === "alert" && alertMode ? runInfo(alertMode) : pickRun();
  // Nothing to show.
  if (!info) return;
  // Remember it (the priority and the size read it).
  current = info;
  // The big text: the message of the alert, or the time.
  shownTime = kind === "alert" ? alertText(info) : timeFor(info);
  // The name next to it: none during the alert (the message says everything).
  shownLabel = kind === "alert" ? "" : labelFor(info);
  // Write the texts.
  put(timeText, shownTime);
  put(labelText, shownLabel);
  // How full the ring is: the alert shows it full, the stopwatch fills once a minute, a countdown empties.
  const fraction = kind === "alert" ? 1 : info.mode === "stopwatch" ? info.progress : 1 - info.progress;
  // Write it as a percent of the circle (the second number is the gap, bigger than the circle so there is only one dash). A tiny arc is hidden, so no dot is left.
  arc.style.strokeDasharray = `${(fraction * 100).toFixed(2)} 100`;
  arc.style.opacity = fraction < 0.004 ? "0" : "1";
  // The side dial counts the other way for a countdown: the time that has PASSED (full during the alert).
  const passed = kind === "alert" ? 1 : info.progress;
  // Its arc grows with it (at the very start the round end leaves a dot at 12 o'clock).
  dialArc.style.strokeDasharray = `${(passed * 100).toFixed(2)} 100`;
  // The hand turns to the end of the arc.
  dialHand.style.transform = `rotate(${(passed * 360).toFixed(1)}deg)`;
  // The colour mood and the kind, for timer.css.
  for (const box of [mainBox, sideBox]) {
    box.dataset.tone = toneFor(info);
    box.dataset.kind = kind ?? "";
  }
}

// The size of the island while the timer is the main pill. Wide enough for its content with a little space on both sides; the alert is a bit taller.
function mainSize(): { width: number; height: number } {
  // The alert: a ring and the message.
  if (kind === "alert") return { width: Math.max(130, 14 + 22 + 8 + textWidth(shownTime, "700 15px") + 30 + 10), height: 44 };
  // A running timer: a ring, the time, and the name (if there is one).
  const label = shownLabel ? 8 + textWidth(shownLabel, "500 11px") : 0;
  return { width: Math.max(130, 14 + 20 + 8 + textWidth(shownTime, "600 15px") + label + 30 + 10), height: 36 };
}

// The width of the side pill: the same as its height (26), so it is a circle.
function sideWidth(): number {
  return 26;
}

// A short text of everything the manager depends on (the priority and both sizes), to see when something changed and the manager must be told.
function signature(): string {
  // Join them with a bar.
  return `${kind}|${priorityNow()}|${mainSize().width}|${sideWidth()}`;
}

// The once-in-a-while update (4 times a second while the activity is alive): repaint the time, and tell the manager if the priority or a size changed.
function tick(): void {
  // Write the new time.
  paint();
  // The manager is told only when something it depends on has changed (the last minute starting, the hours disappearing).
  const sig = signature();
  if (sig !== lastSig) {
    lastSig = sig;
    updateActivity("timer");
  }
}

// Start the once-in-a-while update, if it does not run yet.
function startTicker(): void {
  // Already running: nothing to do.
  if (ticker) return;
  // Four times a second is enough for a clock that shows whole seconds.
  ticker = window.setInterval(tick, 250);
}

// Stop the once-in-a-while update.
function stopTicker(): void {
  // Cancel it and forget its number.
  window.clearInterval(ticker);
  ticker = 0;
}

// Play the chime for "Time's up": two rounds of three rising soft notes. Silent when the setting is off or the browser has no sound.
function chime(): void {
  // The setting says no sound.
  if (getSetting("timerSound") === "off") return;
  try {
    // One sound maker for the whole page, made the first time.
    const ctx = audio ?? (audio = new AudioContext());
    // A sound maker can start asleep (the browser's autoplay rule): wake it.
    void ctx.resume();
    // The sound starts a moment from now.
    const t0 = ctx.currentTime + 0.05;
    // Two rounds, the second one 1.1 seconds after the first.
    for (const round of [0, 1.1]) {
      // Three notes (E, G, high C), each a little after the one before.
      [659.25, 783.99, 1046.5].forEach((frequency, index) => {
        // The note is a sine wave; the gain makes it fade in and out softly (no click).
        const osc = ctx.createOscillator();
        const gain = ctx.createGain();
        osc.type = "sine";
        osc.frequency.value = frequency;
        // When this note starts.
        const start = t0 + round + index * 0.18;
        // Silent, then quickly up to a soft volume, then slowly back down to silent.
        gain.gain.setValueAtTime(0.0001, start);
        gain.gain.exponentialRampToValueAtTime(0.18, start + 0.02);
        gain.gain.exponentialRampToValueAtTime(0.0001, start + 0.55);
        // Connect the note to the speakers and play it.
        osc.connect(gain).connect(ctx.destination);
        osc.start(start);
        osc.stop(start + 0.6);
      });
    }
  } catch {
    // No sound available: stay silent (on purpose, the message still shows).
  }
}

// Make the activity match the timer: the ONE function that decides what the pill shows, called after every change of the timer or of a setting.
function sync(): void {
  // The setting can switch the whole thing off.
  const enabled = getSetting("timerPillEnabled") !== "off";
  // An alert that is no longer valid is forgotten: the mode was started again or reset (it is not at "done" any more), or the thing is switched off.
  if (!enabled || (alertMode && runInfo(alertMode).face !== "done")) alertMode = null;
  // What to show: the alert while a finished mode waits, else a running timer, else nothing.
  const want = !enabled ? null : alertMode ? "alert" : pickRun() ? "run" : null;
  // Nothing to show.
  if (want === null) {
    // Stop the clock.
    stopTicker();
    // End the activity if it is alive (its end hook runs sync again, which finds nothing to do).
    if (kind !== null) {
      kind = null;
      endActivity("timer");
    }
    return;
  }
  // Remember what it showed before, and what it shows now.
  const before = kind;
  kind = want;
  // Write the texts, the ring and the colours first, so the size the manager asks for is right.
  paint();
  // Remember the size and priority we gave it.
  lastSig = signature();
  // A new kind (nothing before, or run <-> alert): show the activity again. The alert has its own time on screen, a running timer stays until it ends.
  if (before !== want) showActivity("timer", want === "alert" ? (Number(getSetting("timerAlertSeconds")) || 6) * 1000 : null);
  // The same kind: only tell the manager to look again (a mode came or went).
  else updateActivity("timer");
  // Keep the time moving.
  startTicker();
}

// The timer changed (a button, a mode finishing ...): look for a countdown that has JUST reached zero, then update the pill.
function onTimerChange(): void {
  // Go through the three modes.
  for (const info of allRuns()) {
    // A countdown that is at "done" now and was not before has just finished: show the alert and play the chime.
    if (info.mode !== "stopwatch" && info.face === "done" && lastFace[info.mode] !== "done" && getSetting("timerPillEnabled") !== "off") {
      alertMode = info.mode;
      chime();
    }
    // Remember the face for the next time.
    lastFace[info.mode] = info.face;
  }
  // Update what the pill shows.
  sync();
}

// Tell the manager about this activity. priority is a FUNCTION (priorityNow), so it follows the situation. waits: true = if something stronger takes the island, the timer stays alive as a side pill. ms: null = it stays until it ends. side = the small form. onEnd = when the activity ends (the alert's time is over), forget the alert and look again: a timer may still run.
registerActivity({
  id: "timer",
  tab: "timer", // a click on its pill opens this tab
  priority: priorityNow,
  waits: true,
  ms: null,
  element: mainBox,
  size: mainSize,
  side: { element: sideBox, width: sideWidth },
  onEnd: () => {
    // The alert is over (or the activity was ended on purpose).
    alertMode = null;
    kind = null;
    // A running timer may still need the pill.
    sync();
  },
});

// Start the timer pill. main.ts calls this once.
export function initTimerPill(): void {
  // Fill in the default timer length (the tab does the same; it is safe to do it twice).
  initTimer();
  // Remember the faces as they are now, so a face that was already "done" does not count as new.
  for (const info of allRuns()) lastFace[info.mode] = info.face;
  // Hear every change of the timer.
  onTimer(onTimerChange);
  // A changed setting of ours (on / off, sound, alert time) is used at once.
  onSettingChange((id) => {
    if (id === "timerPillEnabled" || id === "timerAlertSeconds") sync();
  });
  // Show what is already running (a timer that was started before this ran).
  sync();
}
