// clipboard.ts: the Clipboard tab. A row of cards, newest first (pinned cards first of all): each card is a file you DROPPED on the tab (since 2026-12-12 copies get no card here; they only feed the Copied chip). Click a card = it goes back on the Windows clipboard, so Ctrl+V pastes it anywhere. Small buttons on a card: pin, open, show in Explorer, remove. "Clear" removes every card that is not pinned. You can also DROP files on the tab to keep them here.
// The engine is Rust (src-tauri/src/clipboard.rs): it watches the clipboard and sends the whole list in the event "clipboard-items". This page only shows the list and sends the button presses back.
// Idea from Lyra's Clipboard tab (cards of text and files with copy, open, reveal, remove, clear), made better: pictures, pin, the program a copy came from, "time ago", and password-manager copies never show up.

// Bring in the Tab type, so the checker knows what a tab must have.
import type { Tab } from "./tabs";
// invoke = call a Rust command; listen = hear a Rust event.
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
// The window's own drag-and-drop hook (Tauri hands us the real file paths of dropped files).
import { getCurrentWebview } from "@tauri-apps/api/webview";
// The ghost chip that follows the mouse while files are dragged over the tab (all its looks and swinging live in clipboardGhost.ts).
import { ghostFollow, ghostHide, ghostSettle, setGhostFiles } from "./clipboardGhost";

// One card, as Rust sends it (the same names as ItemOut in clipboard.rs).
type Card = {
  // The number that says which card.
  id: number;
  // "text", "files" or "image".
  kind: string;
  // The start of the text (only for text).
  text: string;
  // How many letters the whole text has.
  text_len: number;
  // The file paths (our own copies) and their names and sizes.
  files: string[];
  names: string[];
  sizes: number[];
  // The short title.
  label: string;
  // "clip" (copied) or "drop" (dropped on the tab).
  source: string;
  // The program it was copied from ("Chrome"), or empty.
  app: string;
  // Is it pinned?
  pinned: boolean;
  // When, in milliseconds since 1970.
  ts: number;
  // The small preview picture as a data URL (only for pictures).
  thumb: string;
  // The picture's size in pixels.
  width: number;
  height: number;
};

// The cards on screen, in the order Rust sent them.
let cards: Card[] = [];
// Is the tab on screen right now? Only then does it paint (the list itself is always kept up to date).
let active = false;
// The page's parts. They are found once, in build().
let page: HTMLElement;
// The box that holds the cards (it scrolls sideways).
let row: HTMLElement;
// The small count next to the caption ("12 items").
let countText: HTMLElement;
// The short message after a button press ("Copied").
let noteText: HTMLElement;
// The Clear button.
let clearBtn: HTMLButtonElement;
// The id of the timer that keeps the "time ago" texts fresh while the tab is on screen (0 = not running).
let tick = 0;
// The id of the timer that wipes the short message again.
let noteTimer = 0;

// The small icons of the card buttons (on a 14 x 14 grid, drawn in the text colour).
const ICONS = {
  // A pin.
  pin: `<svg viewBox="0 0 14 14" aria-hidden="true"><path d="M8.6 1.8l3.6 3.6-1.5.5-2 2 .3 2.4-.9.9-2.2-2.2-3.1 3.1-.6-.6 3.1-3.1L3 6.2l.9-.9 2.4.3 2-2z" fill="none" stroke="currentColor" stroke-width="1.2" stroke-linejoin="round"/></svg>`,
  // A box with an arrow out of it (open).
  open: `<svg viewBox="0 0 14 14" aria-hidden="true"><path d="M6 3H3.5a1 1 0 0 0-1 1v6.5a1 1 0 0 0 1 1H10a1 1 0 0 0 1-1V8M8 2.5h3.5V6M11.5 2.5L6.5 7.5" fill="none" stroke="currentColor" stroke-width="1.3" stroke-linecap="round" stroke-linejoin="round"/></svg>`,
  // A folder (show in Explorer).
  reveal: `<svg viewBox="0 0 14 14" aria-hidden="true"><path d="M2 4.2a1 1 0 0 1 1-1h2.4l1.2 1.3H11a1 1 0 0 1 1 1V10a1 1 0 0 1-1 1H3a1 1 0 0 1-1-1z" fill="none" stroke="currentColor" stroke-width="1.3" stroke-linejoin="round"/></svg>`,
  // A cross (remove).
  remove: `<svg viewBox="0 0 14 14" aria-hidden="true"><path d="M3.5 3.5l7 7M10.5 3.5l-7 7" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round"/></svg>`,
  // A page with a folded corner (the picture of a file card).
  file: `<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M7 3.5h6.5L18 8v11a1.5 1.5 0 0 1-1.5 1.5h-9A1.5 1.5 0 0 1 6 19V5A1.5 1.5 0 0 1 7 3.5z" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linejoin="round"/><path d="M13.5 3.5V8H18" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linejoin="round"/></svg>`,
};

