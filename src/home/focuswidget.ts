// focuswidget.ts: the FOCUS TIMER Home widget: 25 minutes of focus, then a break. It counts today's sessions and focus time.
import type { Widget } from "./widgets"; // what a widget is

const KEY = "islet-focus"; // where the state is saved
const LENGTHS = [25, 45, 50, 15]; // focus minutes the gear walks through
type State = { day: string; sessions: number; focused: number; length: number; rest: boolean; left: number; end: number };
let box: HTMLElement; // the widget's box
let timer = 0; // ticks while on screen
let state: State; // end = when a running timer finishes (0 = not running), left = seconds still to go when not running

const today = (): string => new Date().toDateString();
const fresh = (length: number): State => ({ day: today(), sessions: 0, focused: 0, length, rest: false, left: length * 60, end: 0 });
function load(): State {
  try { return { ...fresh(25), ...JSON.parse(localStorage.getItem(KEY) ?? "{}") }; } catch { return fresh(25); } // broken: start clean
}
function save(): void {
  try { localStorage.setItem(KEY, JSON.stringify(state)); } catch { /* blocked: kept until restart */ }
}
// Seconds still to go.
const left = (): number => (state.end ? Math.max(0, Math.ceil((state.end - Date.now()) / 1000)) : state.left);
// Go to the start of a focus or a break. A long break (15 minutes) comes after every fourth session.
function ready(rest: boolean): void {
  state.rest = rest;
  state.end = 0;
  state.left = 60 * (!rest ? state.length : state.sessions % 4 === 0 ? 15 : 5);
}

function paint(): void {
  if (state.day !== today()) { state.day = today(); state.sessions = 0; state.focused = 0; save(); } // a new day counts from zero
  if (state.end && left() === 0) { // time is up
    if (!state.rest) { state.sessions++; state.focused += state.length; }
    ready(!state.rest);
    save();
  }
  const seconds = left();
  const put = (part: string, text: string): void => { box.querySelector(part)!.textContent = text; };
  put(".wfc-name", state.rest ? "Break" : "Focus");
  put(".wfc-time", `${Math.floor(seconds / 60)}:${String(seconds % 60).padStart(2, "0")}`);
  put(".wfc-state", state.end ? "Running" : seconds < state.length * 60 && !state.rest ? "Paused" : "Ready");
  put(".wfc-count", `Sessions: ${state.sessions}`);
  put(".wfc-total", `Focus: ${Math.floor(state.focused / 60)}:${String(state.focused % 60).padStart(2, "0")}`);
  put(".wfc-go", state.end ? "PAUSE" : "START \u25B6");
  box.querySelectorAll<HTMLElement>(".wfc-dots i").forEach((dot, i) => { dot.dataset.on = String(i < (state.sessions % 4 || (state.rest && state.sessions ? 4 : 0))); });
}

export const focusWidget: Widget = {
  id: "focus", // saved in the layout, never change
  label: "Focus timer",
  sizes: [{ id: "small", cols: 2, rows: 2 }, { id: "medium", cols: 3, rows: 2 }, { id: "big", cols: 4, rows: 2 }],
  limits: { minCols: 2, minRows: 2, maxCols: 4, maxRows: 2 },
  build: () => {
    state = load();
    box = document.createElement("div");
    box.className = "wfc";
    box.innerHTML = `<button type="button" class="wfc-gear" title="Change the focus length">\u2699</button><div class="wfc-left"><div class="wfc-name"></div><div class="wfc-time"></div><div class="wfc-dots"><i></i><i></i><i></i><i></i></div></div><div class="wfc-info"><b class="wfc-state"></b><span>Today</span><span class="wfc-count"></span><span class="wfc-total"></span></div><div class="wfc-bar"><button type="button" class="wfc-go"></button><button type="button" class="wfc-more" title="Start this one again">\u22EF</button></div>`;
    const press = (part: string, act: () => void): void => box.querySelector(part)!.addEventListener("click", () => { act(); save(); paint(); });
    press(".wfc-go", () => { if (state.end) { state.left = left(); state.end = 0; } else state.end = Date.now() + state.left * 1000; });
    press(".wfc-more", () => ready(false)); // back to a full focus
    press(".wfc-gear", () => { state.length = LENGTHS[(LENGTHS.indexOf(state.length) + 1) % LENGTHS.length]; ready(false); });
    paint();
    return box;
  },
  setActive: (on) => {
    clearInterval(timer);
    if (!on) return; // the end time is saved, so nothing has to run off screen
    paint();
    timer = window.setInterval(paint, 500);
  },
};
