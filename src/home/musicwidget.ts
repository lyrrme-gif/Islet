// musicwidget.ts: the MUSIC WIDGET of the Home tab. It shows the song that plays now: the cover, the name, the artist, the time line and the buttons. Three looks (home.ts writes the size name on the box as data-size, musicwidget.css shows the right parts): small (1 x 1: only the cover, a click plays or pauses), medium (2 x 2: cover and names on top, the time line, the buttons) and big (3 x 2: a big cover on the left, names, time line and buttons on the right). The song comes from the same place as the Music tab (musicNow) and the time line is drawn by the same code (tabs/musicLine.ts), in the look chosen in Settings > Music ("Music tab: time line"). It only does work while it is on screen.

// Bring in the Widget type, so the checker knows what a Home widget must have.
import type { Widget } from "./widgets";
// Bring in the song that plays now (shared with the music pill and the Music tab).
import { musicNow } from "../popups/music";
// Bring in the call to Rust (play, pause, next, seek ...).
import { invoke } from "@tauri-apps/api/core";
// Bring in the reader of one saved setting.
import { getSetting } from "../settingsStore";
// Bring in the drawing of the time line.
import { createLine, type LineInput } from "../tabs/musicLine";
// Bring in the switch to another tab (the expand button opens the Music tab).
import { setTab } from "../tabs/tabs";

// One icon from one path (20 x 20 picture, filled with the text colour).
const svg = (d: string) => `<svg viewBox="0 0 20 20" fill="currentColor" aria-hidden="true"><path d="${d}"/></svg>`;
// The rounded play triangle, the two soft pause bars, and the two "previous" and "next" triangles (the same pictures as the Music tab).
const PLAY = svg("M6 4.500c0-1 1-1.500 1.800-1l8 5.400c.700.500.700 1.700 0 2.200l-8 5.400c-.800.500-1.800 0-1.800-1z");
const PAUSE = svg("M6 3h1a1.500 1.500 0 011.500 1.500v11A1.500 1.500 0 017 17H6a1.500 1.500 0 01-1.500-1.500v-11A1.500 1.500 0 016 3zm7 0h1a1.500 1.500 0 011.500 1.500v11A1.500 1.500 0 0114 17h-1a1.500 1.500 0 01-1.500-1.500v-11A1.500 1.500 0 0113 3z");
const PREV = svg("M9.500 6v8c0 .800-.800 1.200-1.400.800l-6-4c-.500-.400-.500-1.200 0-1.600l6-4c.600-.400 1.400 0 1.400.800zm8.500 0v8c0 .800-.800 1.200-1.400.800l-6-4c-.500-.400-.500-1.200 0-1.600l6-4c.600-.400 1.400 0 1.400.800z");
const NEXT = svg("M10.500 6v8c0 .800.800 1.200 1.400.800l6-4c.500-.400.500-1.200 0-1.600l-6-4c-.600-.400-1.400 0-1.400.800zM2 6v8c0 .800.800 1.200 1.400.800l6-4c.500-.400.500-1.200 0-1.600l-6-4C2.800 4.800 2 5.200 2 6z");
// A music note, shown on the cover place while there is no cover.
const NOTE = svg("M8 3h9v11a3 3 0 11-2-2.800V7h-5v9a3 3 0 11-2-2.800z");
// One icon made of lines instead of a filled shape (shuffle and expand).
const lines = (d: string) => `<svg viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="${d}"/></svg>`;
// Two crossing arrows.
const SHUFFLE = lines("M2 5h3c4 0 6 10 10 10h3M2 15h3c4 0 6-10 10-10h3M15.500 2.500L18 5l-2.500 2.500M15.500 12.500L18 15l-2.500 2.500");
// Two arrows pointing away from each other.
const EXPAND = lines("M11.500 4H16v4.500M16 4l-4.500 4.500M8.500 16H4v-4.500M4 16l4.500-4.500");

// Milliseconds as minutes:seconds, like 3:07.
function clockText(ms: number): string {
  // Whole seconds, never below zero.
  const all = Math.max(0, Math.floor(ms / 1000));
  // Minutes, then the seconds with two digits.
  return `${Math.floor(all / 60)}:${String(all % 60).padStart(2, "0")}`;
}

