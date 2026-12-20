// time.ts: THE TIME TOOLS OF THE VOICE ENGINE (task 139, P2): timers, stopwatch / pomodoro control, alarms and reminders. Each action does the work in the stores the Timer and To-do tabs already use (so the tabs show the same thing), and hands back a short sentence for the model plus the chip the island shows ("Timer 10 min", "Reminder 18:30"). The matching rows (name, description, schema) are in enginepage.rs.
// An alarm and a reminder are the same thing here: a to-do with a due time. The existing to-do reminder pop-up (popups/todoreminder.ts) rings it when it is due, so nothing new is needed for the ringing.

// Register an action with the bridge.
import { registerEngineAction } from "../engineActions";
// The timer's state and the things that change it.
import { startTimerMs, controlMode, runInfo, clockText, stopwatchText, VOICE_MAX_MS, MODE_LABELS, type Mode, type ModeAction } from "../tabs/timerStore";
// The to-do list (a reminder is a to-do with a due time) and the short text for a due time.
import { addTodo, removeTodo, dueLabel, TODO_MAX } from "../tabs/todoStore";
// Reading the model's arguments.
import { num, str, parseWhen, lengthWords } from "./args";

// timer_set: a countdown of minutes and / or seconds, started now.
registerEngineAction("timer_set", (args) => {
  // The length the model asked for.
  const ms = (num(args, "minutes") ?? 0) * 60_000 + (num(args, "seconds") ?? 0) * 1000;
  // Nothing sensible asked for.
  if (!(ms >= 1000)) return { ok: false, text: "I need a length for the timer, in minutes or seconds." };
  // Too long for a timer.
  if (ms > VOICE_MAX_MS) return { ok: false, text: "A timer can be 24 hours at most." };
  // A timer that already runs is replaced; say so.
  const replaced = runInfo("timer").face === "run";
  // Start it.
  startTimerMs(ms);
  // The words and the chip. A label ("pasta") goes in front of the length.
  const label = str(args, "label");
  const words = lengthWords(ms);
  const shown = label ? `${label} · ${words}` : `Timer ${words}`;
  return { ok: true, text: `Timer set for ${words}${replaced ? " (the earlier timer was replaced)" : ""}.`, chip: { text: shown, icon: "timer", tone: "good" }, undo: () => { controlMode("timer", "stop"); return { ok: true, text: "Undone. The timer is stopped.", chip: { text: "Timer cancelled", icon: "cross", tone: "info" as const } }; } };
});

// The modes the model may name.
const MODES: Mode[] = ["timer", "pomodoro", "stopwatch"];
// The actions the model may name.
const ACTIONS = ["start", "pause", "resume", "stop", "status"];

// timer_control: start / pause / resume / stop one of the three modes, or ask how it is doing.
registerEngineAction("timer_control", (args) => {
  // Which mode (the timer when not said) and what to do (status when not said).
  const mode = (str(args, "mode") || "timer") as Mode;
  const action = str(args, "action") || "status";
  if (!MODES.includes(mode)) return { ok: false, text: "The mode must be timer, pomodoro or stopwatch." };
  if (!ACTIONS.includes(action)) return { ok: false, text: "The action must be start, pause, resume, stop or status." };
  // Status: read it, change nothing.
  if (action === "status") {
    const info = runInfo(mode);
    const name = MODE_LABELS[mode];
    if (info.face === "setup") return { ok: true, text: `${name} is not running.` };
    if (info.face === "done") return { ok: true, text: `${name} has finished.` };
    // The time: counted so far (stopwatch) or what is left.
    const time = mode === "stopwatch" ? stopwatchText(info.ms, false) : clockText(info.ms);
    const left = mode === "stopwatch" ? "counted" : "left";
    return { ok: true, text: `${name} ${info.face === "paused" ? "is paused at" : "shows"} ${time} ${left}.` };
  }
  // Do it.
  const result = controlMode(mode, action as ModeAction);
  // Only a job that really happened gets a chip.
  if (!result.ok) return result;
  const icon = action === "stop" ? "cross" : "timer";
  const text = `${MODE_LABELS[mode]} ${action === "start" ? "started" : action === "pause" ? "paused" : action === "resume" ? "resumed" : "stopped"}`;
  return { ok: true, text: result.text, chip: { text, icon, tone: action === "stop" ? "info" : "good" } };
});

// reminder_set: an alarm or reminder that rings (pops up) at a time. Either "in_minutes" from now, or "when" as a local date and time.
registerEngineAction("reminder_set", (args) => {
  // What to remind (an alarm has no words: "Alarm").
  const text = (str(args, "text") || "Alarm").slice(0, TODO_MAX);
  // When: relative or exact.
  const inMinutes = num(args, "in_minutes");
  const when = str(args, "when");
  let due: number | undefined;
  if (inMinutes !== undefined) due = Date.now() + inMinutes * 60_000;
  else if (when) due = parseWhen(when);
  // No usable time.
  if (due === undefined) return { ok: false, text: 'I need a time: "in_minutes", or "when" like 2026-12-21 07:30.' };
  // A time that is already past (more than a minute ago) is a mistake, not a reminder.
  if (due < Date.now() - 60_000) return { ok: false, text: "That time has already passed." };
  // Save it (the to-do reminder pop-up rings it).
  const saved = addTodo(text, due);
  // The words for the time: "18:30", "Tomorrow 18:30" ...
  const label = dueLabel(due).trim();
  return { ok: true, text: `Reminder set for ${label}: ${text}.`, chip: { text: `Reminder · ${label}`, icon: "bell", tone: "good" }, undo: () => { if (saved) removeTodo(saved.id); return { ok: true, text: "Undone. The reminder is deleted.", chip: { text: "Reminder cancelled", icon: "cross", tone: "info" as const } }; } };
});
