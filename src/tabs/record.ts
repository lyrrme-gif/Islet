// record.ts: the Record tab. A big red button starts and stops a recording in OBS Studio (OBS does the real recording; we only remote-control it over its WebSocket, see obsClient.ts). While recording it shows the running time and a pause button. On the right: the newest recordings from the recordings folder (click = play, folder button = show in Explorer).
// Idea from Lyra's Record tab (red button, time, pause, list of old recordings), made better: OBS tells us by itself when a recording starts or stops (so pressing record inside OBS shows up here too), the folder is asked from OBS itself when no folder is set, and a button can start OBS for you.

// Bring in the Tab type.
import type { Tab } from "./tabs";
// The OBS connection.
import { ObsClient, type ObsLink } from "./obsClient";
// Read the settings, and hear when one changes.
import { getSetting, onSettingChange } from "../settingsStore";
// invoke = call a Rust command.
import { invoke } from "@tauri-apps/api/core";

// One recording, as record.rs sends it.
type Rec = { name: string; size: number; mtime: number };

// The page's parts (found once, in build()).
let page: HTMLElement;
let bigBtn: HTMLButtonElement;
let pauseBtn: HTMLButtonElement;
let timeText: HTMLElement;
let subText: HTMLElement;
let obsBtn: HTMLButtonElement;
let listBox: HTMLElement;
let folderBtn: HTMLButtonElement;
let noteText: HTMLElement;

// The OBS connection (made in build()).
let obs: ObsClient;
// How the link is doing.
let link: ObsLink = "connecting";
// Is a recording running? Is it paused? Is OBS busy saving the file?
let recording = false;
let paused = false;
let saving = false;
// Is a request to OBS in flight (so a double click does not send two)?
let busy = false;
// The recorded time as OBS last told us (milliseconds) and the moment we heard it, so we can count on by ourselves.
let baseMs = 0;
let baseAt = 0;
// Is the tab on screen?
let active = false;
// The 1-second timer that moves the clock (0 = off).
let ticker = 0;
// The folder the recordings are in (from the setting, or asked from OBS), empty = not known yet.
let folder = "";
// The list now on screen, as a short text, so an unchanged list is not redrawn.
let listKey = "";
// The timer that wipes the short message.
let noteTimer = 0;

// Small icons (14 x 14 grid, drawn in the text colour).
const ICONS = {
  pause: `<svg viewBox="0 0 14 14" aria-hidden="true"><path d="M4.6 3v8M9.4 3v8" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round"/></svg>`,
  play: `<svg viewBox="0 0 14 14" aria-hidden="true"><path d="M4.5 3.2v7.6l6.2-3.8z" fill="currentColor" stroke="currentColor" stroke-width="1.2" stroke-linejoin="round"/></svg>`,
  folder: `<svg viewBox="0 0 14 14" aria-hidden="true"><path d="M2 4.2a1 1 0 0 1 1-1h2.4l1.2 1.3H11a1 1 0 0 1 1 1V10a1 1 0 0 1-1 1H3a1 1 0 0 1-1-1z" fill="none" stroke="currentColor" stroke-width="1.3" stroke-linejoin="round"/></svg>`,
};

// 75 seconds -> "1:15"; 3700 seconds -> "1:01:40".
function clock(totalSeconds: number): string {
  const s = Math.max(0, Math.floor(totalSeconds));
  const h = Math.floor(s / 3600);
  const m = Math.floor((s % 3600) / 60);
  const sec = String(s % 60).padStart(2, "0");
  return h > 0 ? `${h}:${String(m).padStart(2, "0")}:${sec}` : `${m}:${sec}`;
}

// A file size in a few letters.
function sizeText(bytes: number): string {
  if (bytes >= 1073741824) return `${(bytes / 1073741824).toFixed(1)} GB`;
  if (bytes >= 1048576) return `${Math.round(bytes / 1048576)} MB`;
  return `${Math.max(1, Math.round(bytes / 1024))} KB`;
}

