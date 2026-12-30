// appIcon.ts: the little icon of whatever plays the music (the app, or the website in a browser), for the Music tab's cover and the music pill.
import { invoke } from "@tauri-apps/api/core"; // calls a Rust function
import { isBrowser } from "./musicList"; // is this app a web browser?

const icons = new Map<string, string>(); // app or site + size -> the shrunk picture (empty = asked, nothing yet)
const sites = new Map<string, string>(); // app + song -> the website it plays on, once seen
const looked = new Map<string, number>(); // app + song -> when we last read the window titles
const LOOK_AGAIN_MS = 2000; // how often to look while the site is unknown

// The icon to show now (empty = none yet). ready() is called when a new answer arrived, so the caller draws again. size = the css pixels it will cover.
export function appIconFor(app: string, title: string, size: number, ready: () => void): string {
  if (!app) return ""; // nothing plays
  const song = `${app}|${title}`; // names this song in this app
  if (isBrowser(app) && !sites.has(song) && Date.now() - (looked.get(song) ?? 0) > LOOK_AGAIN_MS) { // a browser, site not known yet
    looked.set(song, Date.now()); // just looked
    invoke<string | null>("media_site", { title }).then((site) => { if (site) { sites.set(song, site); ready(); } }).catch(() => {}); // remembered, so switching tabs later changes nothing
  }
  const site = sites.get(song); // the website, if known
  const what = site ?? app; // whose icon
  const key = `${what}|${size}`; // one picture per size
  if (!icons.has(key)) { // ask once
    icons.set(key, "");
    const asked = site ? invoke<string | null>("site_icon", { site }) : invoke<string | null>("media_app_icon", { app });
    asked.then(async (source) => {
      if (!source) { if (site) window.setTimeout(() => icons.delete(key), 30000); return; } // no internet: try a site again later
      icons.set(key, await shrink(source, size));
      ready();
    }).catch(() => {}); // nothing in a plain browser
  }
  return icons.get(key) || (site ? icons.get(`${app}|${size}`) ?? "" : ""); // the browser's icon while the site's one is on its way
}

// Letting the page squeeze a big picture into a corner looks jagged, so shrink it here, in halves, to exactly the screen pixels it covers.
export async function shrink(source: string, size: number): Promise<string> {
  const image = new Image(); // the big picture
  image.src = source;
  await image.decode(); // wait until it can be drawn
  const target = Math.round(size * window.devicePixelRatio);
  let from: CanvasImageSource = image; // what the next step copies
  let width = image.naturalWidth;
  for (;;) { // one step at a time
    const next = Math.max(target, Math.ceil(width / 2)); // half, but never below the target
    const canvas = document.createElement("canvas");
    canvas.width = canvas.height = next;
    const pen = canvas.getContext("2d")!;
    pen.imageSmoothingQuality = "high"; // smooth edges
    pen.drawImage(from, 0, 0, next, next);
    if (next === target) return canvas.toDataURL();
    from = canvas;
    width = next;
  }
}