// "2 min", "3 h", "yesterday": how long ago a moment was, in a few letters.
function ago(ts: number): string {
  // Seconds since then (never negative).
  const seconds = Math.max(0, Math.floor((Date.now() - ts) / 1000));
  // Under a minute.
  if (seconds < 60) return "now";
  // Under an hour: minutes.
  if (seconds < 3600) return `${Math.floor(seconds / 60)} min`;
  // Under a day: hours.
  if (seconds < 86400) return `${Math.floor(seconds / 3600)} h`;
  // Longer: days.
  return `${Math.floor(seconds / 86400)} d`;
}

// A file size in a few letters ("3.2 MB").
function sizeText(bytes: number): string {
  // Small sizes stay in bytes or KB.
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${Math.round(bytes / 1024)} KB`;
  // Bigger ones in MB or GB with one decimal.
  if (bytes < 1024 * 1024 * 1024) return `${(bytes / 1024 / 1024).toFixed(1)} MB`;
  return `${(bytes / 1024 / 1024 / 1024).toFixed(1)} GB`;
}

// Show a short message in the header for a moment ("Copied", "Pinned" ...).
function note(text: string, bad = false): void {
  // Write it and mark it red when it is an error.
  noteText.textContent = text;
  noteText.dataset.bad = String(bad);
  noteText.dataset.show = "true";
  // Wipe it again after a moment (a newer message restarts the wait).
  window.clearTimeout(noteTimer);
  noteTimer = window.setTimeout(() => (noteText.dataset.show = "false"), 1600);
}

// Press a button of a card: ask Rust to do it and show its answer.
function act(card: Card, action: string): void {
  // The answer is a short message (or the reason it failed).
  invoke<string>("clipboard_action", { id: card.id, action })
    .then((message) => {
      // "remove" and "pin" change the list, which Rust sends back by itself; the others only need a message.
      note(message);
    })
    .catch((reason) => note(String(reason), true));
}

// Make one small round button of a card.
function toolButton(icon: string, label: string, onPress: () => void, on = false): HTMLButtonElement {
  // A real button, so the keyboard can reach it.
  const button = document.createElement("button");
  button.type = "button";
  button.className = "cb-tool";
  // The name (tooltip and screen readers).
  button.title = label;
  button.setAttribute("aria-label", label);
  // Lit when it is "on" (for the pin).
  button.dataset.on = String(on);
  button.innerHTML = icon;
  // The press does its job and must not also count as a press on the card itself.
  button.addEventListener("click", (event) => {
    event.stopPropagation();
    onPress();
  });
  return button;
}

// Build the picture part of a card (what you see in its middle).
function previewOf(card: Card): HTMLElement {
  // The box.
  const box = document.createElement("div");
  box.className = "cb-preview";
  if (card.kind === "image") {
    // A picture: its small preview, cut to fill the box.
    const image = document.createElement("img");
    image.className = "cb-img";
    image.src = card.thumb;
    image.alt = "";
    image.draggable = false;
    box.appendChild(image);
  } else if (card.kind === "files") {
    // Files: a page icon, the first name, and "+N" or the size under it.
    const icon = document.createElement("div");
    icon.className = "cb-fileicon";
    icon.innerHTML = ICONS.file;
    const name = document.createElement("div");
    name.className = "cb-filename";
    name.textContent = card.names[0] || card.label;
    const more = document.createElement("div");
    more.className = "cb-filemore";
    // Several files: "+2 more". One file: its size.
    more.textContent = card.names.length > 1 ? `+${card.names.length - 1} more` : sizeText(card.sizes[0] || 0);
    box.append(icon, name, more);
  } else {
    // Text: the start of the text, cut by the CSS after a few lines.
    const text = document.createElement("div");
    text.className = "cb-text";
    text.textContent = card.text;
    box.appendChild(text);
  }
  return box;
}

// Build one whole card.
function makeCard(card: Card, fresh: boolean): HTMLElement {
  // The card box. It carries the kind (for colours), "pinned" and "new" (for the pop-in).
  const box = document.createElement("div");
  box.className = `cb-card${fresh ? " new" : ""}`;
  box.dataset.kind = card.kind;
  box.dataset.pinned = String(card.pinned);
  // The main part is one big button: a press puts the card back on the clipboard.
  const main = document.createElement("button");
  main.type = "button";
  main.className = "cb-main";
  main.title = card.kind === "text" ? "Copy this text again" : "Copy again";
  main.addEventListener("click", () => {
    act(card, "copy");
    // A short flash so you see it worked.
    box.classList.remove("flash");
    // Reading offsetWidth makes the browser restart the animation.
    void box.offsetWidth;
    box.classList.add("flash");
  });
  // The foot of the card: where it came from and how long ago.
  const foot = document.createElement("div");
  foot.className = "cb-foot";
  const from = document.createElement("span");
  from.className = "cb-from";
  from.textContent = card.source === "drop" ? "Dropped" : card.app || (card.kind === "image" ? "Picture" : card.kind === "files" ? "Files" : "Text");
  const when = document.createElement("span");
  when.className = "cb-when";
  when.dataset.ts = String(card.ts);
  when.textContent = ago(card.ts);
  foot.append(from, when);
  main.append(previewOf(card), foot);
  // The small buttons (they show when the mouse is over the card, a pinned card always shows its pin).
  const tools = document.createElement("div");
  tools.className = "cb-tools";
  tools.appendChild(toolButton(ICONS.pin, card.pinned ? "Unpin" : "Pin", () => act(card, "pin"), card.pinned));
  // Files and pictures can be opened and shown in Explorer; plain text cannot.
  if (card.kind !== "text") {
    tools.appendChild(toolButton(ICONS.open, "Open", () => act(card, "open")));
    tools.appendChild(toolButton(ICONS.reveal, "Show in Explorer", () => act(card, "reveal")));
  }
  tools.appendChild(toolButton(ICONS.remove, "Remove", () => act(card, "remove")));
  box.append(main, tools);
  return box;
}

// The ids of the cards that were on screen at the last paint, so a NEW card can pop in. null = nothing painted yet (the first paint is not "new").
let seen: Set<number> | null = null;

// Show the list on the page.
function paint(): void {
  // Nothing to paint before the page is built or while the tab is hidden.
  if (!page || !active) return;
  // The count in the header.
  countText.textContent = cards.length === 0 ? "" : cards.length === 1 ? "1 item" : `${cards.length} items`;
  // "Clear" only exists while there is something that is not pinned.
  clearBtn.hidden = !cards.some((card) => !card.pinned);
  // Nothing at all: one friendly line.
  if (cards.length === 0) {
    const empty = document.createElement("div");
    empty.className = "cb-none";
    empty.textContent = "Drop files on this tab to keep them here.";
    row.replaceChildren(empty);
    seen = new Set();
    return;
  }
  // One card per item.
  row.replaceChildren(...cards.map((card) => makeCard(card, seen !== null && !seen.has(card.id))));
  // Remember what is on screen now.
  seen = new Set(cards.map((card) => card.id));
}

// Keep the "time ago" texts fresh (called every 30 seconds while the tab is on screen).
function refreshTimes(): void {
  // Every time text knows its moment.
  for (const element of row.querySelectorAll<HTMLElement>(".cb-when")) {
    element.textContent = ago(Number(element.dataset.ts));
  }
}

// Find one element inside the page by its CSS selector. If it is missing the page was built wrong, so say so clearly.
function find<T extends Element>(selector: string): T {
  // Ask the page for it.
  const element = page.querySelector<T>(selector);
  // Not there: a mistake in the page text below, stop with a clear message.
  if (!element) throw new Error(`clipboard.ts: ${selector} is missing in the page`);
  // Give it back.
  return element;
}

// Is a point of the screen (in CSS pixels) inside the page?
function insidePage(x: number, y: number): boolean {
  // The page's box on the screen.
  const box = page.getBoundingClientRect();
  return x >= box.left && x <= box.right && y >= box.top && y <= box.bottom;
}

// Listen for files dropped on the window. Tauri gives the real paths. Only drops that land on this tab (while it is on screen) count.
function initDrop(): void {
  // Asking for the webview can fail at once (a plain browser has no Tauri), so the whole thing is wrapped: dropping is a bonus, the tab must still be built.
  try {
    getCurrentWebview()
      .onDragDropEvent((event) => {
        const payload = event.payload;
        // Remember what is dragged (the file paths come only with "enter"), even while the tab is hidden: the drag may enter over the pill and the tab opens afterwards.
        if (payload.type === "enter") setGhostFiles(payload.paths);
        // Not on screen: ignore everything.
        if (!active) return;
        if (payload.type === "leave") {
          // The files left the window: the ghost chip fades away.
          ghostHide();
          page.dataset.drop = "false";
          return;
        }
        // The position is in real screen dots; the page measures in CSS pixels.
        const ratio = window.devicePixelRatio || 1;
        const over = insidePage(payload.position.x / ratio, payload.position.y / ratio);
        if (payload.type === "drop") {
          page.dataset.drop = "false";
          // Dropped on the tab: Rust copies the files into its own folder and makes cards.
          if (over && payload.paths.length > 0) {
            invoke("clipboard_add_files", { paths: payload.paths });
            // The ghost chip flies to where the new card appears (the left end of the row), shrinks and fades.
            setGhostFiles(payload.paths);
            const rowBox = row.getBoundingClientRect();
            ghostSettle(rowBox.left + 70, rowBox.top + 8);
          } else {
            // Dropped beside the tab: the ghost just fades.
            ghostHide();
          }
        } else {
          // Still dragging (enter or over): light up the page while the files are above it.
          page.dataset.drop = String(over);
          // The ghost chip hangs from the mouse while it is over the tab, and fades when it is beside it.
          if (over) ghostFollow(payload.position.x / ratio, payload.position.y / ratio);
          else ghostHide();
        }
      })
      .catch(() => {
        // The hook is not available: the tab still works without dropping.
      });
  } catch {
    // No Tauri here: nothing to hook.
  }
}

// The Clipboard tab: its id, its name, its icon (a clipboard, on a 20 x 20 grid) and the functions that build and run its page.
export const clipboardTab: Tab = {
  // The name for the code (the setting is "tabOn_clipboard").
  id: "clipboard",
  // The name people read.
  label: "Clipboard",
  // The icon: a board with a clip on top and two lines of text. "currentColor" means "use the text colour".
  icon: `<svg viewBox="0 0 20 20" aria-hidden="true"><rect x="4" y="4.5" width="12" height="12.5" rx="2.6" fill="none" stroke="currentColor" stroke-width="1.6"/><rect x="7.4" y="2.6" width="5.2" height="3.4" rx="1.4" fill="none" stroke="currentColor" stroke-width="1.5"/><path d="M7.2 10h5.6M7.2 13h3.6" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round"/></svg>`,
  // Builds the page once, at start.
  build: () => {
    // Make the box of the page.
    page = document.createElement("div");
    // Its class, so clipboard.css can style it.
    page.className = "cb";
    page.dataset.drop = "false";
    // The content: a header (caption, count, message, Clear) and the row of cards.
    page.innerHTML = `
      <div class="cb-head">
        <div class="cb-cap">Clipboard</div>
        <div class="cb-count"></div>
        <div class="cb-note" data-show="false"></div>
        <button class="cb-clear" type="button" hidden>Clear</button>
      </div>
      <div class="cb-row"></div>
      <div class="cb-dropmsg">Drop files to keep them here</div>`;
    // Find the parts and remember them.
    countText = find(".cb-count");
    noteText = find(".cb-note");
    clearBtn = find(".cb-clear");
    row = find(".cb-row");
    // "Clear" removes every card that is not pinned (Rust sends the new list back).
    clearBtn.addEventListener("click", () => {
      invoke("clipboard_clear");
    });
    // The mouse wheel scrolls the row sideways (a normal wheel only goes up and down).
    row.addEventListener(
      "wheel",
      (event) => {
        // Only turn an up / down wheel into a sideways move.
        if (Math.abs(event.deltaY) > Math.abs(event.deltaX)) {
          row.scrollLeft += event.deltaY;
          event.preventDefault();
        }
      },
      { passive: false },
    );
    // Hear every change of the list. The list is kept up to date even while the tab is hidden, so it is right the moment you open it.
    listen<Card[]>("clipboard-items", (event) => {
      // Only the files you DROPPED on this tab are shown (user, 2026-12-12); copies still go through Rust for the Copied chip, they just do not get a card here.
      cards = event.payload.filter((card) => card.source === "drop");
      paint();
    });
    // The list that already exists at start.
    invoke<Card[]>("clipboard_snapshot")
      .then((list) => {
        cards = list.filter((card) => card.source === "drop");
        paint();
      })
      .catch(() => {
        // No Rust (a plain browser): the tab just stays empty.
      });
    // Dropped files.
    initDrop();
    // Give the page back to tabs.ts.
    return page;
  },
  // Called by tabs.ts: true = the Clipboard tab is on screen, false = it is not.
  setActive: (on) => {
    // Remember it.
    active = on;
    // Leaving the tab in the middle of a drag: the ghost chip goes away.
    if (!on) ghostHide();
    // Keep the "time ago" fresh only while someone looks.
    window.clearInterval(tick);
    tick = 0;
    if (on) {
      // Coming back on screen: show the list as it is now, and treat everything as "already seen" so cards do not all pop in again.
      seen = null;
      paint();
      tick = window.setInterval(refreshTimes, 30000);
    }
  },
};
