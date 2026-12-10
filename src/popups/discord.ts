// discord.ts: the DISCORD VOICE PILL (page side). For now (step J4b) it only starts the Rust service and writes what Discord reports into the console; the pill itself comes in step J5.
// The Rust service (src-tauri/src/discord.rs) logs in to Discord's local pipe and sends one message, "discord-voice", that always holds the WHOLE picture (who is in your voice channel, who speaks, who is muted).

// Bring in listen: it lets this page hear the messages the Rust side sends.
import { listen } from "@tauri-apps/api/event";
// Bring in invoke: it calls a command written in Rust (here "discord_start").
import { invoke } from "@tauri-apps/api/core";
// Bring in the settings store: getSetting reads a setting, onSettingChange tells us when one changes.
import { getSetting, onSettingChange } from "../settingsStore";

// Ask Rust to start the service, using the two texts from Settings > Discord. Rust ignores the call while an id is missing or the service already runs.
function start(): void {
  // The application id and the secret the user pasted.
  const clientId = String(getSetting("discordClientId") ?? "");
  const clientSecret = String(getSetting("discordClientSecret") ?? "");
  // Call Rust. The ".catch" keeps a plain browser tab (no Rust there) from showing an error.
  invoke("discord_start", { clientId, clientSecret }).catch(() => {});
}

// Start the Discord part. main.ts calls this once.
export function initDiscord(): void {
  // Write every message from the service into the console (temporary, until the pill exists).
  listen("discord-voice", (event) => console.log("[discord-voice]", JSON.stringify(event.payload))).catch(() => {});
  // When the id or the secret is changed in the settings window, try to start again (does nothing when it already runs).
  onSettingChange((id) => {
    // Only the two Discord settings matter here.
    if (id === "discordClientId" || id === "discordClientSecret") start();
  });
  // Start now with the saved values.
  start();
}