// "Dec 11, 20:01" in the person's own style.
function whenText(seconds: number): string {
  return new Date(seconds * 1000).toLocaleString([], { month: "short", day: "numeric", hour: "numeric", minute: "2-digit" });
}

// The recorded seconds right now (counts on by itself while recording and not paused).
function seconds(): number {
  if (recording && !paused) return (baseMs + (performance.now() - baseAt)) / 1000;
  return baseMs / 1000;
}

// Show a short message in the header for a moment.
function note(text: string, bad = false): void {
  noteText.textContent = text;
  noteText.dataset.bad = String(bad);
  noteText.dataset.show = "true";
  window.clearTimeout(noteTimer);
  noteTimer = window.setTimeout(() => (noteText.dataset.show = "false"), 2200);
}

// Draw the big button, the clock and the lines, from the state variables.
function paint(): void {
  if (!page) return;
  // The page carries the state for the CSS (red pulse while recording, dim while paused ...).
  page.dataset.link = link;
  page.dataset.rec = String(recording);
  page.dataset.paused = String(paused);
  // The buttons only work with a ready link; the big one also not while a request or the saving is in flight.
  bigBtn.disabled = link !== "ready" || busy || saving;
  pauseBtn.hidden = !recording;
  pauseBtn.disabled = busy || saving;
  pauseBtn.innerHTML = paused ? ICONS.play : ICONS.pause;
  pauseBtn.title = paused ? "Resume" : "Pause";
  pauseBtn.setAttribute("aria-label", pauseBtn.title);
  bigBtn.setAttribute("aria-label", recording ? "Stop recording" : "Start recording");
  // "Start OBS" is only offered when OBS is not there.
  obsBtn.hidden = link !== "offline";
  // The clock and the line under it.
  if (link === "connecting") {
    timeText.textContent = "OBS";
    subText.textContent = "Connecting...";
  } else if (link === "offline") {
    timeText.textContent = "OBS is off";
    subText.textContent = "Not running";
  } else if (link === "password") {
    timeText.textContent = "Password";
    subText.textContent = "Needed for OBS";
  } else if (saving) {
    timeText.textContent = "Saving";
    subText.textContent = "One moment";
  } else if (recording) {
    timeText.textContent = clock(seconds());
    subText.textContent = paused ? "Paused" : "Recording";
  } else {
    timeText.textContent = "Ready";
    subText.textContent = "Tap to record";
  }
  // The clock only needs its timer while it moves.
  window.clearInterval(ticker);
  ticker = 0;
  if (active && recording && !paused && link === "ready") {
    ticker = window.setInterval(() => (timeText.textContent = clock(seconds())), 1000);
  }
}

// Ask OBS how the recording is now (running? paused? how long?) and paint it.
async function syncStatus(): Promise<void> {
  try {
    const status = await obs.request("GetRecordStatus");
    recording = Boolean(status.outputActive);
    paused = Boolean(status.outputPaused);
    baseMs = Number(status.outputDuration) || 0;
    baseAt = performance.now();
  } catch {
    // No answer: keep what is shown.
  }
  paint();
}

