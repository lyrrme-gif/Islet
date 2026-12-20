// windows.ts (engine tools): WINDOWS CONTROL BY VOICE (task 139, P12). One tool, windows_control: "minimize this", "snap it to the left", "show the desktop", "lock the PC", "take a screenshot". Rust does it (windowsctl.rs); this file gives the answer its face: a chip. The row is in enginepage.rs.

// invoke = call a Rust command.
import { invoke } from "@tauri-apps/api/core";
// Register an action with the bridge.
import { registerEngineAction } from "../engineActions";
// Reading the model's arguments.
import { str } from "./args";

// The words on the chip for each action.
const CHIP: Record<string, string> = {
  minimize: "Minimized",
  maximize: "Maximized",
  restore: "Restored",
  snap_left: "Snapped left",
  snap_right: "Snapped right",
  show_desktop: "Desktop",
  lock: "Locking",
  screenshot: "Screenshot",
  task_view: "Task view",
};

// windows_control: do one window / desktop action.
registerEngineAction("windows_control", async (args) => {
  // Which action.
  const action = str(args, "action");
  try {
    // Ask Rust; it answers with a sentence, or throws a reason.
    const text = await invoke<string>("windows_control", { action });
    return { ok: true, text, chip: { text: CHIP[action] ?? "Done", icon: "check", tone: "good" as const } };
  } catch (error) {
    return { ok: false, text: String(error) };
  }
});