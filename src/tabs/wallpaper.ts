// wallpaper.ts: the Wallpaper tab (task 101, step 2a). You pick a folder with videos, the tab shows them as small pictures, and one click plays that video as your desktop wallpaper, behind the icons. The real work (the window behind the icons) is done by src-tauri/src/wallpaper.rs; this page only asks it with the commands wallpaper_list, wallpaper_start and wallpaper_stop.

// Bring in the Tab type.
import type { Tab } from "./tabs";
// invoke = call a Rust command.
import { invoke } from "@tauri-apps/api/core";
// Read and write one setting (the videos folder).
import { getSetting, setSetting, onSettingChange } from "../settingsStore";

// One video, as wallpaper.rs sends it.
type WallFile = { name: string; path: string; size: number };

// How many pictures the grid shows at most (the newest videos; more would make the tab heavy).
const MAX_SHOWN = 24;

// The page's parts (found once, in build()).
let page: HTMLElement;
let folderBtn: HTMLButtonElement;
let folderText: HTMLElement;
let stopBtn: HTMLButtonElement;
let grid: HTMLElement;
let noteText: HTMLElement;

// The video that is playing as the wallpaper right now (empty = none). It is only kept while the app runs.
let current = "";
// The list now on screen, as a short text, so an unchanged list is not drawn again.
let listKey = "";
// The timer that wipes the short message.
let noteTimer = 0;

// Small icons (14 x 14 grid, drawn in the text colour).
const ICONS = {
  // A folder.
  folder: `<svg viewBox="0 0 14 14" aria-hidden="true"><path d="M2 4.2a1 1 0 0 1 1-1h2.4l1.2 1.3H11a1 1 0 0 1 1 1V10a1 1 0 0 1-1 1H3a1 1 0 0 1-1-1z" fill="none" stroke="currentColor" stroke-width="1.3" stroke-linejoin="round"/></svg>`,
  // A square (the stop button).
  stop: `<svg viewBox="0 0 14 14" aria-hidden="true"><rect x="3.4" y="3.4" width="7.2" height="7.2" rx="1.6" fill="currentColor" stroke="currentColor" stroke-width="1.2" stroke-linejoin="round"/></svg>`,
};

// Show a short message under the buttons for a few seconds. "bad" makes it red.
function note(text: string, bad = false): void {
  // Write it and colour it.
  noteText.textContent = text;
  noteText.dataset.bad = String(bad);
  // Wipe the older timer, then wipe this message after 4 seconds.
  window.clearTimeout(noteTimer);
  noteTimer = window.setTimeout(() => (noteText.textContent = ""), 4000);
}

// The address the page can play a file from (Tauri's asset address; the folder and file name are turned into %xx codes).
function assetUrl(path: string): string {
  // Same address style as wallpaper.html.
  return "http://asset.localhost/" + encodeURIComponent(path);
}

// The folder from the setting, or an empty text when none is chosen.
function folder(): string {
  // The setting can be missing, so turn it into text and cut off spaces.
  return String(getSetting("wallpaperFolder") ?? "").trim();
}

// Mark the picture of the playing video, and enable or disable the stop button.
function paintCurrent(): void {
  // Every picture is lit when its path is the playing one.
  for (const tile of grid.querySelectorAll<HTMLElement>(".wp-tile")) tile.dataset.on = String(tile.dataset.path === current);
  // The stop button only works while a wallpaper plays.
  stopBtn.disabled = current === "";
}

// Draw the grid of videos.
function paintList(files: WallFile[]): void {
  // Only the newest ones.
  const shown = files.slice(0, MAX_SHOWN);
  // A short text that changes when the list changes (names + sizes).
  const key = shown.map((file) => `${file.path}|${file.size}`).join(";");
  // Nothing new: only the lit picture may differ.
  if (key === listKey) {
    paintCurrent();
    return;
  }
  // Remember it.
  listKey = key;
  // Empty the grid.
  grid.textContent = "";
  // No videos: say so.
  if (shown.length === 0) {
    grid.innerHTML = `<div class="wp-empty">No videos in this folder.<br>mp4, webm and mov are shown.</div>`;
    paintCurrent();
    return;
  }
  // One picture for each video.
  for (const file of shown) {
    // The picture is a button, so the keyboard can reach it too.
    const tile = document.createElement("button");
    tile.type = "button";
    tile.className = "wp-tile";
    tile.dataset.path = file.path;
    tile.title = file.name;
    // The small picture is the video itself, paused at 0.5 s ("#t=0.5" asks for that frame); "preload=metadata" loads almost nothing else, so the grid stays light.
    tile.innerHTML = `<video muted preload="metadata" playsinline src="${assetUrl(file.path)}#t=0.5"></video><span class="wp-name"></span>`;
    // The name goes in as text (not as markup), so a strange file name cannot break the page.
    tile.querySelector<HTMLElement>(".wp-name")!.textContent = file.name.replace(/\.[^.]+$/, "");
    // A click plays this video as the wallpaper.
    tile.addEventListener("click", () => void apply(file));
    // Put it in the grid.
    grid.appendChild(tile);
  }
  // Light the playing one.
  paintCurrent();
}