// Find the recordings folder: the setting if it has one, else the folder OBS itself records into.
async function findFolder(): Promise<string> {
  const chosen = String(getSetting("recordFolder") ?? "").trim();
  if (chosen) return chosen;
  try {
    const answer = await obs.request("GetRecordDirectory");
    return String(answer.recordDirectory ?? "").replace(/\//g, "\\");
  } catch {
    return "";
  }
}

// Read the folder and draw the list.
async function refreshList(): Promise<void> {
  // Work out the folder (a changed setting is picked up here).
  folder = await findFolder();
  folderBtn.hidden = !folder;
  if (!folder) {
    drawList([], "Start OBS once, or choose a folder in Settings.");
    return;
  }
  try {
    const items = await invoke<Rec[]>("record_list", { folder });
    drawList(items, "Your recordings will show up here.");
  } catch (reason) {
    drawList([], String(reason));
  }
}

// Draw the rows (only when the list really changed, so nothing flickers).
function drawList(items: Rec[], emptyText: string): void {
  const key = `${folder}\n` + items.map((item) => `${item.name}|${item.mtime}|${item.size}`).join("\n");
  if (key === listKey) return;
  listKey = key;
  if (items.length === 0) {
    const empty = document.createElement("div");
    empty.className = "rc-empty";
    empty.textContent = emptyText;
    listBox.replaceChildren(empty);
    return;
  }
  listBox.replaceChildren(...items.map(makeRow));
}

// Build one row of the list.
function makeRow(item: Rec): HTMLElement {
  const row = document.createElement("div");
  row.className = "rc-row";
  // The main part is a button: a press plays the recording.
  const main = document.createElement("button");
  main.type = "button";
  main.className = "rc-main";
  main.title = "Play";
  const playIcon = document.createElement("span");
  playIcon.className = "rc-play";
  playIcon.innerHTML = ICONS.play;
  const text = document.createElement("span");
  text.className = "rc-text";
  const name = document.createElement("span");
  name.className = "rc-name";
  // The name without its ending.
  name.textContent = item.name.replace(/\.[a-z0-9]{2,4}$/i, "");
  const meta = document.createElement("span");
  meta.className = "rc-meta";
  meta.textContent = `${whenText(item.mtime)} · ${sizeText(item.size)}`;
  text.append(name, meta);
  main.append(playIcon, text);
  main.addEventListener("click", () => fileAction(item, "open"));
  // The small button: show in Explorer.
  const reveal = document.createElement("button");
  reveal.type = "button";
  reveal.className = "rc-reveal";
  reveal.title = "Show in Explorer";
  reveal.setAttribute("aria-label", "Show in Explorer");
  reveal.innerHTML = ICONS.folder;
  reveal.addEventListener("click", () => fileAction(item, "reveal"));
  row.append(main, reveal);
  return row;
}

// Open a recording or show it in Explorer.
function fileAction(item: Rec, action: string): void {
  invoke<string>("record_action", { folder, name: item.name, action }).catch((reason) => note(String(reason), true));
}

// The big button: start or stop.
async function toggleRecord(): Promise<void> {
  if (busy || link !== "ready") return;
  busy = true;
  paint();
  try {
    // OBS answers at once; the real state arrives as an event a moment later.
    await obs.request(recording ? "StopRecord" : "StartRecord");
  } catch (reason) {
    note(String((reason as Error).message), true);
  }
  busy = false;
  await syncStatus();
}

// The pause button: pause or resume.
async function togglePause(): Promise<void> {
  if (busy || !recording) return;
  busy = true;
  paint();
  try {
    await obs.request(paused ? "ResumeRecord" : "PauseRecord");
  } catch (reason) {
    note(String((reason as Error).message), true);
  }
  busy = false;
  await syncStatus();
}

// OBS sent an event. We care about the recording state.
function onEvent(type: string, data: Record<string, unknown>): void {
  if (type !== "RecordStateChanged") return;
  const state = String(data.outputState ?? "");
  if (state === "OBS_WEBSOCKET_OUTPUT_STOPPING") {
    saving = true;
  } else if (state === "OBS_WEBSOCKET_OUTPUT_STOPPED") {
    saving = false;
    recording = false;
    paused = false;
    baseMs = 0;
    note("Saved");
    // The file needs a moment to be finished: then the new recording joins the list.
    window.setTimeout(() => void refreshList(), 900);
  } else if (state === "OBS_WEBSOCKET_OUTPUT_STARTED" || state === "OBS_WEBSOCKET_OUTPUT_RESUMED" || state === "OBS_WEBSOCKET_OUTPUT_PAUSED") {
    // Ask for the exact time, so the clock is right whoever pressed the button.
    void syncStatus();
    return;
  }
  paint();
}

// The link to OBS changed.
function onLink(next: ObsLink, message: string): void {
  link = next;
  if (next === "ready") {
    // Connected: read the state and the list.
    void syncStatus();
    void refreshList();
  } else {
    // Not connected: nothing is known about a recording any more.
    recording = false;
    paused = false;
    saving = false;
    baseMs = 0;
    // The folder can still be listed from the setting.
    void refreshList();
  }
  // The long explanation is the tooltip of the clock.
  if (page) timeText.title = message;
  paint();
}

// Read the OBS settings.
function config(): { host: string; port: number; password: string } {
  return {
    host: String(getSetting("obsHost") ?? "127.0.0.1").trim() || "127.0.0.1",
    port: Number(getSetting("obsPort")) || 4455,
    password: String(getSetting("obsPassword") ?? ""),
  };
}

// The Record tab.
export const recordTab: Tab = {
  id: "record",
  label: "Record",
  // The icon: a ring with a dot in it.
  icon: `<svg viewBox="0 0 20 20" aria-hidden="true"><circle cx="10" cy="10" r="6.6" fill="none" stroke="currentColor" stroke-width="1.6"/><circle cx="10" cy="10" r="2.9" fill="currentColor"/></svg>`,
  build: () => {
    page = document.createElement("div");
    page.className = "rc";
    page.innerHTML = `
      <div class="rc-left">
        <button class="rc-big" type="button" aria-label="Start recording"><i class="rc-dot"></i></button>
        <div class="rc-info">
          <div class="rc-time">OBS</div>
          <div class="rc-sub">Connecting...</div>
        </div>
        <button class="rc-pause" type="button" hidden></button>
        <button class="rc-obs" type="button" hidden>Start OBS</button>
      </div>
      <div class="rc-right">
        <div class="rc-head">
          <div class="rc-cap">Recordings</div>
          <div class="rc-note" data-show="false"></div>
          <button class="rc-folder" type="button" title="Open the folder" aria-label="Open the folder" hidden></button>
        </div>
        <div class="rc-list"></div>
      </div>`;
    // Find the parts.
    const get = <T extends Element>(selector: string): T => {
      const element = page.querySelector<T>(selector);
      if (!element) throw new Error(`record.ts: ${selector} is missing in the page`);
      return element;
    };
    bigBtn = get(".rc-big");
    pauseBtn = get(".rc-pause");
    timeText = get(".rc-time");
    subText = get(".rc-sub");
    obsBtn = get(".rc-obs");
    listBox = get(".rc-list");
    folderBtn = get(".rc-folder");
    noteText = get(".rc-note");
    folderBtn.innerHTML = ICONS.folder;
    // Button presses.
    bigBtn.addEventListener("click", () => void toggleRecord());
    pauseBtn.addEventListener("click", () => void togglePause());
    folderBtn.addEventListener("click", () => {
      invoke<string>("record_open_folder", { folder }).catch((reason) => note(String(reason), true));
    });
    obsBtn.addEventListener("click", () => {
      invoke<string>("record_launch_obs")
        .then((message) => note(message))
        .catch((reason) => note(String(reason), true));
    });
    // The connection. It stays closed until the tab is on screen.
    obs = new ObsClient(config(), { onLink, onEvent });
    // A changed OBS setting reconnects; a changed folder reads the list again.
    onSettingChange((id) => {
      if (id === "obsHost" || id === "obsPort" || id === "obsPassword") obs.reconfigure(config());
      else if (id === "recordFolder") void refreshList();
    });
    paint();
    return page;
  },
  // On screen or not: connect while it is on screen, disconnect when it is not (no traffic for a tab nobody sees).
  setActive: (on) => {
    active = on;
    if (on) {
      obs.open();
      // A list from the setting works even before OBS answers.
      void refreshList();
    } else {
      obs.close();
      link = "connecting";
      recording = false;
      paused = false;
      saving = false;
    }
    paint();
  },
};
