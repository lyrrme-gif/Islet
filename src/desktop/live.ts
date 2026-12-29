import { listen } from "@tauri-apps/api/event"; // Rust messages
import { createLine } from "../tabs/musicLine"; // the island's time line
import { prayerWidget } from "./prayer"; // the prayer times
import { getSetting } from "../settingsStore"; // the chosen line style
import { lyricsView } from "./lyrics"; // the moving lyrics
import { shiftMs } from "../lyricsTiming"; // earlier / later, as chosen in the island
import { isAppOff, isBrowser } from "../musicList"; // which apps are browsers or switched off
import { coverPalette, FALLBACK } from "../tabs/coverColour"; // the cover's colours
// live.ts: the widgets with moving data or buttons. Each one fills the card and keeps itself fresh.
import { invoke } from "@tauri-apps/api/core"; // Rust commands
type Session = { app: string; title: string; artist: string; status: string; current: boolean; kind?: string; positionMs?: number; position_ms: number; duration_ms: number; updated_at: number; rate: number }; // one player

// Run now and then every "ms".
const every = (ms: number, run: () => void) => { run(); window.setInterval(run, ms); };

export const LIVE: Record<string, (card: HTMLElement) => void> = {
  prayer: prayerWidget, // prayer.ts
  // The island's big music widget (src/home/musicwidget.ts): same parts, same look (musicwidget.css), same time line.
  music: (card) => {
    const icon = (d: string) => `<svg viewBox="0 0 20 20" fill="currentColor" aria-hidden="true"><path d="${d}"/></svg>`; // one button picture
    const PLAY = icon("M6 4.500c0-1 1-1.500 1.800-1l8 5.400c.700.500.700 1.700 0 2.200l-8 5.400c-.800.500-1.800 0-1.800-1z"), PAUSE = icon("M6 3h1a1.500 1.500 0 011.500 1.500v11A1.500 1.500 0 017 17H6a1.500 1.500 0 01-1.500-1.500v-11A1.500 1.500 0 016 3zm7 0h1a1.500 1.500 0 011.500 1.500v11A1.500 1.500 0 0114 17h-1a1.500 1.500 0 01-1.500-1.500v-11A1.500 1.500 0 0113 3z"); // the island's pictures
    const PREV = icon("M9.500 6v8c0 .800-.800 1.200-1.400.800l-6-4c-.500-.400-.500-1.200 0-1.600l6-4c.600-.400 1.400 0 1.400.800zm8.500 0v8c0 .800-.800 1.200-1.400.800l-6-4c-.500-.400-.500-1.200 0-1.600l6-4c.600-.400 1.400 0 1.400.800z"), NEXT = icon("M10.500 6v8c0 .800.800 1.200 1.400.800l6-4c.500-.400.500-1.200 0-1.600l-6-4c-.600-.400-1.400 0-1.400.800zM2 6v8c0 .800.800 1.200 1.400.800l6-4c.500-.400.500-1.200 0-1.600l-6-4C2.800 4.800 2 5.200 2 6z");
    card.innerHTML = `<div class="wmus" data-size="big"><div class="wmus-art"><img alt=""></div><div class="wmus-main"><div class="wmus-names"><b></b><span></span></div><div class="wmus-line"><canvas></canvas></div><div class="wmus-buttons"><button type="button" data-do="previous" title="Previous">${PREV}</button><button type="button" data-do="toggle" title="Play or pause">${PLAY}</button><button type="button" data-do="next" title="Next">${NEXT}</button></div></div></div><div class="lyrics"></div>`;
    const box = card.querySelector<HTMLElement>(".wmus")!, art = box.querySelector("img")!, toggle = box.querySelector('[data-do="toggle"]')!;
    let song: Session | undefined; // the newest answer
    let asked = "", lines: { t: number; text: string }[] = [], wait = true; // lyrics: the song asked for, its timed lines, still searching?
    let tinted = ""; // the cover the glow colour was taken from
    const lyrics = lyricsView(box.nextElementSibling as HTMLElement, (ms) => { if (!document.documentElement.classList.contains("edit")) send("seek", Math.max(0, ms - shiftMs(asked))); }); // the lyric column (a click in edit mode is a drag, not a jump)
    art.addEventListener("click", () => { if (box.dataset.size === "small" && !document.documentElement.classList.contains("edit")) send("toggle"); }); // small: the cover plays or pauses
    void listen<{ key: string; pending: boolean; lyrics: { lines: { t: number; text: string }[] } }>("lyrics", ({ payload }) => { if (payload.key === asked) { lines = payload.lyrics.lines; wait = payload.pending; } }).catch(() => {}); // Rust answers
    const send = (action: string, positionMs = 0) => { if (song) void invoke("media_control", { app: song.app, action, positionMs }); };
    box.querySelectorAll<HTMLElement>("button").forEach((b) => b.addEventListener("click", () => send(b.dataset.do!)));
    const line = box.querySelector<HTMLElement>(".wmus-line")!, draw = createLine(line.querySelector("canvas")!); // the island's time line
    line.addEventListener("click", (e) => { const r = line.getBoundingClientRect(); if (song?.duration_ms && !document.documentElement.classList.contains("edit")) send("seek", Math.round(((e.clientX - r.left) / r.width) * song.duration_ms)); }); // jump there
    let seen = "", moved = 0; // what the last frame showed, and when that last changed
    const step = (time: number) => { // every screen frame
      requestAnimationFrame(step);
      const playing = song?.status === "playing", passed = playing ? (Date.now() - song!.updated_at) * song!.rate : 0;
      const size = document.documentElement.dataset.size ?? "big"; // small, medium or big (size.ts)
      if (box.dataset.size !== size) box.dataset.size = size; // musicwidget.css shows the right parts
      if (document.body.style.visibility === "hidden") return; // behind a maximised window: draw nothing
      const now = [song?.title, playing, song?.position_ms, lines.length, wait, size, card.clientWidth, card.clientHeight, getSetting("tabMusicLine"), getSetting("musicLyricStyle"), shiftMs(asked)].join("|"); // everything that changes the picture
      if (now !== seen) { seen = now; moved = time; } // something is different: draw again
      if (!playing && time - moved > 2000) return; // paused and settled: the last picture stays on screen
      const message = !song ? "" : lines.length ? "" : wait ? "Looking for lyrics..." : "No synced lyrics";
      if (size === "big") lyrics(lines, song ? song.position_ms + passed + shiftMs(asked) : 0, message, song?.title ?? ""); // the Music tab's animation
      const coverOn = getSetting("tabMusicLineColour") === "cover"; // the glow takes the cover's colour, as on the Music tab
      if (coverOn && art.getAttribute("src") && tinted !== art.src) { tinted = art.src; const src = art.src; void coverPalette(src).then((p) => { if (tinted === src) card.style.setProperty("--mt-accent", `rgb(${(p ?? FALLBACK).a.map(Math.round).join(",")})`); }); }
      if (size === "small") return; // no time line to draw
      draw({ progress: song?.duration_ms ? Math.min((song.position_ms + passed) / song.duration_ms, 1) : 0, playing, style: String(getSetting("tabMusicLine")), seed: song?.title ?? "", time });
    };
    requestAnimationFrame(step);
    every(1000, async () => {
      const snap = await invoke<{ sessions: Session[]; arts: Record<string, [string, string]> }>("media_snapshot").catch(() => null); // ask
      if (!snap) return; // keep what is shown
      const players = snap.sessions.filter((s) => s.title && !isBrowser(s.app) && !isAppOff(s.app) && !(getSetting("musicOnly") === "on" && s.kind === "video")); // music players only: never a browser
      song = players.find((s) => s.status === "playing") ?? players.find((s) => s.current) ?? players.find((s) => s.status === "paused"); // playing first
      const key = song?.title ? `${song.title}|${song.artist}` : ""; // a new song: ask for its words
      if (key !== asked) { asked = key; lines = []; wait = true; if (song && key) void invoke("lyrics_get", { key, title: song.title, artist: song.artist, album: (song as { album?: string }).album ?? "", durationMs: Math.round(song.duration_ms), keep: getSetting("musicLyricSave") !== "off" }); }
      const shared = JSON.parse(localStorage.getItem("islet-lyrics") ?? "null") as { key: string; lines: typeof lines } | null; // the words the island has
      if (shared && shared.key === asked && shared.lines.length) lines = shared.lines; // same song: show exactly those
      box.querySelector("b")!.textContent = song?.title ?? "Nothing is playing"; // plain text: it comes from another app
      box.querySelector("span")!.textContent = song?.artist ?? "";
      const data = snap.arts[song?.app ?? ""]?.[1] ?? "", url = data && !data.startsWith("data:") ? `data:image/jpeg;base64,${data}` : data; // the cover
      if (!url) art.removeAttribute("src"); else if (art.getAttribute("src") !== url) art.src = url;
      box.dataset.playing = String(song?.status === "playing"); // a paused cover is dimmed
      const want = song?.status === "playing" ? PAUSE : PLAY;
      if (toggle.getAttribute("data-icon") !== String(want === PAUSE)) { toggle.setAttribute("data-icon", String(want === PAUSE)); toggle.innerHTML = want; }
    });
  },

};
