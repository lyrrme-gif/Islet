// peek.ts: the preview above the taskbar: a title and an X for every window; Rust puts the live pictures under the titles.
import { invoke } from "@tauri-apps/api/core"; // Rust commands

const card = document.getElementById("card")!;
document.body.className = "peek"; // its own styles
const close = () => void invoke("taskbar_peek", { place: null, ids: [] });
card.onmouseenter = () => localStorage.setItem("islet-peek-over", "1"); // the bar keeps us open
card.onmouseleave = () => { localStorage.setItem("islet-peek-over", "0"); close(); };

// Show what the bar asked for. The window stays alive, so this is instant.
function draw(): void {
  const windows = JSON.parse(localStorage.getItem("islet-peek") ?? "[]") as { id: number; title: string }[];
  const menu = JSON.parse(localStorage.getItem("islet-peek-menu") ?? "null"); // set by a right click
  card.replaceChildren();
  if (menu) { // only the Pin / Unpin button
    const button = document.createElement("button");
    button.textContent = menu.pinned ? "Unpin from taskbar" : "Pin to taskbar";
    button.onclick = () => {
      const saved = { added: [], hidden: [], order: [], ...JSON.parse(localStorage.getItem("islet-taskbar-pins") ?? "{}") };
      const same = (p: { path: string; open: string }) => (p.path || p.open).toLowerCase() === menu.key;
      saved.added = saved.added.filter((p: { path: string; open: string }) => !same(p));
      saved.hidden = saved.hidden.filter((k: string) => k !== menu.key);
      if (menu.pinned) saved.hidden.push(menu.key); else saved.added.push(menu.app);
      localStorage.setItem("islet-taskbar-pins", JSON.stringify(saved));
      close();
    };
    card.append(button);
    return;
  }
  for (const w of windows) {
    const tile = document.createElement("button"), title = document.createElement("span"), x = document.createElement("i");
    title.textContent = w.title; // text from another app: never as HTML
    x.textContent = "✕";
    x.onclick = (e) => { e.stopPropagation(); void invoke("taskbar_close", { id: w.id }); tile.remove(); close(); };
    tile.append(title, x);
    tile.onclick = () => void invoke("taskbar_activate", { id: w.id }).then(close);
    card.append(tile);
  }
}
draw();
addEventListener("storage", (e) => { if (e.key === "islet-peek-stamp") draw(); }); // the bar asked for another app