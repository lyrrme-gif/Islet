// boot.ts: the very first file of the island page (index.html loads THIS, not main.ts).
// Why: several files read their saved data the moment they are loaded. If the browser storage was wiped, the backup file must be put back BEFORE that happens. A normal "import" is always loaded first, so main.ts is loaded here afterwards with a dynamic import, once the restore is done.

// The door to the Rust side (used for the first start's wallpaper).
import { invoke } from "@tauri-apps/api/core";
// The backup helpers: restore the data if the storage was wiped, and keep the backup file up to date.
import { moveOldKeys, restoreIfWiped, startBackup } from "./backup";

// Set the Windows 11 dark wallpaper (it comes with Windows, so Islet ships no copy). Runs once; the user can change it afterwards.
async function setFirstWallpaper(): Promise<void> {
  // Remember that the first start happened, so this never runs again and never undoes the user's own choice.
  localStorage.setItem("islet-first-start", "done");
  // A PC without that file, or a plain browser with no Rust, simply keeps its wallpaper.
  await invoke("wallpaper_set_picture", { path: "C:\\Windows\\Web\\Wallpaper\\Windows\\img19.jpg" }).catch(() => {});
}

// The start sequence.
async function boot(): Promise<void> {
  // The copy inside the settings window: the real island, but it touches no saved data and no Rust.
  if (new URLSearchParams(location.search).has("preview")) return (await import("./previewBoot")).startPreview();
  // 0. Move data saved under the old project name to the new name.
  moveOldKeys();
  // 1. Put the saved data back if it is gone (needs the Rust backup file).
  await restoreIfWiped();
  // Still nothing saved after that = Islet's very first start on this PC.
  const firstStart = localStorage.length === 0;
  // First start only: Home begins with no widgets (it shows the name and the Edit button). Someone who already uses Islet keeps their Home.
  if (firstStart) localStorage.setItem("islet-home-layout", "[]");
  // 2. Start keeping the backup up to date (also catches everything the island writes while it starts).
  startBackup();
  // First start only: give the desktop Islet's default picture.
  if (firstStart) await setFirstWallpaper();
  // 3. Now load the island itself; from here on it finds its data in the storage as usual.
  await import("./main");
}

// Go. A failure shows in the console as usual.
void boot();
