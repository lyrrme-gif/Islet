// whatsappPhoto.ts: the PHOTO PANEL under the island (task 147 step 6). When the WhatsApp message on the island is a photo, a panel below shows it, with a bigger / smaller button and a close button.

// Calling Rust, and turning a file path into an address the page can show.
import { invoke, convertFileSrc } from "@tauri-apps/api/core";
// The settings.
import { getSetting } from "../settingsStore";
// The pop-up this belongs to.
import { box, currentChat, hold, ICONS } from "./whatsapp";

// Two arrows pointing apart, for the bigger / smaller button.
const EXPAND = `<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M14 5h5v5M19 5l-6 6M10 19H5v-5M5 19l6-6"/></svg>`;

// Add the panel to the page. Called once, after initWhatsapp.
export function initWhatsappPhoto(): void {
  // The panel: the photo with two buttons on top. data-keep-open: a press here never opens the island.
  const panel = document.createElement("div");
  panel.id = "whatsapp-photo";
  panel.setAttribute("data-keep-open", "");
  panel.innerHTML = `<img alt="Photo" /><span class="wa-tools"><button type="button" class="wa-big" title="Bigger / smaller">${EXPAND}</button><button type="button" class="wa-shut" title="Close the photo">${ICONS.close}</button></span>`;
  document.body.append(panel);
  const picture = panel.querySelector("img")!;
  // The message whose photo was closed by hand.
  let closed = "";
  // The message whose photo is in the panel.
  let shown = "";

  // Tell Rust where the panel is, so it takes clicks (0 x 0 = not there).
  const report = (): void => {
    if (!("__TAURI_INTERNALS__" in window)) return;
    const r = panel.getBoundingClientRect();
    invoke("set_panel_rect", { x: r.x, y: r.y, width: r.width, height: r.height }).catch(() => {});
  };
  // Put the panel just under the island.
  const place = (): void => {
    if (!panel.classList.contains("on")) return;
    const island = document.getElementById("notch")!.getBoundingClientRect();
    panel.style.top = `${island.bottom + 8}px`;
    report();
  };
  // Take the panel away.
  const hide = (): void => {
    if (!panel.classList.contains("on")) return;
    panel.classList.remove("on", "big");
    // Only touch the pop-up's classes when needed (every change calls sync again).
    if (box.classList.contains("viewing")) box.classList.remove("viewing");
    report();
  };
  // Show or hide the panel to match the pop-up.
  const sync = (): void => {
    const message = currentChat()?.last;
    // Only for a photo that was saved, while the pop-up is on the island and its words may be seen.
    const wanted =
      !!message && message.kind === "image" && !!message.file && message.id !== closed &&
      box.classList.contains("on") && getSetting("whatsappPhoto") !== "off" &&
      (getSetting("whatsappShowText") !== "off" || box.classList.contains("reply"));
    if (!wanted) return hide();
    // A new photo: start small.
    if (shown !== message.id) {
      shown = message.id;
      panel.classList.remove("big");
      picture.src = convertFileSrc(message.file);
    }
    panel.classList.add("on");
    place();
  };

  // The pop-up changed: new message, closed, or its classes (on / reply).
  window.addEventListener("whatsapp-shown", sync);
  window.addEventListener("whatsapp-closed", () => {
    shown = "";
    hide();
  });
  new MutationObserver(sync).observe(box, { attributes: true, attributeFilter: ["class"] });
  // Follow the island while it glides, and the photo once it has loaded.
  new ResizeObserver(place).observe(document.getElementById("notch")!);
  picture.addEventListener("load", place);
  // A photo that cannot be read: no panel.
  picture.addEventListener("error", () => {
    closed = shown;
    hide();
  });
  // Looking at the photo keeps the pop-up.
  panel.addEventListener("mouseenter", () => {
    box.classList.add("viewing");
    hold(true);
  });
  panel.addEventListener("mouseleave", () => {
    box.classList.remove("viewing");
    hold(false);
  });
  panel.querySelector(".wa-big")!.addEventListener("click", () => {
    panel.classList.toggle("big");
    place();
  });
  panel.querySelector(".wa-shut")!.addEventListener("click", () => {
    closed = shown;
    hide();
    hold(false);
  });
}
