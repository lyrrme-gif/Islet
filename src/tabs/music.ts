// music.ts: the Music tab. Player on the left; the Lyrics button widens the island and shows the lyrics on the right.
import type { Tab } from "./tabs"; // what a tab must provide
import { musicNow } from "../popups/music"; // the song playing now (shared with the music pill)
import { invoke } from "@tauri-apps/api/core"; // calls a Rust function
import { setOpenExtraWidth } from "../notch"; // makes the open island wider
import { getSetting } from "../settingsStore"; // reads a saved setting

const LYRICS_WIDTH = 260; // extra pixels while the lyrics are shown
const svg = (d: string) => `<svg viewBox="0 0 20 20" fill="currentColor"><path d="${d}"/></svg>`; // one icon from one path
const PLAY = svg("M6 4.500c0-1 1-1.500 1.800-1l8 5.400c.700.500.700 1.700 0 2.200l-8 5.400c-.800.500-1.800 0-1.800-1z"); // rounded triangle
const PAUSE = svg("M6 3h1a1.500 1.500 0 011.500 1.500v11A1.500 1.500 0 017 17H6a1.500 1.500 0 01-1.500-1.500v-11A1.500 1.500 0 016 3zm7 0h1a1.500 1.500 0 011.500 1.500v11A1.500 1.500 0 0114 17h-1a1.500 1.500 0 01-1.500-1.500v-11A1.500 1.500 0 0113 3z"); // two soft bars
const PREV = svg("M9.500 6v8c0 .800-.800 1.200-1.400.800l-6-4c-.500-.400-.500-1.200 0-1.600l6-4c.600-.400 1.400 0 1.400.800zm8.500 0v8c0 .800-.800 1.200-1.400.800l-6-4c-.500-.400-.500-1.200 0-1.600l6-4c.600-.400 1.400 0 1.400.800z"); // two triangles left
const NEXT = svg("M10.500 6v8c0 .800.800 1.200 1.400.800l6-4c.500-.400.500-1.200 0-1.600l-6-4c-.600-.400-1.400 0-1.400.800zM2 6v8c0 .800.800 1.200 1.400.800l6-4c.500-.400.500-1.200 0-1.600l-6-4C2.800 4.800 2 5.200 2 6z"); // two triangles right
const LYRICS = svg("M3 4h14v2H3zM3 9h10v2H3zM3 14h12v2H3z"); // three text lines

const page = document.createElement("div"); // the tab's page
page.className = "music-tab"; // for music.css
page.innerHTML = `<div class="mt-player">
<div class="mt-head"><div class="mt-art" data-keep-open title="Drag to scratch"><i class="mt-disc"></i><img alt=""></div><div class="mt-names"><b></b><span></span></div></div>
<div class="mt-seek"><span></span><div class="mt-line" data-keep-open><i></i></div><span></span></div>
<div class="mt-buttons"><button class="mt-lyrics-button" title="Lyrics">${LYRICS}</button><button data-do="previous" title="Previous">${PREV}</button><button data-do="toggle" title="Play or pause"></button><button data-do="next" title="Next">${NEXT}</button><b></b></div>
</div><div class="mt-lyrics" data-keep-open></div>`; // background, header, seek row, buttons (the empty box balances the row), lyrics
const find = <T extends HTMLElement = HTMLElement>(q: string) => page.querySelector<T>(q)!; // shortcut to find a part
const art = find<HTMLImageElement>(".mt-art img"); // the cover
const title = find(".mt-names b"); // song name
const artist = find(".mt-names span"); // artist name
const line = find(".mt-line"); // the seek line
const times = page.querySelectorAll<HTMLElement>(".mt-seek > span"); // passed and total time
const toggle = find('[data-do="toggle"]'); // play / pause button
const lyricsBox = find(".mt-lyrics"); // lyrics column

let open = false; // are the lyrics shown
let active = false; // is the tab on screen
let timer = 0; // the repeating redraw
let drawnLyrics = ""; // which lyrics are already built
let shownLines: { t: number; words?: { t: number }[] | null }[] = []; // timed lines from the last redraw (the frame loop reads these instead of asking again)

