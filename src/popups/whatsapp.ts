// whatsapp.ts: WHATSAPP ON THE ISLAND (task 147). A new message shows as a pop-up (picture, name, text, count, time). A click turns it into a reply bar (text box and emoji). It is one activity of the activity manager (activities.ts).

// Calling Rust, and hearing its messages.
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
// The activity manager.
import { registerActivity, showActivity, updateActivity, endActivity, heldPill } from "../activities";
// The settings.
import { getSetting } from "../settingsStore";

// One message as the helper reports it (see bridge.js).
export type WaMessage = { chat: string; id: string; name: string; from: string; kind: string; text: string; file: string; avatar?: string; ts: number };

// One chat that has something new: its newest message and how many are unseen.
type Chat = { last: WaMessage; count: number };

// The chats in line. The first one is on the island.
const queue: Chat[] = [];
// True while the reply bar is open.
let replying = false;
// True while the emoji grid is open.
let emojiOpen = false;
// The timer that closes a reply bar nobody uses.
let idleTimer: number | undefined;

// The emojis of the grid.
const EMOJI = ["😀", "😂", "🤣", "😊", "😍", "😘", "😎", "🤔", "😅", "😉", "🙃", "😴", "😢", "😭", "😡", "😱", "👍", "👎", "👌", "🙏", "👏", "💪", "🤝", "👋", "❤️", "💔", "🔥", "✨", "🎉", "💯", "✅", "❌"];

// Small line pictures for the buttons (24 x 24 grid).
const icon = (path: string): string => `<svg viewBox="0 0 24 24" aria-hidden="true"><path d="${path}"/></svg>`;
export const ICONS = {
  close: icon("M6 6l12 12M18 6L6 18"),
  emoji: icon("M12 3a9 9 0 100 18 9 9 0 000-18zM8.5 14.5c1 1.3 2.2 2 3.500 2s2.500-.7 3.500-2M9 9.500h.01M15 9.500h.01"),
  send: icon("M4 12l16-8-6 16-3-6z"),
};

// The box of the pop-up. data-keep-open: pressing here must never open the island.
export const box = document.createElement("div");
box.id = "whatsapp-popup";
box.setAttribute("data-keep-open", "");
box.innerHTML = `
  <div class="wa-head">
    <span class="wa-avatar"></span>
    <span class="wa-words"><span class="wa-name"></span><span class="wa-text"></span></span>
    <span class="wa-side"><span class="wa-time"></span><span class="wa-count"></span></span>
    <button type="button" class="wa-close" title="Close">${ICONS.close}</button>
  </div>
  <div class="wa-emojis"></div>
  <div class="wa-bar">
    <input class="wa-input" type="text" autocomplete="off" placeholder="Reply" maxlength="4000" />
    <button type="button" class="wa-emoji" title="Emoji">${ICONS.emoji}</button>
    <button type="button" class="wa-send" title="Send">${ICONS.send}</button>
  </div>
`;

// Find one part of the box.
export const part = <T extends HTMLElement>(selector: string): T => box.querySelector<T>(selector)!;
// The parts used often.
const input = part<HTMLInputElement>(".wa-input");
const textLine = part(".wa-text");

// The chat on the island (undefined when none).
export function currentChat(): Chat | undefined {
  return queue[0];
}

// The words for a message: its text, or what kind of thing it is.
function preview(message: WaMessage): string {
  // A label for things that are not plain text.
  const label = { image: "📷 Photo", audio: "🎤 Voice message", video: "🎬 Video", file: "📄 File" }[message.kind] ?? "";
  // Text hidden until clicked, when the setting says so.
  if (getSetting("whatsappShowText") === "off" && !replying) return "New message";
  // A group names the sender.
  const who = message.chat.endsWith("@g.us") ? message.from + ": " : "";
  // Label and words together.
  return who + [label, message.text].filter(Boolean).join(" · ");
}

// Write the first chat into the box.
function fill(): void {
  const head = queue[0];
  if (!head) return;
  const message = head.last;
  // The round picture: the contact's photo, or the first letter of the name.
  const avatar = part(".wa-avatar");
  avatar.textContent = Array.from(message.name)[0]?.toUpperCase() ?? "?";
  if (message.avatar) {
    const picture = document.createElement("img");
    picture.alt = "";
    picture.src = message.avatar;
    // A dead link leaves the letter.
    picture.addEventListener("load", () => avatar.replaceChildren(picture));
  }
  part(".wa-name").textContent = message.name;
  textLine.textContent = preview(message);
  textLine.classList.remove("wa-error");
  // Hours and minutes of the message.
  part(".wa-time").textContent = new Date(message.ts * 1000).toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" });
  // How many are unseen in this chat (hidden when only one).
  part(".wa-count").textContent = head.count > 1 ? String(head.count) : "";
  // The other parts (the photo panel) hear which message shows.
  window.dispatchEvent(new CustomEvent("whatsapp-shown"));
}

// A short note on the text line (an error).
export function note(words: string): void {
  textLine.textContent = words;
  textLine.classList.add("wa-error");
}

// Tell the manager the size changed, and keep the classes in step.
export function resize(): void {
  box.classList.toggle("reply", replying);
  box.classList.toggle("emoji", replying && emojiOpen);
  updateActivity("whatsapp");
}

// How long a pop-up stays, in milliseconds.
const popupMs = (): number => Number(getSetting("whatsappSeconds")) * 1000;

