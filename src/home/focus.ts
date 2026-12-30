// focus.ts: the FOCUS TIMER Home widget: "Focus" (or the break), the big time left, and Start / Pause and Stop. It drives the Pomodoro of the Timer tab, so the closed island shows it too.
import type { Widget } from "./widgets"; // what a widget is
import { PHASE_LABELS, clockText, controlMode, initTimer, onTimer, phaseMinutes, runInfo, timerState } from "../tabs/timerStore"; // the shared timer

let box: HTMLElement;
let beat = 0; // repaints while on screen
let stop: (() => void) | undefined; // stops listening

// Write the words, the time and the button.
function paint(): void {
  const run = runInfo("pomodoro");
  const idle = run.face === "setup" || run.face === "done";
  const phase = run.phase ?? "focus";
  box.querySelector(".foc-name")!.textContent = PHASE_LABELS[phase];
  box.querySelector("strong")!.textContent = clockText(idle ? phaseMinutes(phase) * 60_000 : run.ms);
  box.querySelector(".foc-go")!.textContent = run.face === "run" ? "Pause" : run.face === "paused" ? "Resume" : "Start \u25B6";
  box.querySelector<HTMLElement>(".foc-stop")!.hidden = idle;
  box.querySelector(".foc-round")!.textContent = `Round ${timerState().round} of ${timerState().rounds}`;
}

export const timerWidget: Widget = {
  id: "timer", // the old Timer widget's id, so a saved layout keeps its place
  label: "Focus timer",
  sizes: [{ id: "small", cols: 1, rows: 1 }, { id: "medium", cols: 2, rows: 2 }, { id: "big", cols: 3, rows: 2 }],
  limits: { minCols: 1, minRows: 1, maxCols: 3, maxRows: 2 },
  build: () => {
    initTimer();
    box = document.createElement("div");
    box.className = "foc";
    box.innerHTML = `<span class="foc-name"></span><strong></strong><span class="foc-round"></span><div><button type="button" class="foc-go"></button><button type="button" class="foc-stop">Stop</button></div>`;
    box.querySelector(".foc-go")!.addEventListener("click", () => {
      const face = runInfo("pomodoro").face;
      controlMode("pomodoro", face === "run" ? "pause" : face === "paused" ? "resume" : "start");
      paint();
    });
    box.querySelector(".foc-stop")!.addEventListener("click", () => { controlMode("pomodoro", "stop"); paint(); });
    paint();
    return box;
  },
  // On screen: follow the timer. Off screen: nothing runs.
  setActive: (on) => {
    clearInterval(beat);
    stop?.();
    stop = undefined;
    if (!on) return;
    paint();
    stop = onTimer(paint);
    beat = window.setInterval(paint, 250);
  },
};