const clock = (ms: number) => `${Math.floor(ms / 60000)}:${String(Math.floor(ms / 1000) % 60).padStart(2, "0")}`; // 83000 -> 1:23

function draw(): void { // copy the current song onto the page
  const now = musicNow(open); // ask for lyrics only while they are shown
  shownLines = now?.lines ?? []; // keep them for the frame loop
  page.dataset.art = String(getSetting("musicArtStyle")); // same art style as the pill
  page.dataset.buttons = String(getSetting("tabMusicButtons")); // chosen button style
  page.dataset.line = String(getSetting("tabMusicLine")); // chosen line style
  page.dataset.playing = String(now?.playing ?? false); // stops the spinning when paused
  title.textContent = now?.title ?? "Nothing is playing"; // song name or a hint
  artist.textContent = now?.artist ?? ""; // artist
  if (art.getAttribute("src") !== (now?.art || null)) { // only touch the picture when it changes
    if (now?.art) art.src = now.art; else art.removeAttribute("src"); // new cover or none
  }
  const toggleIcon = now?.playing ? "pause" : "play"; // which icon fits
  if (toggle.dataset.icon !== toggleIcon) { toggle.dataset.icon = toggleIcon; toggle.innerHTML = now?.playing ? PAUSE : PLAY; } // swap only on change
  const position = drag ? drag.pos : now ? Math.min(now.position, now.duration) : 0; // never past the end
  line.style.setProperty("--done", `${now?.duration ? (position / now.duration) * 100 : 0}%`); // filled part
  times[0].textContent = clock(position); // passed
  times[1].textContent = "-" + clock((now?.duration ?? 0) - position); // time left
  drawLyrics(now); // right column
}

function drawLyrics(now: ReturnType<typeof musicNow>): void { // build and follow the lyrics
  if (!open) return; // hidden, nothing to do
  const lines = now?.lines ?? []; // timed lines
  const style = String(getSetting("musicLyricStyle")); // line, grow or the dim whole line
  lyricsBox.dataset.style = style; // music.css reads it
  const key = `${now?.title}|${lines.length}|${style}`; // changes with the song or when lyrics arrive
  if (key !== drawnLyrics) { // rebuild only then
    drawnLyrics = key; // remember
    lyricsBox.replaceChildren(...(lines.length ? lines.map((l) => { // one paragraph per line
      const p = document.createElement("p"); // the line
      if (style !== "line" && l.words) p.append(...l.words.map((w) => Object.assign(document.createElement("span"), { textContent: w.text }))); // one box per word
      else p.textContent = l.text; // whole line
      p.addEventListener("click", () => send("seek", l.t)); // click a line to jump there
      return p; // done
    }) : [Object.assign(document.createElement("p"), { textContent: "No lyrics yet" })]));
    lyricsBox.scrollTop = 0; // start at the top
  }
  const index = lines.filter((l) => l.t <= (now?.position ?? 0) + 150).length - 1; // the line being sung
  const sung = lyricsBox.children[index] as HTMLElement | undefined; // its paragraph
  if (!sung || sung.classList.contains("sung")) return; // unchanged
  lyricsBox.querySelector(".sung")?.classList.remove("sung"); // dim the old one
  sung.classList.add("sung"); // light the new one
  lyricsBox.scrollTo({ top: sung.offsetTop - lyricsBox.clientHeight / 2 + sung.offsetHeight / 2, behavior: "smooth" }); // keep it in the middle
}

function send(action: string, positionMs = 0): void { // tell the player what to do
  const now = musicNow(false); // which app is playing
  if (now) invoke("media_control", { app: now.app, action, positionMs }).catch(() => {}); // ignored in a plain browser
}

