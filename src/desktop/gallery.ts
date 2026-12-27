// gallery.ts: the window that adds and removes desktop widgets.
import { invoke } from "@tauri-apps/api/core"; // Rust commands
import { getCurrentWindow } from "@tauri-apps/api/window"; // this window
import { getSetting, setSetting } from "../settingsStore"; // the switches
import { CATALOG } from "./catalog"; // every widget

const card = document.getElementById("card")!; // the panel
document.body.className = "gallery"; // its look
card.innerHTML = '<header><h2>Widgets</h2><button class="close" aria-label="Close">\u2715</button></header><ul></ul>';
card.querySelector("header")!.addEventListener("mousedown", (e) => { if (!(e.target as Element).closest("button")) void getCurrentWindow().startDragging(); }); // move it by the top
card.querySelector<HTMLElement>(".close")!.onclick = () => void invoke("desktop_widget", { kind: "gallery", on: false }); // close
const list = card.querySelector("ul")!; // the rows
for (const [id, , name, about] of CATALOG) { // one row per widget
  const row = list.appendChild(document.createElement("li"));
  row.innerHTML = `<div><b>${name}</b><span>${about}</span></div><button></button>`;
  const button = row.querySelector("button")!; // add or remove
  const show = () => { const on = getSetting(id) === "on"; button.textContent = on ? "Remove" : "Add"; row.dataset.on = String(on); };
  button.onclick = () => { setSetting(id, getSetting(id) === "on" ? "off" : "on"); show(); }; // the island window hears this and opens or closes it
  show();
}
