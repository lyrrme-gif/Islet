// subtitles.ts: the SUBTITLES (task 103, step E4a). When the engine must SAY something, the words show at the bottom of the screen, like the subtitles of a film. No text box, no chat window: the user speaks, Islet acts, and only when it has to talk does a line of text appear.
// This file builds the subtitle box, shows words in it, and hides it again after a few seconds. It listens to the engine (engine.ts) by itself, and any other code can also call showSubtitle("...").
// The look is in subtitles.css. The settings are in Settings > Engine > Subtitles (mode, seconds, size, distance from the bottom).

// Hear the engine: the pieces of an answer, the end of an answer and the errors.
import { onEngine } from "./engine";
// The settings: read now and hear about changes.
import { getSetting, onSettingChange } from "./settingsStore";

// The longest text we keep on screen (characters). A longer answer shows only its last part, so the subtitle stays 1 or 2 lines, like a film.
const MAX_CHARS = 160;

// The subtitle box (made once, the first time it is needed).
let box: HTMLDivElement | null = null;
// The timer that hides the box (a number from setTimeout, or 0 = no timer running).
let hideTimer = 0;
// The text of the answer that is being written now, and its number (so a new answer starts from empty).
let streamText = "";
let streamTurn = -1;

// Read one number setting, and use the fallback when it is missing or not a number.
function num(id: string, fallback: number): number {
  // The saved value, turned into a number.
  const value = Number(getSetting(id));
  // A real number is used, anything else gets the fallback.
  return Number.isFinite(value) ? value : fallback;
}

// Make the box the first time and put it on the page. It never takes clicks (pointer-events none is in the CSS).
function ensureBox(): HTMLDivElement {
  // Already made: give it back.
  if (box) return box;
  // A new empty div.
  box = document.createElement("div");
  // The id the CSS looks for.
  box.id = "subtitles";
  // Screen readers should hear it as a polite message (it is words, not decoration).
  box.setAttribute("role", "status");
  // Put it on the page, next to the island (not inside it, so it never moves with the island).
  document.body.appendChild(box);
  // Write the size and the distance from the bottom into the CSS variables.
  applyLook();
  return box;
}

// Write the size and the distance from the bottom (settings) into two CSS variables that subtitles.css reads.
function applyLook(): void {
  // Nothing to do before the box exists.
  if (!box) return;
  // The letter size in pixels (never smaller than 12 or bigger than 48).
  box.style.setProperty("--sub-size", Math.min(48, Math.max(12, num("subtitlesSize", 22))) + "px");
  // The empty space under the subtitle in pixels (never negative).
  box.style.setProperty("--sub-bottom", Math.max(0, num("subtitlesBottom", 64)) + "px");
}

// Hide the box now (it fades out, the CSS does the fade).
function hideNow(): void {
  // Forget the running timer.
  hideTimer = 0;
  // Taking the class away fades the box out.
  box?.classList.remove("in");
}

// Hide the box after the chosen number of seconds. Calling it again restarts the count.
function hideLater(): void {
  // Stop the old count, if any.
  if (hideTimer) window.clearTimeout(hideTimer);
  // The wait: the setting is in seconds, setTimeout wants milliseconds (at least 1 second).
  const wait = Math.max(1, num("subtitlesSeconds", 3)) * 1000;
  // Start the new count.
  hideTimer = window.setTimeout(hideNow, wait);
}

// Show words as a subtitle. "keep" = true means more words may follow (an answer that is still being written), so the box does NOT start its hide count yet.
export function showSubtitle(text: string, keep = false): void {
  // The switch in Settings: Off = never show anything.
  if (getSetting("subtitlesMode") === "off") return;
  // Remove spaces at the ends and join lines with one space (subtitles are plain running text).
  const clean = text.replace(/\s+/g, " ").trim();
  // Nothing to say: do nothing.
  if (!clean) return;
  // Too long: keep only the last part, with three dots in front.
  const shown = clean.length > MAX_CHARS ? "\u2026" + clean.slice(clean.length - MAX_CHARS) : clean;
  // The box (made now if it was not).
  const el = ensureBox();
  // Write the words (textContent never reads them as HTML, so nothing can be injected).
  el.textContent = shown;
  // Make it visible (the CSS fades it in).
  el.classList.add("in");
  // A finished text starts the hide count, an unfinished one waits for more.
  if (keep) {
    // More words are coming: cancel an older count so the box stays.
    if (hideTimer) window.clearTimeout(hideTimer);
    hideTimer = 0;
  } else {
    // Finished: hide after the chosen seconds.
    hideLater();
  }
}

// Take the subtitle away at once (for example when the user starts talking again).
export function clearSubtitle(): void {
  // Stop the count.
  if (hideTimer) window.clearTimeout(hideTimer);
  // Fade the box out.
  hideNow();
}

// Start the subtitles: follow the engine and the settings. Called once from main.ts.
export function initSubtitles(): void {
  // Listen to everything the engine says.
  onEngine((event) => {
    // A piece of an answer.
    if (event.kind === "token") {
      // A new answer (new number) starts from empty text.
      if (event.turn !== streamTurn) {
        streamTurn = event.turn;
        streamText = "";
      }
      // Add the new piece and show everything so far (more may follow).
      streamText += event.text;
      showSubtitle(streamText, true);
    }
    // The answer is complete: show the full text and let it stay for a few seconds.
    else if (event.kind === "done") {
      // Forget the stream (the next answer starts fresh).
      streamTurn = -1;
      streamText = "";
      // Show the final text (an empty one, for example after a stop, just starts the hide count of what is shown).
      if (event.text.trim()) showSubtitle(event.text);
      else hideLater();
    }
    // A tool needs a spoken yes: show the question until the answer comes (the box stays).
    else if (event.kind === "approval") {
      showSubtitle(event.question + " Say yes or no.", true);
    }
    // Something went wrong: say it in plain words, so the user knows why nothing happened.
    else if (event.kind === "error") {
      // The next answer starts fresh.
      streamTurn = -1;
      streamText = "";
      showSubtitle(event.message);
    }
  });
  // A changed setting: switching Off hides the box at once, size and distance are written again.
  onSettingChange((id) => {
    // Only our four settings matter here.
    if (!id.startsWith("subtitles")) return;
    // Off: take the box away now.
    if (id === "subtitlesMode" && getSetting("subtitlesMode") === "off") clearSubtitle();
    // Size and distance: write them again.
    applyLook();
  });
}