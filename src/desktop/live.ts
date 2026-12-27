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
  // Cover, title, artist, a progress line and three buttons.
  music: (card) => {
    card.innerHTML = `<i class="art"></i><div><b></b><span></span><progress max="1" value="0"></progress><nav><button data-do="previous" aria-label="Previous">\u23ee\ufe0e</button><button data-do="toggle" aria-label="Play or pause">\u23ef\ufe0e</button><button data-do="next" aria-label="Next">\u23ed\ufe0e</button></nav></div>`;
    let app = ""; // the player the buttons talk to
    const art = card.querySelector<HTMLElement>(".art")!; // the cover box
    card.querySelectorAll("button").forEach((b) => b.addEventListener("click", () => { if (app) void invoke("media_control", { app, action: b.dataset.do, positionMs: 0 }); }));
    every(1000, async () => {
      const snap = await invoke<{ sessions: Session[]; arts: Record<string, [string, string]> }>("media_snapshot").catch(() => null); // ask
      if (!snap) return; // keep what is shown
      const now = snap.sessions.find((s) => s.status === "playing" && s.title) ?? snap.sessions.find((s) => s.current && s.title); // playing first
      app = now?.app ?? ""; // for the buttons
      card.querySelector("b")!.textContent = now?.title ?? "Nothing playing"; // plain text: it comes from another app
      card.querySelector("span")!.textContent = now?.artist ?? ""; // artist
      const passed = now?.status === "playing" ? (Date.now() - now.updated_at) * now.rate : 0; // time since it was measured
      card.querySelector("progress")!.value = now?.duration_ms ? Math.min((now.position_ms + passed) / now.duration_ms, 1) : 0; // the line
      const data = snap.arts[app]?.[1] ?? ""; // the cover
      art.style.backgroundImage = data ? `url("${data.startsWith("data:") ? data : `data:image/jpeg;base64,${data}`}")` : ""; // show it
      art.textContent = data ? "" : "\u266a"; // or a note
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
