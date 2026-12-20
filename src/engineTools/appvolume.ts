// appvolume.ts (engine tools): THE VOLUME OF ONE APP BY VOICE (task 139, P10). One tool, app_volume: "turn Spotify down to 30", "mute Chrome", "make Discord louder". The real work (the Windows Volume Mixer) is done in Rust (appvolume.rs); this file asks it and gives the answer its face on the island: a chip with the app's name and its volume. The row is in enginepage.rs.

// invoke = call a Rust command.
import { invoke } from "@tauri-apps/api/core";
// Register an action with the bridge.
import { registerEngineAction } from "../engineActions";
// Reading the model's arguments.
import { num, str } from "./args";

// What the Rust command app_volume_control sends back.
type AppVolumeResult = { ok: boolean; text: string; app: string; percent: number; muted: boolean; prev_percent: number; prev_muted: boolean };

// app_volume: set, change, mute or read the volume of one app.
registerEngineAction("app_volume", async (args) => {
  // The model's arguments: the app, and what to do with it.
  const app = str(args, "app");
  const percent = num(args, "percent");
  const change = num(args, "change");
  // "muted" must be a real true / false to count.
  const muted = typeof args.muted === "boolean" ? args.muted : undefined;
  // Ask Rust (an empty value is sent as null = "not asked").
  let got: AppVolumeResult;
  try {
    got = await invoke<AppVolumeResult>("app_volume_control", { app, percent: percent ?? null, change: change ?? null, muted: muted ?? null });
  } catch (error) {
    return { ok: false, text: String(error) };
  }
  // It failed (app not found ...): the sentence tells the model why, no chip.
  if (!got.ok) return { ok: false, text: got.text };
  // Only a list of apps or a question: no chip, the model just says the answer.
  if (!got.app || (percent === undefined && change === undefined && muted === undefined)) return { ok: true, text: got.text };
  // A muted app shows "muted", otherwise its new volume.
  const words = got.muted ? `${got.app} muted` : `${got.app} ${got.percent}%`;
  return { ok: true, text: got.text, chip: { text: words, icon: got.muted ? "mute" : "volume", tone: "good" as const }, undo: got.prev_percent < 0 ? undefined : async () => { const back = await invoke<AppVolumeResult>("app_volume_control", { app: got.app, percent: got.prev_percent, change: null, muted: got.prev_muted }); return { ok: back.ok, text: back.ok ? `Undone. ${back.text}` : back.text, chip: back.ok ? { text: back.muted ? `Back: ${back.app} muted` : `Back: ${back.app} ${back.percent}%`, icon: back.muted ? "mute" : "volume", tone: "info" as const } : undefined }; } };
});
