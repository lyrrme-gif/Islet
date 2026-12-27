import { listen } from "@tauri-apps/api/event"; // Rust messages
import { createLine } from "../tabs/musicLine"; // the island's time line
import { getSetting } from "../settingsStore"; // the chosen line style
// live.ts: the widgets with moving data or buttons. Each one fills the card and keeps itself fresh.
import { invoke } from "@tauri-apps/api/core"; // Rust commands
import { addTodo, getTodos, setTodoDone, onTodos } from "../tabs/todoStore"; // the island's to-do list
import { setWeatherWanted, getWeatherNow, onWeather, formatTemp, weatherIcon } from "../home/weather"; // the island's weather

type Numbers = { cpu: number; ramUsed: number; ramTotal: number; uptimeMin: number; drives: { name: string; used: number; total: number }[]; battery: { percent: number; plugged: boolean; minutes: number | null } | null }; // what pc_numbers sends
type Session = { app: string; title: string; artist: string; status: string; current: boolean; positionMs?: number; position_ms: number; duration_ms: number; updated_at: number; rate: number }; // one player

// A round progress ring with a number inside and a name under it.
const ring = (part: number, text: string, name: string) => `<figure><svg viewBox="0 0 40 40"><circle cx="20" cy="20" r="16"/><circle class="fill" cx="20" cy="20" r="16" pathLength="100" stroke-dasharray="${part} 100"/></svg><b>${text}</b><figcaption>${name}</figcaption></figure>`;
// Run now and then every "ms".
const every = (ms: number, run: () => void) => { run(); window.setInterval(run, ms); };

