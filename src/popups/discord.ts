// discord.ts: the DISCORD VOICE PILL (page side). While you are in a Discord voice channel the island shows who is there: round pictures (at most 5), a green ring around whoever speaks, a dim picture for whoever is muted, "+N" for the rest, and the channel name.
// The Rust service (src-tauri/src/discord.rs) logs in to Discord's local pipe and sends one message, "discord-voice", that always holds the WHOLE picture (who is in your voice channel, who speaks, who is muted). This file only draws it.
// It has its own box and tells the activity manager (activities.ts) about itself; it never touches any other pop-up.

// Bring in listen: it lets this page hear the messages the Rust side sends.
import { listen } from "@tauri-apps/api/event";
// Bring in invoke: it calls a command written in Rust (here "discord_start").
import { invoke } from "@tauri-apps/api/core";
// Bring in the activity manager: registerActivity tells it this pill exists, showActivity / endActivity / updateActivity show, hide and resize it.
import { registerActivity, showActivity, endActivity, updateActivity } from "../activities";
// Bring in the settings store: getSetting reads a setting, onSettingChange tells us when one changes.
import { getSetting, onSettingChange } from "../settingsStore";

// One person in the voice channel, as Rust sends it. "avatar" is a picture address, or null when the person has no own picture.
type Member = { id: string; name: string; avatar: string | null; speaking: boolean; muted: boolean };
// The whole picture Rust sends (see to_json in discord.rs).
type Voice = { connected: boolean; inChannel: boolean; channel?: string | null; members?: Member[]; mute?: boolean; deaf?: boolean; reason?: string };

// The most pictures shown; everybody else is counted in "+N".
const MAX_AVATARS = 5;
// The width of one round picture in pixels.
const AVATAR = 22;
// How much of each picture is covered by the next one (so they overlap a little, like Lyra's).
const OVERLAP = 6;
// The space on the left and right of the content, away from the round ends of the island.
const SIDE = 18;
// The space between the pictures and the channel name.
const GAP = 10;
// The most width the channel name may take; longer names get "..." at the end.
const NAME_MAX = 110;
// The rough width of one letter of the channel name, used to size the island before the text is measured. 9 so even capital letters fit.
const LETTER = 9;
// The height of the pill, the same as the closed island.
const HEIGHT = 36;

// The box of this pill. It is built here once and put into the island by the manager.
const box = document.createElement("div");
// Give it an id, so style.css can style it.
box.id = "discord-popup";
// Its content: a row for the pictures, then the channel name. Both are filled by paint().
box.innerHTML = '<div class="dc-faces"></div><span class="dc-name"></span>';
// The row that holds the pictures.
const faces = box.querySelector<HTMLElement>(".dc-faces")!;
// The channel name text.
const nameText = box.querySelector<HTMLElement>(".dc-name")!;

// The last picture Rust sent (null until the first one arrives).
let voice: Voice | null = null;
// A short text that says which people are shown in which order. While it stays the same we only change their ring and dimming, so the pictures never flicker.
let facesKey = "";

// Is the pill switched on in the settings?
function enabled(): boolean {
  // The setting is the word "on" or "off".
  return getSetting("discordPill") === "on";
}

// Should the pill be on the island right now? Only when it is on, Discord talks to us, and you are in a voice channel.
function wanted(): boolean {
  // All three must be true.
  return enabled() && !!voice && voice.connected && voice.inChannel;
}

// The people of the channel (an empty list when we know nothing).
function members(): Member[] {
  // Rust always sends the list while you are in a channel.
  return voice?.members ?? [];
}

// The size the island needs for the pill with the people shown now.
function size(): { width: number; height: number } {
  // How many pictures we draw (at most 5).
  const shown = Math.min(members().length, MAX_AVATARS);
  // The "+N" bubble is one more round shape when somebody does not fit.
  const bubbles = shown + (members().length > MAX_AVATARS ? 1 : 0);
  // The row of overlapping pictures: the first is whole, every other one adds its width minus the overlap.
  const facesWidth = bubbles > 0 ? AVATAR + (bubbles - 1) * (AVATAR - OVERLAP) : 0;
  // The name: a rough width by its letters, never wider than NAME_MAX.
  const nameWidth = Math.min(NAME_MAX, (voice?.channel ?? "").length * LETTER);
  // Add it all up; the gap only exists when both parts exist.
  const width = SIDE * 2 + facesWidth + (facesWidth > 0 && nameWidth > 0 ? GAP : 0) + nameWidth;
  // The pill's size.
  return { width: Math.round(width), height: HEIGHT };
}