// Ask Rust for the videos of the folder and draw them.
async function refresh(): Promise<void> {
  // The folder from the setting.
  const dir = folder();
  // No folder yet: show the hint.
  folderText.textContent = dir ? dir.split(/[\\/]/).filter(Boolean).pop() ?? dir : "No folder chosen";
  if (!dir) {
    listKey = "";
    grid.innerHTML = `<div class="wp-empty">Choose a folder with your wallpaper videos.</div>`;
    paintCurrent();
    return;
  }
  // Ask Rust. A folder that is gone gives a message instead.
  try {
    paintList(await invoke<WallFile[]>("wallpaper_list", { folder: dir }));
  } catch (reason) {
    listKey = "";
    grid.innerHTML = "";
    note(String(reason), true);
  }
}

// Play one video as the wallpaper.
async function apply(file: WallFile): Promise<void> {
  // Ask Rust to open the wallpaper window with this file.
  try {
    await invoke("wallpaper_start", { path: file.path });
    // It works: remember it and light its picture.
    current = file.path;
    paintCurrent();
  } catch (reason) {
    // It failed: show why.
    note(String(reason), true);
  }
}

// Stop the live wallpaper (the normal picture of Windows shows again).
async function stop(): Promise<void> {
  // Ask Rust to close the wallpaper window.
  await invoke("wallpaper_stop").catch(() => {});
  // Nothing plays any more.
  current = "";
  paintCurrent();
}

// Let the user choose the folder with the Windows folder window.
function chooseFolder(): void {
  // "pick_path" with kind "folder" opens the standard folder window and answers with the path (or null when cancelled).
  invoke<string | null>("pick_path", { kind: "folder" })
    .then((path) => {
      // Cancelled: nothing changes.
      if (!path) return;
      // Save it. The setting-change listener below then reads the list again.
      setSetting("wallpaperFolder", path);
    })
    .catch((reason) => note(String(reason), true));
}

// The tab, as the tab system wants it.
export const wallpaperTab: Tab = {
  // The name for the code.
  id: "wallpaper",
  // The name people read (tooltip on the dock icon).
  label: "Wallpaper",
  // The icon: a small picture frame with a mountain and a sun (20 x 20 grid).
  icon: `<svg viewBox="0 0 20 20" aria-hidden="true"><rect x="3" y="4" width="14" height="12" rx="2.6" fill="none" stroke="currentColor" stroke-width="1.6"/><path d="M4.5 14l3.6-4 2.6 2.7 2-2 3.3 3.3" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"/><circle cx="13.2" cy="7.6" r="1.3" fill="currentColor"/></svg>`,
  // Build the page once.
  build: () => {
    // The page box.
    page = document.createElement("div");
    page.className = "wp";
    // Its parts: a top row (folder button + folder name + stop button), a message line, and the grid.
    page.innerHTML = `
      <div class="wp-top">
        <button class="wp-folder" type="button" title="Choose the folder with your videos"></button>
        <span class="wp-folder-name"></span>
        <button class="wp-stop" type="button" title="Stop the live wallpaper"></button>
      </div>
      <div class="wp-note"></div>
      <div class="wp-grid"></div>`;
    // Find the parts (a missing one is a mistake in the code above, so say it loudly).
    const get = <T extends HTMLElement>(selector: string): T => {
      const element = page.querySelector<T>(selector);
      if (!element) throw new Error(`wallpaper.ts: ${selector} is missing in the page`);
      return element;
    };
    folderBtn = get(".wp-folder");
    folderText = get(".wp-folder-name");
    stopBtn = get(".wp-stop");
    grid = get(".wp-grid");
    noteText = get(".wp-note");
    // The icons and labels of the two buttons.
    folderBtn.innerHTML = `${ICONS.folder}<span>Folder</span>`;
    stopBtn.innerHTML = `${ICONS.stop}<span>Stop</span>`;
    // Button presses.
    folderBtn.addEventListener("click", chooseFolder);
    stopBtn.addEventListener("click", () => void stop());
    // A changed folder setting (from this tab or from the settings window) reads the list again.
    onSettingChange((id) => {
      if (id === "wallpaperFolder") void refresh();
    });
    // First look: no folder text and no playing video yet.
    paintCurrent();
    // Give the page to the tab system.
    return page;
  },
  // Called when the tab comes on screen or goes away.
  setActive: (on) => {
    // On screen: read the folder again (files may have been added since the last time).
    if (on) void refresh();
  },
};
