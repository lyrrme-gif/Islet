// musicPanel.ts: the APP LIST under the Music settings. One checkbox per app that ever played something.

// Bring in the list functions.
import { loadApps, setAppEnabled, appName, isBrowser } from "./musicList";

// Make a small element with a CSS class and some text.
function make(tag: string, className = "", text = ""): HTMLElement {
  // Create it.
  const element = document.createElement(tag);
  // Its class.
  element.className = className;
  // Its text (never read as HTML).
  element.textContent = text;
  // Hand it back.
  return element;
}

// Build the panel (the same classes as the game list, so it looks the same).
export function makeMusicPanel(): HTMLElement {
  // The panel box.
  const panel = make("div", "games");
  // Its title.
  panel.append(make("div", "games-title", "Apps"));
  // What the list does.
  panel.append(make("div", "help", "Every app that has played something shows up here. Switch one off and the music pill ignores it."));
  // The apps seen so far.
  const apps = loadApps();
  // A hint while the list is empty.
  if (apps.length === 0) panel.append(make("div", "games-empty", "Nothing yet. Play something."));
  // One row per app.
  for (const entry of apps) {
    // The row.
    const row = make("div", "game-row");
    // The checkbox.
    const check = document.createElement("input");
    // Its kind.
    check.type = "checkbox";
    // Show whether the app is on.
    check.checked = entry.enabled !== false;
    // Save the choice when clicked.
    check.addEventListener("change", () => setAppEnabled(entry.app, check.checked));
    // Name and id.
    const text = make("div", "game-text");
    // The readable name, marked when it is a browser.
    text.append(make("div", "", appName(entry.app) + (isBrowser(entry.app) ? " (browser)" : "")));
    // The Windows id in small text.
    text.append(make("div", "help", entry.app));
    // Put the row together.
    row.append(check, text);
    // Into the panel.
    panel.append(row);
  }
  // Done.
  return panel;
}

// A short explanation of the lyrics, shown at the very bottom of the Music page. The facts come from src-tauri/src/lyrics.rs and lyrics_words.rs.
export function makeLyricsInfo(): HTMLElement {
  // The same box as the app list, so it looks the same.
  const panel = make("div", "games");
  // Its title.
  panel.append(make("div", "games-title", "How lyrics work"));
  // One short paragraph per question.
  for (const words of [
    // What happens when a song starts.
    "When a song plays, Islet searches for it online by its title, artist, album and length, then follows the player's position to light up the right line.",
    // Where the lines come from.
    "Lines come from LRCLIB (lrclib.net, free and open). If it is slow or has no timed lines, NetEase Cloud Music is asked too.",
    // Where the word times come from.
    "Word by word timing comes from Apple Music (through the lyrics.paxsenix.org service), Kugou and NetEase. When none has it, Islet can guess it (Guess word timing).",
    // What is kept.
    "Found lyrics are saved on this PC (%APPDATA%\\Islet\\lyrics), unless Save lyrics is off. A song saved as having no lyrics is searched again after a few days.",
    // How to fix wrong timing.
    "These are free services, so some songs are missing or out of time. Move all songs with Lyrics timing, or one song with Later / Earlier on the Music tab.",
  ]) panel.append(make("div", "help", words));
  // Done.
  return panel;
}