// Make one round picture for one person.
function makeFace(member: Member): HTMLElement {
  // The round box.
  const face = document.createElement("div");
  // Its class, so style.css can make it round.
  face.className = "dc-face";
  // Remember who it is, to find it again.
  face.dataset.id = member.id;
  // The first letter of the name, shown when there is no picture or it cannot load.
  const letter = document.createElement("span");
  // The letter text (uppercase; a name that starts with a symbol still works).
  letter.textContent = (member.name.trim()[0] ?? "?").toUpperCase();
  // Put the letter in first, the picture goes on top of it.
  face.appendChild(letter);
  // Only people with an own picture get an image.
  if (member.avatar) {
    // The image.
    const image = document.createElement("img");
    // Its address from Discord.
    image.src = member.avatar;
    // The name for screen readers.
    image.alt = member.name;
    // When the picture cannot load (no internet), remove it so the letter shows.
    image.onerror = () => image.remove();
    // Put it on top of the letter.
    face.appendChild(image);
  }
  // Give it back.
  return face;
}

// Put the newest picture of the channel onto the pill.
function paint(): void {
  // Nothing to draw without a picture.
  if (!voice) return;
  // The people we draw as pictures.
  const shown = members().slice(0, MAX_AVATARS);
  // The key: ids in order, plus how many people do not fit.
  const key = shown.map((m) => `${m.id}:${m.avatar ?? ""}`).join(",") + `|${members().length - shown.length}`;
  // The set of people changed: build the row again.
  if (key !== facesKey) {
    // Remember the new key.
    facesKey = key;
    // Throw the old row away.
    faces.replaceChildren();
    // One picture per person.
    for (const member of shown) faces.appendChild(makeFace(member));
    // The rest are counted in one bubble.
    if (members().length > shown.length) {
      // The bubble.
      const more = document.createElement("div");
      // It looks like a picture but holds text, so it gets its own extra class.
      more.className = "dc-face dc-more";
      // "+" and how many are left out.
      more.textContent = `+${members().length - shown.length}`;
      // Add it at the end of the row.
      faces.appendChild(more);
    }
  }
  // Update every picture's ring (speaking) and dimming (muted) without rebuilding it.
  for (const member of shown) {
    // Find its picture.
    const face = faces.querySelector<HTMLElement>(`[data-id="${CSS.escape(member.id)}"]`);
    // Missing (cannot happen after the rebuild above): skip.
    if (!face) continue;
    // Green ring while speaking.
    face.classList.toggle("speaking", member.speaking);
    // Dim while muted.
    face.classList.toggle("muted", member.muted);
  }
  // The channel name.
  nameText.textContent = voice.channel ?? "";
}

// Tell the manager about this pill. priority 3: lower than the pop-ups and game mode (they must be able to cover it). waits: true = when something stronger takes the island the pill comes back afterwards. ms: null = it stays as long as you are in the voice channel.
registerActivity({ id: "discord", priority: 3, waits: true, ms: null, element: box, size });

// Decide whether the pill should be on the island right now, and show or hide it.
function refresh(): void {
  // Not wanted: take it off the island (does nothing when it is not there).
  if (!wanted()) {
    // End it.
    endActivity("discord");
    // Done.
    return;
  }
  // Draw the people.
  paint();
  // Show it (or keep it shown) and make the island the right size.
  showActivity("discord");
  // The number of people or the name may need another width.
  updateActivity("discord");
}

// Ask Rust to start the service, using the two texts from Settings > Discord. Rust ignores the call while an id is missing or the service already runs.
function start(): void {
  // The application id and the secret the user pasted.
  const clientId = String(getSetting("discordClientId") ?? "");
  const clientSecret = String(getSetting("discordClientSecret") ?? "");
  // Call Rust. The ".catch" keeps a plain browser tab (no Rust there) from showing an error.
  invoke("discord_start", { clientId, clientSecret }).catch(() => {});
}

// Show the pill with made-up people, for the console test (no Discord needed).
export function testDiscord(count = 4): void {
  // Some made-up names; the first one speaks, the second one is muted.
  const names = ["Lyrr", "Mira", "Omar", "Sofia", "Yassine", "Nadia", "Karim"];
  // Build as many made-up people as asked (no pictures, so the letters show).
  const people: Member[] = names.slice(0, Math.max(1, count)).map((name, index) => ({ id: String(index + 1), name, avatar: null, speaking: index === 0, muted: index === 1 }));
  // Pretend Rust sent this.
  voice = { connected: true, inChannel: true, channel: "GENERAL", members: people, mute: false, deaf: false };
  // Show it.
  refresh();
}

// Start the Discord part. main.ts calls this once.
export function initDiscord(): void {
  // Console test only (notch.discordOff() in main.ts sends this message): pretend you left the channel.
  window.addEventListener("discord-test-off", () => {
    // No picture any more.
    voice = null;
    // Take the pill off the island.
    refresh();
  });
  // Rust sends the whole picture whenever something changes (someone joins, speaks, mutes, you leave).
  listen<Voice>("discord-voice", (event) => {
    // Remember it.
    voice = event.payload;
    // Show, hide or repaint the pill.
    refresh();
  }).catch(() => {});
  // A setting changed (in the settings window or by reset).
  onSettingChange((id) => {
    // The two Discord texts: try to start again (does nothing when it already runs).
    if (id === "discordClientId" || id === "discordClientSecret") start();
    // The on / off switch: show or hide the pill.
    if (id === "discordPill") refresh();
  });
  // Start now with the saved values.
  start();
}