page.querySelectorAll<HTMLElement>("[data-do]").forEach((b) => b.addEventListener("click", () => send(b.dataset.do!))); // previous, toggle, next
line.addEventListener("click", (event) => { // click the line to jump
  const now = musicNow(false); // need the length
  const box = line.getBoundingClientRect(); // where the line is
  if (now?.duration) send("seek", Math.round(((event.clientX - box.left) / box.width) * now.duration)); // share of the length
});
find(".mt-lyrics-button").addEventListener("click", () => { // show or hide the lyrics
  open = !open; // flip
  page.dataset.lyrics = String(open); // music.css shows the column
  drawnLyrics = ""; // build them again
  setOpenExtraWidth(open ? LYRICS_WIDTH : 0); // the island glides
  draw(); // do not wait for the next tick
});

const disc = find(".mt-art"); // what you drag
let drag: { a: number; pos: number; moved: boolean } | null = null; // last mouse angle, the song position being picked, and whether the mouse really turned
let angle = 0; // how far the record has turned
let frame = 0; // the animation request
let last = 0; // time of the last frame
const pointerAngle = (e: PointerEvent) => { const r = disc.getBoundingClientRect(); return (Math.atan2(e.clientY - r.top - r.height / 2, e.clientX - r.left - r.width / 2) * 180) / Math.PI; }; // mouse angle round the middle
disc.addEventListener("pointerdown", (e) => { const now = musicNow(false); if (!now) return; disc.setPointerCapture(e.pointerId); drag = { a: pointerAngle(e), pos: now.position, moved: false }; }); // grab (no seek yet: a plain click must not touch the song)
disc.addEventListener("pointermove", (e) => { // turn
  if (!drag) return; // not holding
  const a = pointerAngle(e); // new angle
  const d = ((a - drag.a + 540) % 360) - 180; // shortest turn since last time
  if (d === 0) return; // the mouse did not turn
  drag.a = a; // remember
  drag.moved = true; // now it is a real scratch
  angle += d; // the record follows
  drag.pos = Math.max(0, Math.min(musicNow(false)?.duration ?? 0, drag.pos + (d * 12000) / 360)); // 12 s per turn
  draw(); // show the new time
});
const drop = () => { if (drag?.moved) send("seek", Math.round(drag.pos)); drag = null; }; // let go: jump there only after a real scratch
disc.addEventListener("pointerup", drop); // released
disc.addEventListener("pointercancel", drop); // interrupted

function animate(time: number): void { // every frame while the tab is seen
  const now = musicNow(false); // song (cheap: no lyric lines)
  const style = page.dataset.art; // art style
  if (now?.playing && !drag && style !== "rounded") angle += Math.min(50, time - last) * 0.09; // records turn by themselves
  if (!drag && style === "rounded") angle = 0; // a square cover goes back upright
  last = time; // remember
  const turning = style === "sleeve" ? find(".mt-disc") : disc; // sleeve: only the record turns
  turning.style.rotate = `${angle}deg`; // apply
  const words = shownLines.filter((l) => l.t <= (now?.position ?? 0) + 150).pop()?.words; // words of the sung line
  if (open && words) lyricsBox.querySelectorAll(".sung span").forEach((s, i) => s.classList.toggle("on", words[i]?.t <= now!.position + 40)); // light them one by one
  frame = requestAnimationFrame(animate); // again
}

export const musicTab: Tab = { // what the tab system gets
  id: "music", // code name
  label: "Music", // tooltip
  icon: svg("M8 3h9v11a3 3 0 11-2-2.800V7h-5v9a3 3 0 11-2-2.800z"), // a note
  build: () => page, // the page made above
  setActive: (on) => { // shown or hidden
    if (on === active) return; // nothing changed
    active = on; // remember
    window.clearInterval(timer); // stop the old redraw
    cancelAnimationFrame(frame); // stop the animation
    if (open) setOpenExtraWidth(on ? LYRICS_WIDTH : 0); // wide only while this tab shows
    if (on) { draw(); timer = window.setInterval(draw, 200); frame = requestAnimationFrame(animate); } // redraw 5 times a second, only while seen
  },
};
