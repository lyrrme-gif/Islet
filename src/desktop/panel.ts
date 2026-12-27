// panel.ts: Islet's own panel above the taskbar, black like the island: quick controls, or the tray icons.
import { invoke } from "@tauri-apps/api/core"; // Rust commands
import { getCurrentWindow, LogicalSize, PhysicalPosition } from "@tauri-apps/api/window"; // this window

const card = document.getElementById("card")!;
document.body.className = "panel"; // its own styles
const close = () => { localStorage.setItem("islet-panel", ""); void invoke("taskbar_panel", { place: null }); };
let leaving = 0; // closes a moment after the cursor leaves (not while a slider is held)
card.onmouseenter = () => clearTimeout(leaving);
card.onmouseleave = (e) => { if (!e.buttons) leaving = window.setTimeout(close, 700); };
const make = (tag: string, text = "") => { const e = document.createElement(tag); e.textContent = text; return e; }; // text is never read as HTML

type State = { brightness: number | null; volume: number; muted: boolean; wifi: boolean | null; bluetooth: boolean | null; battery: number | null; charging: boolean };
const set = (kind: string, value: number) => invoke("controls_set", { kind, value }).catch((e) => console.warn(kind, e));

async function quick(): Promise<void> {
  const s = await invoke<State>("controls_get");
  const media = await invoke<{ sessions: { app: string; title: string; artist: string; status: string }[] }>("media_snapshot");
  card.replaceChildren();
  const song = media.sessions.find((m) => m.status === "playing") ?? media.sessions[0];
  if (song) {
    const row = make("section"), words = make("div"), buttons = make("nav");
    words.append(make("b", song.title), make("small", song.artist));
    for (const [sign, action] of [["⏮", "previous"], [song.status === "playing" ? "⏸" : "▶", "toggle"], ["⏭", "next"]]) {
      const b = make("button", sign + "\uFE0E");
      b.onclick = () => void invoke("media_control", { app: song.app, action, positionMs: 0 }).then(() => setTimeout(() => void quick(), 500));
      buttons.append(b);
    }
    row.append(words, buttons);
    card.append(row);
  }
  const switches = make("nav");
  for (const [label, kind, on] of [["Wi-Fi", "wifi", s.wifi], ["Bluetooth", "bluetooth", s.bluetooth], ["Mute", "mute", s.muted]] as const) {
    if (on === null) continue; // the PC has no such thing
    const b = make("button", label);
    b.classList.toggle("on", on);
    b.onclick = () => void set(kind, on ? 0 : 1).then(() => setTimeout(() => void quick(), 600));
    switches.append(b);
  }
  card.append(switches);
  for (const [label, kind, value] of [["Brightness", "brightness", s.brightness], ["Volume", "volume", s.volume]] as const) {
    if (value === null) continue;
    const row = make("label", label), slider = make("input") as HTMLInputElement;
    slider.type = "range"; slider.min = "0"; slider.max = "100"; slider.value = String(value);
    slider.oninput = () => void set(kind, Number(slider.value));
    row.append(slider);
    card.append(row);
  }
  const foot = make("footer", s.battery === null ? "" : `Battery ${s.battery}%${s.charging ? ", charging" : ""}`);
  const more = make("button", "Networks and more");
  more.onclick = () => { close(); void invoke("taskbar_quick"); }; // Windows' panel, for the list of networks
  foot.append(more);
  card.append(foot);
}

// Make the window just as high as what is in it, keeping its bottom edge where it is.
async function fit(): Promise<void> {
  const own = getCurrentWindow(), scale = await own.scaleFactor(), at = await own.outerPosition(), was = await own.outerSize();
  card.style.height = "auto";
  const high = Math.ceil(card.offsetHeight);
  await own.setSize(new LogicalSize(was.width / scale, high));
  await own.setPosition(new PhysicalPosition(at.x, Math.round(at.y + was.height - high * scale)));
}

async function tray(): Promise<void> {
  const list = await invoke<{ name: string; path: string; icon: string }[]>("taskbar_tray");
  const grid = make("nav"), name = make("footer", "Right-click for more");
  grid.className = "tray-grid";
  for (const app of list) {
    const b = make("button"), img = make("img") as HTMLImageElement;
    img.src = app.icon; img.alt = app.name; b.setAttribute("aria-label", app.name);
    const open = () => { close(); void invoke("shortcut_open", { target: app.path }).catch((e) => console.warn("tray", e)); };
    b.onmouseenter = () => { name.textContent = app.name; };
    b.onclick = open;
    b.oncontextmenu = (e) => { e.preventDefault(); menu(app, open); };
    b.append(img);
    grid.append(b);
  }
  card.replaceChildren(grid, name);
  await fit();
}

// The right click list of one tray icon.
function menu(app: { name: string; path: string }, open: () => void): void {
  const act = (end: boolean) => { close(); void invoke("taskbar_tray_do", { path: app.path, end }); };
  const item = (text: string, run: () => void) => { const b = make("button", text); b.onclick = run; return b; };
  const end = item("End task", () => { if (end.textContent === "End task") end.textContent = "Click again to end it"; else act(true); }); // two clicks: unsaved work is lost
  card.replaceChildren(make("b", app.name), item("Open", open), item("Open file location", () => act(false)), end, item("Back", () => void tray()));
  void fit();
}
void (localStorage.getItem("islet-panel") === "tray" ? tray() : quick()).catch((e) => console.warn("panel", e));