// The box and its parts (found once, in build()).
let box: HTMLElement | undefined;
let art: HTMLImageElement | undefined;
// The small cover at the top left.
let thumb: HTMLImageElement | undefined;
let title: HTMLElement | undefined;
let artist: HTMLElement | undefined;
// The album name under the artist.
let album: HTMLElement | undefined;
// The two times under the line: played (left) and left over (right).
let times: NodeListOf<HTMLElement> | undefined;
let line: HTMLElement | undefined;
let toggle: HTMLElement | undefined;
// The function that draws the time line on its canvas (made in build()).
let drawLine: ((input: LineInput) => void) | undefined;
// The number of the waiting animation frame (so we can cancel it). 0 = the loop is not running.
let frame = 0;
// What the texts show right now (so we only write when something changed).
let lastTitle = "";
let lastArtist = "";
let lastIcon = "";
let lastAlbum = "";

// Tell the player what to do (previous, toggle, next, seek).
function send(action: string, positionMs = 0): void {
  // Which app plays right now (no lyrics needed, so it is cheap).
  const now = musicNow(false);
  // Nothing plays: nothing to tell. In a plain browser the call fails, which is ignored.
  if (now) invoke("media_control", { app: now.app, action, positionMs }).catch(() => {});
}

// One step of the widget: look at the song, update what changed, draw the time line. Repeats every screen frame while the widget is on screen.
function step(time: number): void {
  // Ask for the next frame first, so the loop keeps going.
  frame = requestAnimationFrame(step);
  // Not built yet: nothing to show.
  if (!box || !art || !thumb || !title || !artist || !album || !times || !toggle || !drawLine) return;
  // The song now (null when nothing plays).
  const now = musicNow(false);
  // The name and the artist, or a hint.
  const name = now?.title ?? "Nothing is playing";
  const by = now?.artist ?? "";
  // Write each text only when it changed.
  if (name !== lastTitle) title.textContent = lastTitle = name;
  if (by !== lastArtist) artist.textContent = lastArtist = by;
  // The album name (often empty).
  const from = now?.album ?? "";
  if (from !== lastAlbum) album.textContent = lastAlbum = from;
  // The cover: only touch the picture when it really changes. No cover = the music note shows through (box data-art).
  const cover = now?.art ?? "";
  if ((art.getAttribute("src") ?? "") !== cover) {
    if (cover) art.src = cover;
    else art.removeAttribute("src");
  }
  // The small cover shows the same picture.
  if ((thumb.getAttribute("src") ?? "") !== cover) {
    if (cover) thumb.src = cover;
    else thumb.removeAttribute("src");
  }
  box.dataset.art = cover ? "yes" : "no";
  // Playing or paused: the play / pause icon and a data-attribute for the CSS (a paused cover is dimmed).
  const playing = now?.playing ?? false;
  box.dataset.playing = String(playing);
  const icon = playing ? "pause" : "play";
  if (icon !== lastIcon) {
    lastIcon = icon;
    toggle.innerHTML = playing ? PAUSE : PLAY;
  }
  // The time line: how far the song is (0 to 1), and the look chosen in the settings.
  const position = now ? Math.min(now.position, now.duration) : 0;
  // The two times: played on the left, left over (with a minus) on the right. Written only when the text changes.
  const played = now?.duration ? clockText(position) : "";
  const left = now?.duration ? `-${clockText(now.duration - position)}` : "";
  if (times[0].textContent !== played) times[0].textContent = played;
  if (times[1].textContent !== left) times[1].textContent = left;
  // This card always uses the plain thin bar; the line style in Settings still drives the Music tab.
  drawLine({ progress: now?.duration ? position / now.duration : 0, playing, style: "bar", seed: now?.title ?? "", time });
}

