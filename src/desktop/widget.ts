// widget.ts: draws one desktop widget (clock, music or system), lets you drag it, and remembers where you put it.
import { invoke } from "@tauri-apps/api/core"; // Rust commands
import { getCurrentWindow, PhysicalPosition } from "@tauri-apps/api/window"; // this window
import { makeGlass } from "./glass"; // the liquid glass
import { GLASSY, card as glassCard } from "./shapes"; // the glass widgets

const kind = location.hash.slice(1); // which widget this is
const card = document.getElementById("card")!; // the visible card
card.className = kind; // its look
const own = getCurrentWindow(); // this window
const PLACE = `islet-desk-${kind}`; // where its place is saved
const canvas = document.body.insertBefore(document.createElement("canvas"), card); // the glass sits behind
canvas.width = innerWidth * devicePixelRatio; canvas.height = innerHeight * devicePixelRatio; // sharp on scaled screens
const glass = makeGlass(canvas); // start it

// Put it back where it was left, then remember every move.
async function keepPlace(): Promise<void> {
  try {
    const saved = JSON.parse(localStorage.getItem(PLACE) ?? "null") as { x: number; y: number } | null; // last place
    if (saved) await own.setPosition(new PhysicalPosition(saved.x, saved.y)); // go there
  } catch { /* a broken or missing place: stay at the start place */ }
  await own.onMoved(({ payload }) => { glass.move(payload.x, payload.y); localStorage.setItem(PLACE, JSON.stringify({ x: payload.x, y: payload.y })); }); // slide the glass, save the place
  const at = await own.innerPosition(); // where we are now
  glass.move(at.x, at.y);
  await glass.shoot(); // the first picture
}
void keepPlace(); // start it
// Drag from anywhere except a button.
card.addEventListener("mousedown", (e) => { if (e.button === 0 && !(e.target as Element).closest("button")) { void glass.shoot(); void own.startDragging(); } }); // one new picture per drag

// The settings are shared with the island window through the browser storage.
function setting(id: string): string {
  try { return String(JSON.parse(localStorage.getItem("islet-settings") ?? "{}")[id] ?? ""); } catch { return ""; } // read one value, empty when missing or broken
}

// ---- Clock: a classic round face, or big thin digits ----
function clock(): void {
  const ticks = Array.from({ length: 60 }, (_, i) => `<line class="${i % 5 ? "tick" : "hour-tick"}" x1="100" y1="${i % 5 ? 12 : 10}" x2="100" y2="${i % 5 ? 15 : 19}" transform="rotate(${i * 6} 100 100)"/>`).join(""); // the marks
  const numbers = [["XII", 100, 38], ["III", 166, 106], ["VI", 100, 174], ["IX", 34, 106]].map(([n, x, y]) => `<text x="${x}" y="${y}">${n}</text>`).join(""); // Roman numbers
  card.innerHTML = `<svg viewBox="0 0 200 200"><circle class="face" cx="100" cy="100" r="96"/>${ticks}${numbers}<line class="h" x1="100" y1="108" x2="100" y2="52"/><line class="m" x1="100" y1="112" x2="100" y2="30"/><line class="s" x1="100" y1="120" x2="100" y2="24"/><circle class="pin" cx="100" cy="100" r="4"/></svg><strong></strong><span></span>`;
  const hand = (name: string, degrees: number) => card.querySelector(`.${name}`)!.setAttribute("transform", `rotate(${degrees} 100 100)`); // turn a hand
  const tick = () => { // runs every second
    const now = new Date(); // the time now
    card.dataset.style = setting("deskClockStyle") === "digital" ? "digital" : "classic"; // which look
    hand("h", (now.getHours() % 12) * 30 + now.getMinutes() / 2); // hour hand
    hand("m", now.getMinutes() * 6 + now.getSeconds() / 10); // minute hand
    hand("s", now.getSeconds() * 6); // second hand
    card.querySelector("strong")!.textContent = now.toLocaleTimeString("en-GB", { hour: "2-digit", minute: "2-digit" }); // digits
    card.querySelector("span")!.textContent = now.toLocaleDateString("en-GB", { weekday: "long", day: "numeric", month: "long" }); // date
  };
  tick(); // show it at once
  window.setInterval(tick, 1000); // then every second
}

