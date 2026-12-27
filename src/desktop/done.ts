// done.ts: the small "Done" button shown while the desktop widgets are being edited.
import { invoke } from "@tauri-apps/api/core"; // Rust commands

const card = document.getElementById("card")!; // the panel
document.body.className = "done"; // its look
card.innerHTML = "<button>Done</button>";
card.querySelector("button")!.onclick = () => void invoke("desk_edit_done"); // Rust unticks the tray line and tells everyone