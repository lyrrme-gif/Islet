// gallery.ts: the WIDGET GALLERY. A big view inside Home that shows every widget as a live preview, in groups by type. home.ts opens it and does the adding.

// The widget type and the three size names.
import { type SizeId, type Widget } from "./widgets";
// The check picture of the top bar's Done button, so both Done buttons look the same.
import { DONE_ICON } from "../tabs/tabs";

// What home.ts has to give the gallery.
export type GalleryHost = {
  widgets: Widget[]; // every widget there is
  isPlaced: (id: string) => boolean; // is it on Home already?
  liveBox: (widget: Widget) => HTMLElement; // its real box (only used while it is not on Home)
  tileBox: (id: string) => HTMLElement | null; // the box of a placed widget, to copy
  size: (widget: Widget, size: SizeId) => { w: number; h: number }; // how big it would be, in pixels
  add: (widget: Widget, size: SizeId) => boolean; // put it on Home; false = no room
  close: () => void; // the Done button
};

// The groups, in the order of the buttons. A widget that is in none of them is shown under "Tools".
const GROUPS: Record<string, string[]> = {
  Time: ["clock", "flipclock", "prayer", "weather", "monthdots", "weathersay"],
  Media: ["music", "shazam", "record"],
  PC: ["cpu", "ram", "disk", "pc", "battery", "speed", "network", "apps"],
  Tools: [], // whatever is in no other group, like the pets and the photo
};

// The group on show (it stays while the app runs).
let group = "Time";
const size: SizeId = "medium"; // every preview and new widget starts here, then resizes freely
// The previews that run now, so they can be stopped.
let running: Widget[] = [];

// A new element with a class and, maybe, words.
function el(tag: string, cls: string, words = ""): HTMLElement {
  const made = document.createElement(tag);
  made.className = cls;
  made.textContent = words;
  return made;
}

// A row of choice buttons; the chosen one is lit.
function choices(names: [string, string][], chosen: string, pick: (name: string) => void): HTMLElement {
  const row = el("div", "gal-choices");
  for (const [name, label] of names) {
    const button = el("button", "gal-choice", label);
    button.dataset.on = String(name === chosen);
    button.addEventListener("click", () => pick(name));
    row.append(button);
  }
  return row;
}

// Stop every preview that runs.
export function stopPreviews(): void {
  for (const widget of running) widget.setActive?.(false);
  running = [];
}

// Draw the whole gallery into "box".
export function drawGallery(box: HTMLElement, host: GalleryHost, note = ""): void {
  stopPreviews();
  // The top line: the groups and Done.
  const done = el("button", "gal-done"); // a round button with a check
  done.innerHTML = DONE_ICON; // the same picture as in the top bar
  done.setAttribute("aria-label", "Done"); // its name for screen readers
  done.addEventListener("click", host.close);
  const head = el("div", "gal-head");
  head.append(
    choices(Object.keys(GROUPS).map((name) => [name, name]), group, (name) => { group = name; drawGallery(box, host); }),
    done,
  );
  // The widgets of this group.
  const known = Object.values(GROUPS).flat();
  const list = host.widgets.filter((w) => GROUPS[group].includes(w.id) || (group === "Tools" && !known.includes(w.id)));
  const cards = el("div", "gal-cards");
  const started: Widget[] = [];
  for (const widget of list) {
    const placed = host.isPlaced(widget.id);
    const wanted = host.size(widget, size);
    // The frame looks like a real tile, so the widget's own CSS works in it.
    const frame = el("div", "home-tile gal-frame");
    frame.dataset.size = size;
    frame.style.width = `${wanted.w}px`;
    frame.style.height = `${wanted.h}px`;
    if (placed) {
      // Its real box is on Home, so show a still copy of it.
      const copy = host.tileBox(widget.id)?.cloneNode(true) as HTMLElement | undefined;
      if (copy) {
        copy.dataset.size = size;
        frame.append(copy);
      }
    } else {
      const live = host.liveBox(widget);
      live.dataset.size = size;
      frame.append(live);
      started.push(widget);
    }
    // The card: the preview, and its name under it. The whole card is one big button.
    const card = el("div", "gal-card");
    card.dataset.placed = String(placed);
    card.tabIndex = 0;
    card.setAttribute("role", "button");
    card.setAttribute("aria-label", placed ? `${widget.label}, on Home` : `Add ${widget.label}`);
    card.append(frame, el("span", "gal-name", placed ? `${widget.label} \u2713` : widget.label));
    const add = (): void => {
      if (host.isPlaced(widget.id)) return;
      const ok = host.add(widget, size);
      drawGallery(box, host, ok ? "" : "No room left on Home");
    };
    card.addEventListener("click", add);
    card.addEventListener("keydown", (e) => { if (e.key === "Enter") add(); });
    cards.append(card);
  }
  box.replaceChildren(head, cards, el("div", "gal-note", note));
  // Start the previews once they are on the page.
  running = started;
  for (const widget of running) widget.setActive?.(true);
}