export const LIVE: Record<string, (card: HTMLElement) => void> = {
  // The island's big music widget (src/home/musicwidget.ts): same parts, same look (musicwidget.css), same time line.
  music: (card) => {
    const icon = (d: string) => `<svg viewBox="0 0 20 20" fill="currentColor" aria-hidden="true"><path d="${d}"/></svg>`; // one button picture
    const PLAY = icon("M6 4.500c0-1 1-1.500 1.800-1l8 5.400c.700.500.700 1.700 0 2.200l-8 5.400c-.800.500-1.800 0-1.800-1z"), PAUSE = icon("M6 3h1a1.500 1.500 0 011.500 1.500v11A1.500 1.500 0 017 17H6a1.500 1.500 0 01-1.500-1.500v-11A1.500 1.500 0 016 3zm7 0h1a1.500 1.500 0 011.500 1.500v11A1.500 1.500 0 0114 17h-1a1.500 1.500 0 01-1.500-1.500v-11A1.500 1.500 0 0113 3z"); // the island's pictures
    const PREV = icon("M9.500 6v8c0 .800-.800 1.200-1.400.800l-6-4c-.500-.400-.500-1.200 0-1.600l6-4c.600-.400 1.400 0 1.400.800zm8.500 0v8c0 .800-.800 1.200-1.400.800l-6-4c-.500-.400-.500-1.200 0-1.600l6-4c.600-.400 1.400 0 1.400.800z"), NEXT = icon("M10.500 6v8c0 .800.800 1.200 1.400.800l6-4c.500-.400.500-1.200 0-1.600l-6-4c-.600-.400-1.400 0-1.400.800zM2 6v8c0 .800.800 1.200 1.400.800l6-4c.500-.400.500-1.200 0-1.600l-6-4C2.800 4.800 2 5.200 2 6z");
    card.innerHTML = `<div class="wmus" data-size="big"><div class="wmus-art"><img alt=""></div><div class="wmus-main"><div class="wmus-names"><b></b><span></span></div><div class="wmus-line"><canvas></canvas></div><div class="wmus-buttons"><button type="button" data-do="previous" title="Previous">${PREV}</button><button type="button" data-do="toggle" title="Play or pause">${PLAY}</button><button type="button" data-do="next" title="Next">${NEXT}</button></div></div></div><div class="lyrics"></div>`;
    const box = card.querySelector<HTMLElement>(".wmus")!, art = box.querySelector("img")!, toggle = box.querySelector('[data-do="toggle"]')!;
    let song: Session | undefined; // the newest answer
    let asked = "", lines: { t: number; text: string }[] = [], wait = true; // lyrics: the song asked for, its timed lines, still searching?
    const words = box.nextElementSibling as HTMLElement; // the lyric lines
    art.addEventListener("click", () => { if (box.dataset.size === "small" && !document.documentElement.classList.contains("edit")) send("toggle"); }); // small: the cover plays or pauses
    void listen<{ key: string; pending: boolean; lyrics: { lines: { t: number; text: string }[] } }>("lyrics", ({ payload }) => { if (payload.key === asked) { lines = payload.lyrics.lines; wait = payload.pending; } }).catch(() => {}); // Rust answers
    const send = (action: string, positionMs = 0) => { if (song) void invoke("media_control", { app: song.app, action, positionMs }); };
    box.querySelectorAll<HTMLElement>("button").forEach((b) => b.addEventListener("click", () => send(b.dataset.do!)));
    const line = box.querySelector<HTMLElement>(".wmus-line")!, draw = createLine(line.querySelector("canvas")!); // the island's time line
    line.addEventListener("click", (e) => { const r = line.getBoundingClientRect(); if (song?.duration_ms && !document.documentElement.classList.contains("edit")) send("seek", Math.round(((e.clientX - r.left) / r.width) * song.duration_ms)); }); // jump there
    const step = (time: number) => { // every screen frame
      requestAnimationFrame(step);
      const playing = song?.status === "playing", passed = playing ? (Date.now() - song!.updated_at) * song!.rate : 0;
      const at = song ? song.position_ms + passed + 200 : 0, i = lines.filter((l) => l.t <= at).length - 1; // the last line that has started (a little early reads better)
      const sung = !song ? "" : lines.length ? lines[i]?.text || "\u266a" : wait ? "Looking for lyrics..." : "No synced lyrics";
      const size = document.documentElement.dataset.size ?? "big"; // small, medium or big (size.ts)
      if (box.dataset.size !== size) box.dataset.size = size; // musicwidget.css shows the right parts
      const rows = size === "big" ? Math.max(2, Math.floor((card.clientHeight - 150) / 30)) : 0; // as many 30 px lines as fit under the player
      while (words.children.length < rows) words.append(document.createElement("p"));
      while (words.children.length > rows) words.lastChild!.remove();
      const before = rows >= 4 ? 1 : 0; // a tall widget also keeps the line just sung
      [...words.children].forEach((row, k) => {
        const text = k === before ? sung : lines[i - before + k]?.text ?? ""; // plain text: it comes from the internet
        if (row.textContent !== text) row.textContent = text;
        row.classList.toggle("now", k === before);
      });
      if (size === "small") return; // no time line to draw
      draw({ progress: song?.duration_ms ? Math.min((song.position_ms + passed) / song.duration_ms, 1) : 0, playing, style: String(getSetting("tabMusicLine")), seed: song?.title ?? "", time });
    };
    requestAnimationFrame(step);
    every(1000, async () => {
      const snap = await invoke<{ sessions: Session[]; arts: Record<string, [string, string]> }>("media_snapshot").catch(() => null); // ask
      if (!snap) return; // keep what is shown
      song = snap.sessions.find((s) => s.status === "playing" && s.title) ?? snap.sessions.find((s) => s.current && s.title); // playing first
      const key = song?.title ? `${song.title}|${song.artist}` : ""; // a new song: ask for its words
      if (key !== asked) { asked = key; lines = []; wait = true; if (song && key) void invoke("lyrics_get", { key, title: song.title, artist: song.artist, album: (song as { album?: string }).album ?? "", durationMs: Math.round(song.duration_ms) }); }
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
  // Three rings: processor, memory, disk C.
  system: (card) => every(3000, async () => {
    const n = await invoke<Numbers>("pc_numbers").catch(() => null); // the numbers
    if (!n) return; // keep what is shown
    const disk = n.drives.find((d) => d.name.startsWith("C")); // drive C
    const mem = Math.round((100 * n.ramUsed) / n.ramTotal); // percent used
    const full = disk ? Math.round((100 * disk.used) / disk.total) : 0; // percent full
    card.innerHTML = ring(n.cpu, `${n.cpu}%`, "CPU") + ring(mem, `${mem}%`, "RAM") + ring(full, `${full}%`, "Disk C:");
  }),
  // One big ring for the battery.
  battery: (card) => every(10_000, async () => {
    const b = (await invoke<Numbers>("pc_numbers").catch(() => null))?.battery; // the battery
    const left = !b ? "" : b.plugged ? "Charging" : b.minutes ? `${Math.floor(b.minutes / 60)} h ${b.minutes % 60} min left` : "On battery"; // the words
    card.innerHTML = b ? ring(b.percent, `${b.percent}%`, left) : "<p>No battery found</p>";
  }),
  // The weather the island already knows.
  weather: (card) => {
    const show = () => {
      const w = getWeatherNow(); // the last answer
      card.innerHTML = w ? `${weatherIcon(w.kind, w.night)}<strong>${formatTemp(w.temp)}</strong><span></span>` : "<p>No weather yet. Check the city in Settings.</p>";
      if (w) card.querySelector("span")!.textContent = w.city; // plain text
    };
    onWeather(show); setWeatherWanted(true); show(); // keep it fresh
  },
  // The island's to-do list: tick and add.
  todo: (card) => {
    card.innerHTML = `<h2>To-do</h2><ul></ul><input maxlength="120" placeholder="Add a to-do" aria-label="Add a to-do">`;
    const list = card.querySelector("ul")!, field = card.querySelector("input")!; // the rows and the typing box
    const show = () => {
      list.replaceChildren(...getTodos().slice(0, 6).map((it) => { // the first six
        const row = document.createElement("li"), label = document.createElement("label"), box = document.createElement("input"); // one row
        box.type = "checkbox"; box.checked = it.done; box.onchange = () => setTodoDone(it.id, box.checked); // tick
        label.append(box, it.text); row.append(label); return row; // the words as plain text
      }));
    };
    field.onkeydown = (e) => { if (e.key === "Enter" && field.value.trim()) { addTodo(field.value); field.value = ""; } }; // Enter adds
    onTodos(show); show();
  },
  // A note that is saved as you type.
  notes: (card) => {
    card.innerHTML = `<textarea placeholder="Write a note" aria-label="Note"></textarea>`;
    const note = card.querySelector("textarea")!; // the page
    note.value = localStorage.getItem("islet-desk-note") ?? ""; // what was typed before
    note.oninput = () => localStorage.setItem("islet-desk-note", note.value); // save
  },
  // How far the day, week, month and year are.
  progress: (card) => every(60_000, () => {
    const d = new Date(), y = d.getFullYear(); // now
    const day = (d.getHours() * 60 + d.getMinutes()) / 1440; // part of the day
    const week = (((d.getDay() + 6) % 7) + day) / 7; // Monday first
    const month = (d.getDate() - 1 + day) / new Date(y, d.getMonth() + 1, 0).getDate(); // part of the month
    const year = (d.getTime() - new Date(y, 0, 1).getTime()) / (new Date(y + 1, 0, 1).getTime() - new Date(y, 0, 1).getTime()); // part of the year
    card.innerHTML = ([["Day", day], ["Week", week], ["Month", month], [String(y), year]] as const).map(([name, part]) => `<label><span>${name}</span><progress max="1" value="${part}"></progress><b>${Math.floor(part * 100)}%</b></label>`).join("");
  }),
  // A 25 minute timer.
  focus: (card) => {
    const FULL = 25 * 60_000; // the length
    let left = FULL, end = 0; // time left, finish time while running (0 = paused)
    card.innerHTML = `<div></div><nav><button data-do="go">Start</button><button data-do="reset">Reset</button></nav>`;
    const show = () => {
      if (end) { left = Math.max(end - Date.now(), 0); if (!left) end = 0; } // count down, stop at zero
      const s = Math.ceil(left / 1000); // whole seconds
      card.querySelector("div")!.innerHTML = ring((100 * left) / FULL, `${Math.floor(s / 60)}:${String(s % 60).padStart(2, "0")}`, left ? "Focus" : "Take a break");
      card.querySelector("button")!.textContent = end ? "Pause" : "Start"; // the button's word
    };
    card.querySelectorAll("button").forEach((b) => (b.onclick = () => {
      if (b.dataset.do === "reset") { left = FULL; end = 0; } // back to 25:00
      else if (end) { left = end - Date.now(); end = 0; } // pause
      else end = Date.now() + (left || FULL); // start
      show();
    }));
    every(500, show);
  },
};
