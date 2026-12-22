// whatsappPhoto.ts: the PHOTO / VIDEO PANEL under the island (task 147 step 6). A photo or video message gets an eye button; a click opens the panel below, with a bigger / smaller and a close button. Nothing opens by itself.

// Calling Rust, and turning a file path into an address the page can show.
import { invoke, convertFileSrc } from "@tauri-apps/api/core";
// The settings.
import { getSetting } from "../settingsStore";
// The pop-up this belongs to.
import { box, part, currentChat, hold, ICONS } from "./whatsapp";

// Two arrows pointing apart, for the bigger / smaller button.
const EXPAND = `<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M14 5h5v5M19 5l-6 6M10 19H5v-5M5 19l6-6"/></svg>`;

// An eye, for the button on the message.
const EYE = `<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M3 12s3-6 9-6 9 6 9 6-3 6-9 6-9-6-9-6zM12 9.5a2.5 2.5 0 100 5 2.5 2.5 0 000-5z"/></svg>`;

// Add the button and the panel. Called once, after initWhatsapp.
export function initWhatsappPhoto(): void {
  // The button on the message, left of the close button.
  const view = document.createElement("button");
  view.type = "button";
  view.className = "wa-view";
  view.innerHTML = EYE;
  part(".wa-head").insertBefore(view, part(".wa-close"));
  // The panel: the photo or video with two buttons on top. data-keep-open: a press here never opens the island.
  const panel = document.createElement("div");
  panel.id = "whatsapp-photo";
  panel.setAttribute("data-keep-open", "");
  panel.innerHTML = `<img alt="Photo" /><video controls playsinline></video><span class="wa-tools"><button type="button" class="wa-big" title="Bigger / smaller">${EXPAND}</button><button type="button" class="wa-shut" title="Close">${ICONS.close}</button></span>`;
  document.body.append(panel);
  const picture = panel.querySelector("img")!;
  const video = panel.querySelector("video")!;
  // The message that was opened by the button ("" = none).
  let opened = "";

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
  // Take the panel away and stop the video.
  const hide = (): void => {
    opened = "";
    // Only touch the pop-up's classes when needed (every change calls sync again).
    if (box.classList.contains("viewing")) box.classList.remove("viewing");
    if (!panel.classList.contains("on")) return;
    panel.classList.remove("on", "big");
    video.pause();
    video.removeAttribute("src");
    video.load();
    picture.removeAttribute("src");
    report();
  };
  // Keep the button and the panel in step with the pop-up.
  const sync = (): void => {
    const message = currentChat()?.last;
    // Only a photo or video that was saved has something to open.
    const media = !!message?.file && (message.kind === "image" || message.kind === "video") && getSetting("whatsappPhoto") !== "off";
    if (box.classList.contains("has-media") !== media) box.classList.toggle("has-media", media);
    view.title = message?.kind === "video" ? "Play the video" : "See the photo";
    // Another message, or the pop-up left the island: close.
    if (opened && (!media || message!.id !== opened || !box.classList.contains("on"))) hide();
  };
  // Open what the message holds.
  const show = (): void => {
    const message = currentChat()?.last;
    if (!message?.file) return;
    opened = message.id;
    const isVideo = message.kind === "video";
    panel.classList.toggle("is-video", isVideo);
    const player = isVideo ? video : picture;
    player.src = convertFileSrc(message.file);
    if (isVideo) video.play().catch(() => {});
    panel.classList.add("on");
    // Looking at it keeps the pop-up.
    box.classList.add("viewing");
    hold(true);
    place();
  };
  // Close it and let the pop-up's time run again.
  const shut = (): void => {
    hide();
    hold(false);
  };

  // The eye opens, a second press closes. It never opens the reply bar.
  view.addEventListener("click", (event) => {
    event.stopPropagation();
    if (opened) shut();
    else show();
  });
  // The pop-up changed: new message, closed, or its classes (on / reply).
  window.addEventListener("whatsapp-shown", sync);
  window.addEventListener("whatsapp-closed", () => {
    hide();
    box.classList.remove("has-media");
  });
  new MutationObserver(sync).observe(box, { attributes: true, attributeFilter: ["class"] });
  // Follow the island while it glides, and the photo or video once its size is known.
  new ResizeObserver(place).observe(document.getElementById("notch")!);
  picture.addEventListener("load", place);
  video.addEventListener("loadedmetadata", place);
  // Something that cannot be read: close. (Emptying the player on close also reports an error, hence the check.)
  for (const player of [picture, video]) player.addEventListener("error", () => opened && player.getAttribute("src") && shut());
  panel.querySelector(".wa-big")!.addEventListener("click", () => {
    panel.classList.toggle("big");
    place();
  });
  panel.querySelector(".wa-shut")!.addEventListener("click", shut);
}