// ---- Music: cover, title, artist and three buttons ----
type Session = { app: string; title: string; artist: string; status: string; current: boolean }; // one player, as Rust sends it
type Snapshot = { sessions: Session[]; arts: Record<string, [string, string]> }; // all players and their covers
function music(): void {
  card.innerHTML = `<i class="art">\u266a</i><div><b></b><span></span><nav><button data-do="previous" aria-label="Previous">\u23ee\ufe0e</button><button data-do="toggle" aria-label="Play or pause">\u23ef\ufe0e</button><button data-do="next" aria-label="Next">\u23ed\ufe0e</button></nav></div>`; // the cover, two text lines, three buttons
  let app = ""; // the player the buttons talk to
  const art = card.querySelector<HTMLElement>(".art")!; // the cover box
  card.querySelectorAll("button").forEach((button) => button.addEventListener("click", () => { // what each button does
    if (app) void invoke("media_control", { app, action: button.dataset.do, positionMs: 0 }); // send the order to that player
  }));
  const read = async () => { // ask what is playing
    const snap = await invoke<Snapshot>("media_snapshot").catch(() => null); // the players
    if (!snap) return; // no answer: keep what is shown
    // The playing one first, else the one Windows calls current.
    const now = snap.sessions.find((s) => s.status === "playing" && s.title) ?? snap.sessions.find((s) => s.current && s.title);
    app = now?.app ?? ""; // remember it for the buttons
    card.querySelector("b")!.textContent = now?.title ?? "Nothing playing"; // plain text: it comes from another app
    card.querySelector("span")!.textContent = now?.artist ?? ""; // artist
    const data = snap.arts[app]?.[1] ?? ""; // the cover
    const url = !data ? "" : data.startsWith("data:") ? data : `data:image/jpeg;base64,${data}`; // make it an address the page can show
    art.style.backgroundImage = url ? `url("${url}")` : ""; // show the cover
    art.textContent = url ? "" : "\u266a"; // or a music note
  };
  void read(); // show it at once
  window.setInterval(() => void read(), 1000); // then every second
}

// ---- System: processor, memory and free disk ----
function system(): void {
  card.innerHTML = ["CPU", "RAM", "Disk C:"].map((name) => `<div><span>${name}</span><b>\u2026</b></div>`).join(""); // three empty rows
  const rows = card.querySelectorAll<HTMLElement>("div"); // the rows
  const put = (i: number, text: string, part: number) => { rows[i].querySelector("b")!.textContent = text; rows[i].style.setProperty("--part", `${part}%`); }; // fill one row and its bar
  const read = async () => {
    const text = await invoke<string>("pc_stats").catch(() => ""); // the facts as text
    const cpu = /(?:CPU|Processor)\D*?(\d+)\s*%/.exec(text); // processor percent
    const mem = /Memory: ([\d.]+) of ([\d.]+)/.exec(text); // used and total memory
    const disk = /Disk C: (\d+) GB free/.exec(text); // free space
    if (cpu) put(0, `${cpu[1]}%`, +cpu[1]); // processor row
    if (mem) put(1, `${Math.round((100 * +mem[1]) / +mem[2])}%`, (100 * +mem[1]) / +mem[2]); // memory row
    if (disk) put(2, `${disk[1]} GB free`, 0); // disk row
  };
  void read();
  window.setInterval(() => void read(), 3000);
}

// ---- The glass widgets: redraw the shapes once a minute, the words only when they change ----
function glassy(): void {
  const widget = GLASSY[kind]; // which one
  let minute = -1, words = ""; // what is shown now
  const tick = () => {
    const now = new Date(), html = widget.html(now); // the time and the words
    if (html !== words) card.innerHTML = words = html; // words changed
    if (now.getMinutes() !== minute) { minute = now.getMinutes(); glass.shape((c) => widget.paint(c, now), kind === "time" || kind === "stack" ? 11 : 24); } // shapes changed
  };
  tick();
  window.setInterval(tick, 1000);
}
if (kind in GLASSY) { document.body.className = "glassy"; glassy(); }
else { glass.shape(glassCard); ({ clock, music, system } as Record<string, () => void>)[kind]?.(); } // the older ones get a glass card // run the one this window is for