// The Music widget: its id, its name, its sizes on the Home grid and the functions that build and run it.
export const musicWidget: Widget = {
  // The name for the code (also used in the saved layout, so never change it).
  id: "music",
  // The name people read.
  label: "Music",
  // The three sizes on the Home grid (columns x rows): small 1 x 1 (the cover), medium 2 x 2 (cover, names, line, buttons), big 3 x 2 (a big cover and the rest beside it).
  sizes: [
    { id: "small", cols: 1, rows: 1 },
    { id: "medium", cols: 2, rows: 2 },
    { id: "big", cols: 3, rows: 2 },
  ],
  // The smallest (one cell: just the cover) and the biggest (3 x 2 cells: a big cover and everything beside it) the music widget may be made.
  limits: { minCols: 1, minRows: 1, maxCols: 3, maxRows: 2 },
  // Builds the box once.
  build: () => {
    // Make the box.
    box = document.createElement("div");
    // Its class, so musicwidget.css can style it. "wmus-card" = the cover-fills-the-card look (only this Home widget has it, not the desktop one).
    box.className = "wmus wmus-card";
    // The cover (with the note behind it), then the main part: small cover + artist and album, the song name, the time line with its two times, the buttons. "data-keep-open" on the line keeps a click there from closing the island.
    box.innerHTML = `
      <div class="wmus-art"><span class="wmus-note">${NOTE}</span><img alt=""></div>
      <div class="wmus-main">
        <div class="wmus-head"><img class="wmus-thumb" alt=""><div class="wmus-names"><b></b><span></span></div></div>
        <div class="wmus-song"></div>
        <div class="wmus-line" data-keep-open><canvas></canvas></div>
        <div class="wmus-times"><span></span><span></span></div>
        <div class="wmus-buttons">
          <button type="button" data-do="shuffle" title="Shuffle">${SHUFFLE}</button>
          <button type="button" data-do="previous" title="Previous">${PREV}</button>
          <button type="button" data-do="toggle" title="Play or pause"></button>
          <button type="button" data-do="next" title="Next">${NEXT}</button>
          <button type="button" class="wmus-expand" title="Open the Music tab">${EXPAND}</button>
        </div>
      </div>`;
    // Find the parts and remember them.
    art = box.querySelector<HTMLImageElement>(".wmus-art img") ?? undefined;
    thumb = box.querySelector<HTMLImageElement>(".wmus-thumb") ?? undefined;
    title = box.querySelector<HTMLElement>(".wmus-song") ?? undefined;
    artist = box.querySelector<HTMLElement>(".wmus-names b") ?? undefined;
    album = box.querySelector<HTMLElement>(".wmus-names span") ?? undefined;
    times = box.querySelectorAll<HTMLElement>(".wmus-times span");
    line = box.querySelector<HTMLElement>(".wmus-line") ?? undefined;
    toggle = box.querySelector<HTMLElement>('[data-do="toggle"]') ?? undefined;
    // The drawing of the time line, on the canvas inside the line box.
    drawLine = createLine(box.querySelector<HTMLCanvasElement>(".wmus-line canvas")!);
    // The buttons that talk to the player: each one sends its own action.
    box.querySelectorAll<HTMLElement>("[data-do]").forEach((button) => button.addEventListener("click", () => send(button.dataset.do!)));
    // The last button opens the Music tab (when that tab is switched on in Settings).
    box.querySelector(".wmus-expand")?.addEventListener("click", () => {
      if (getSetting("tabOn_music") !== "off") setTab("music");
    });
    // In the small size the cover is the only thing there is, so a click on it plays or pauses.
    box.querySelector(".wmus-art")?.addEventListener("click", () => {
      if (box?.dataset.size === "small") send("toggle");
    });
    // A click on the time line jumps to that place in the song.
    line?.addEventListener("click", (event) => {
      // The length of the song and the place of the line on the screen.
      const now = musicNow(false);
      const rect = line!.getBoundingClientRect();
      // The share of the line that was clicked, times the length = the place to jump to (in milliseconds).
      if (now?.duration && rect.width > 0) send("seek", Math.round(((event.clientX - rect.left) / rect.width) * now.duration));
    });
    // Give the box back to home.ts.
    return box;
  },
  // Called by home.ts: true = on screen (run the loop), false = not (stop it, so it costs nothing).
  setActive: (on) => {
    // Always stop an old loop first, so there is never more than one.
    cancelAnimationFrame(frame);
    frame = 0;
    // On screen: start the loop.
    if (on) frame = requestAnimationFrame(step);
  },
};