// Something was done in the reply bar: count the quiet time again. Parts that are busy (recording, a chosen file) keep it open.
export function touch(): void {
  window.clearTimeout(idleTimer);
  if (!replying) return;
  idleTimer = window.setTimeout(() => {
    // Words typed, a file or a recording: stay. Otherwise close.
    if (input.value || box.classList.contains("recording") || box.classList.contains("has-file") || box.classList.contains("picking") || box.classList.contains("viewing") || box.matches(":hover")) touch();
    else endActivity("whatsapp");
  }, 30000);
}

// Keep the pop-up while something else of it is looked at (the photo panel); false starts its time again.
export function hold(on: boolean): void {
  if (!replying && queue[0]) showActivity("whatsapp", on ? null : popupMs());
}

// Turn the pop-up into the reply bar.
function openReply(): void {
  if (replying || !queue[0]) return;
  replying = true;
  queue[0].count = 1;
  fill();
  // No time limit while replying.
  showActivity("whatsapp", null);
  resize();
  touch();
  // The text box gets the keys (after the box is on screen).
  window.setTimeout(() => input.focus({ preventScroll: true }), 50);
}

// Send what is typed.
function sendText(): void {
  const head = queue[0];
  const text = input.value.trim();
  if (!head || !text) return;
  invoke("whatsapp_send", { to: head.last.chat, text })
    .then(() => {
      input.value = "";
      // Tell the bar the box is empty again.
      input.dispatchEvent(new Event("input"));
    })
    .catch((error) => note(String(error)));
}

// The send button: other parts (file, voice) put their own action first.
export const actions: { send: () => void } = { send: sendText };

// Buttons and keys.
box.addEventListener("click", (event) => {
  // A click here never reaches the island (it would open it).
  event.stopPropagation();
  openReply();
  touch();
});
part(".wa-close").addEventListener("click", (event) => {
  event.stopPropagation();
  endActivity("whatsapp");
});
part(".wa-send").addEventListener("click", () => actions.send());
part(".wa-emoji").addEventListener("click", () => {
  emojiOpen = !emojiOpen;
  resize();
});
input.addEventListener("input", touch);
input.addEventListener("keydown", (event) => {
  // Keys typed here are only for this box.
  event.stopPropagation();
  // Enter sends (not while an accent or a word is still being composed).
  if (event.key === "Enter" && !event.isComposing) actions.send();
  if (event.key === "Escape") endActivity("whatsapp");
});
// The emoji buttons.
for (const sign of EMOJI) {
  const button = document.createElement("button");
  button.type = "button";
  button.textContent = sign;
  button.addEventListener("click", () => {
    // Put it where the cursor is in the text.
    input.setRangeText(sign, input.selectionStart ?? input.value.length, input.selectionEnd ?? input.value.length, "end");
    input.dispatchEvent(new Event("input"));
    input.focus({ preventScroll: true });
  });
  part(".wa-emojis").append(button);
}
// Resting the cursor on the pop-up keeps it; leaving starts its time again.
box.addEventListener("mouseenter", () => {
  if (!replying) showActivity("whatsapp", null);
});
box.addEventListener("mouseleave", () => {
  // An opened photo or video keeps it too.
  if (!replying && queue[0] && !box.classList.contains("viewing")) showActivity("whatsapp", popupMs());
});

// Its small pill while it waits.
const waiting = heldPill("WhatsApp");

// The activity: stronger than the other pop-ups, waits when the island is open.
registerActivity({
  id: "whatsapp",
  priority: 50,
  waits: true,
  // While an answer is on the island it waits beside it, unless the person is replying or looking at a photo.
  held: () => (replying || box.classList.contains("viewing") ? null : waiting),
  ms: 6000,
  element: box,
  size: () => ({ width: 340, height: !replying ? 62 : emojiOpen ? 200 : 108 }),
  onEnd: () => {
    // Forget this chat and everything typed for it.
    queue.shift();
    replying = false;
    emojiOpen = false;
    input.value = "";
    window.clearTimeout(idleTimer);
    box.classList.remove("reply", "emoji");
    window.dispatchEvent(new CustomEvent("whatsapp-closed"));
    // The next chat in line.
    if (queue[0]) {
      fill();
      showActivity("whatsapp", popupMs());
    }
  },
});

// A new message arrived.
export function showWhatsapp(message: WaMessage): void {
  if (getSetting("whatsappEnabled") === "off" || getSetting("whatsappNotify") === "off") return;
  // Old news (the PC slept): skip.
  if (Date.now() / 1000 - message.ts > 120) return;
  // The same chat already in line: newer words, one more.
  const known = queue.find((chat) => chat.last.chat === message.chat);
  if (known) {
    known.last = { ...message, avatar: message.avatar || known.last.avatar };
    known.count += 1;
    if (known !== queue[0]) return;
    fill();
    // A pop-up gets its full time again; a reply bar stays as it is.
    if (!replying) showActivity("whatsapp", popupMs());
    return;
  }
  // At most 5 chats; the oldest waiting one goes.
  queue.push({ last: message, count: 1 });
  if (queue.length > 5) queue.splice(1, 1);
  if (queue.length === 1) {
    fill();
    showActivity("whatsapp", popupMs());
  }
}

// Start listening. main.ts calls this once.
export function initWhatsapp(): void {
  listen<WaMessage>("whatsapp-message", (event) => showWhatsapp(event.payload)).catch(() => {});
  // Did a message we sent go through?
  listen<{ ok: boolean; error?: string }>("whatsapp-sent", (event) => {
    if (!event.payload.ok) note("Not sent: " + (event.payload.error ?? "unknown error"));
    else if (replying) {
      // It went: say so in the text line, in the normal colour.
      textLine.textContent = "Sent ✓";
      textLine.classList.remove("wa-error");
    }
  }).catch(() => {});
}
