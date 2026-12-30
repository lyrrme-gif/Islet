// gallery.ts: the WIDGET GALLERY. A big view inside Home that shows every widget as a live preview, in groups by type. home.ts opens it and does the adding.

// The widget type and the three size names.
import { type SizeId, type Widget } from "./widgets";
// The check picture of the top bar's Done button, so both Done buttons look the same.
import { DONE_ICON } from "../tabs/tabs";
import { allLook, nextAllLook, paintMode } from "./modes"; // photo, cat and dog; the look of a preview

// What home.ts has to give the gallery.
export type GalleryHost = {
  widgets: Widget[]; // every widget there is
  isPlaced: (id: string) => boolean; // is it on Home already?
  liveBox: (widget: Widget) => HTMLElement; // its real box (only used while it is not on Home)
  tileBox: (id: string) => HTMLElement | null; // the box of a placed widget, to copy
  size: (widget: Widget, size: SizeId) => { w: number; h: number }; // how big it would be, in pixels
  fits: (widget: Widget, size: SizeId) => boolean; // is there room for it on Home?
  pick: (widget: Widget, size: SizeId, at?: { x: number; y: number }) => void; // take it in the hand, at this screen point
  close: () => void; // the Done button
};

// The groups, in the order of the buttons; inside a group the widgets show in this order too. A widget in none of them is under "Fun".
export const GROUPS: Record<string, string[]> = {
  Clock: ["clock", "flipclock", "monthdots", "weekcal", "focus", "prayer"], // the time and the date
  Weather: ["weather", "forecast", "weathersay"], // the sky
  Music: ["music", "shazam", "record"], // sound and recording
  System: ["cpu", "ram", "battery", "disk", "network", "apps"], // how the computer is doing
  Fun: [], // whatever is in no other group, like the pets and the photo
};

// The group on show (it stays while the app runs).
let group = "Clock";
// The group that was on show at the last drawing, so the lit pill can slide from there.
let shown = group;
// Every preview is shown (and placed) at the widget's biggest size, the last one in its list.
const sizeOf = (widget: Widget): SizeId => widget.sizes[widget.sizes.length - 1].id;
// The previews that run now, so they can be stopped.
let running: Widget[] = [];

// A new element with a class and, maybe, words.
function el(tag: string, cls: string, words = ""): HTMLElement {
  const made = document.createElement(tag);
  made.className = cls;
  made.textContent = words;
  return made;
}

// A segmented bar of choice buttons; a lit pill slides behind the chosen one.
function choices(names: [string, string][], chosen: string, pick: (name: string) => void): HTMLElement {
  const row = el("div", "gal-choices");
  const place = (name: string): string => String(names.findIndex(([n]) => n === name)); // its number in the row
  const thumb = el("span", "gal-thumb"); // the lit pill
  thumb.style.setProperty("--from", place(shown)); // where it starts sliding
  thumb.style.setProperty("--at", place(chosen)); // where it stops
  shown = chosen; // the next drawing starts from here
  row.append(thumb);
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
export function drawGallery(box: HTMLElement, host: GalleryHost): void {
  stopPreviews();
  // The top line: the groups and Done.
  const done = el("button", "gal-done"); // a round button with a check
  done.innerHTML = DONE_ICON; // the same picture as in the top bar
  done.setAttribute("aria-label", "Done"); // its name for screen readers
  done.addEventListener("click", host.close);
  // The theme button: every click gives all widgets the next look.
  const theme = el("button", "gal-done"); // the same round button as Done
  theme.innerHTML = `<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><circle cx="12" cy="12" r="8"/><path d="M12 4a8 8 0 0 1 0 16z" fill="currentColor"/></svg>`; // a half-filled circle
  theme.title = `Theme: ${allLook()}`; // says which one is on
  theme.setAttribute("aria-label", `Change the theme of all widgets (now ${allLook()})`);
  theme.addEventListener("click", () => { nextAllLook(host.widgets.map((w) => w.id)); drawGallery(box, host); }); // draw again in the new look
  const buttons = el("div", "gal-buttons"); // theme and Done, side by side
  buttons.append(theme, done);
  const head = el("div", "gal-head");
  head.append(
    choices(Object.keys(GROUPS).map((name) => [name, name]), group, (name) => { group = name; drawGallery(box, host); }),
    buttons,
  );
  // The widgets of this group.
  const known = Object.values(GROUPS).flat();
  const list = host.widgets.filter((w) => GROUPS[group].includes(w.id) || (group === "Fun" && !known.includes(w.id)))
    .sort((a, b) => GROUPS[group].indexOf(a.id) - GROUPS[group].indexOf(b.id)); // the order written in the group
  const cards = el("div", "gal-cards");
  const started: Widget[] = [];
  for (const widget of list) {
    const placed = host.isPlaced(widget.id);
    const wanted = host.size(widget, sizeOf(widget));
    // The frame looks like a real tile, so the widget's own CSS works in it.
    const frame = el("div", "home-tile gal-frame");
    frame.dataset.size = sizeOf(widget);
    frame.dataset.widget = widget.id; // the same name a Home tile has, so the CSS for this one widget works here too
    frame.style.width = `${wanted.w}px`;
    frame.style.height = `${wanted.h}px`;
    if (placed) {
      // Its real box is on Home, so show a still copy of it.
      const copy = host.tileBox(widget.id)?.cloneNode(true) as HTMLElement | undefined;
      if (copy) {
        copy.dataset.size = sizeOf(widget);
        frame.append(copy);
      }
    } else {
      const live = host.liveBox(widget);
      live.dataset.size = sizeOf(widget);
      frame.append(live);
      started.push(widget);
    }
    if (frame.firstElementChild) paintMode(widget.id, frame.firstElementChild as HTMLElement); // the chosen look, on the box and its frame
    // The card: the preview, and its name under it. The whole card is one big button.
    const card = el("div", "gal-card");
    card.dataset.placed = String(placed);
    card.tabIndex = 0;
    card.setAttribute("role", "button");
    card.setAttribute("aria-label", placed ? `${widget.label}, on Home` : `Add ${widget.label}`);
    card.append(frame, el("span", "gal-name", placed ? `${widget.label} \u2713` : widget.label));
    // Take this widget in the hand (not when it is on Home already).
    const pick = (at?: { x: number; y: number }): void => {
      if (host.isPlaced(widget.id)) return;
      if (host.fits(widget, sizeOf(widget))) return host.pick(widget, sizeOf(widget), at);
      // No room: stay in the gallery, shake the card and say so in place of its name.
      const name = card.querySelector(".gal-name") as HTMLElement;
      delete card.dataset.full;
      void card.offsetWidth; // makes the shake start again on a second click
      card.dataset.full = "on";
      name.textContent = "No space";
      setTimeout(() => { delete card.dataset.full; name.textContent = widget.label; }, 1500); // then the name comes back
    };
    card.addEventListener("click", (e) => pick({ x: e.clientX, y: e.clientY })); // it starts under the pointer
    card.addEventListener("keydown", (e) => { if (e.key === "Enter") pick(); }); // by keyboard there is no pointer
    cards.append(card);
  }
  box.replaceChildren(head, cards);
  // Start the previews once they are on the page.
  running = started;
  for (const widget of running) widget.setActive?.(true);
}
