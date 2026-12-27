// panel.ts: Islet's own panel above the taskbar, black like the island: quick controls, or the tray icons.
import { invoke } from "@tauri-apps/api/core"; // Rust commands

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

async function tray(): Promise<void> {
  const list = await invoke<{ name: string; path: string; icon: string }[]>("taskbar_tray");
  const grid = make("nav");
  grid.className = "tray-grid";
  for (const app of list) {
    const b = make("button"), img = make("img") as HTMLImageElement;
    img.src = app.icon; img.alt = app.name; b.title = app.name;
    b.onclick = () => { close(); void invoke("shortcut_open", { target: app.path }).catch((e) => console.warn("tray", e)); };
    b.append(img);
    grid.append(b);
  }
  card.replaceChildren(grid);
}

void (localStorage.getItem("islet-panel") === "tray" ? tray() : quick()).catch((e) => console.warn("panel", e));