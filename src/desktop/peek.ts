// peek.ts: the preview above the taskbar: one picture and title for every window of the app under the cursor.
import { invoke } from "@tauri-apps/api/core"; // Rust commands

const card = document.getElementById("card")!;
document.body.className = "peek"; // its own styles
const windows = JSON.parse(localStorage.getItem("islet-peek") ?? "[]") as { id: number; title: string }[]; // written by the bar
card.onmouseenter = () => localStorage.setItem("islet-peek-over", "1"); // the bar keeps us open
card.onmouseleave = () => { localStorage.setItem("islet-peek-over", "0"); void invoke("taskbar_peek", { place: null }); };
const menu = JSON.parse(localStorage.getItem("islet-peek-menu") ?? "null"); // set by a right click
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
    void invoke("taskbar_peek", { place: null });
  };
  card.append(button);
}
for (const w of menu ? [] : windows) {
  const button = document.createElement("button"), title = document.createElement("span"), picture = document.createElement("canvas");
  title.textContent = w.title; // text from another app: never as HTML
  picture.width = Math.round(208 * devicePixelRatio); picture.height = Math.round(120 * devicePixelRatio);
  button.append(title, picture);
  button.onclick = () => void invoke("taskbar_activate", { id: w.id }).then(() => invoke("taskbar_peek", { place: null }));
  card.append(button);
  void invoke<ArrayBuffer>("taskbar_thumb", { id: w.id }).then(async (bytes) => {
    const full = await createImageBitmap(new Blob([bytes], { type: "image/bmp" }));
    const scale = Math.min(picture.width / full.width, picture.height / full.height); // keep the window's proportions
    const pen = picture.getContext("2d")!;
    pen.imageSmoothingQuality = "high"; // no rough edges
    pen.drawImage(full, (picture.width - full.width * scale) / 2, (picture.height - full.height * scale) / 2, full.width * scale, full.height * scale);
    full.close();
  }).catch(() => {}); // minimized: the title alone
}