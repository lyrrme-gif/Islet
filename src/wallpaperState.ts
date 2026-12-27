// wallpaperState.ts: what the Wallpaper tab remembers (task 101): which wallpaper was used last, which live video plays right now, and the favourites. Kept in the browser storage under its own name, so it survives a restart. The Wallpaper tab and wallpaperBoot.ts both use it.

// The name under which this is saved in the browser storage (not the settings name, so it never shows up in the settings window).
const STORAGE_KEY = "islet-wallpaper";

// What the last use was: a live "video", a "picture" set as the Windows wallpaper, or "none" (the live video was stopped).
export type LastKind = "video" | "picture" | "none";

// The saved data: the last wallpaper (kind + path) and the list of favourite paths.
type Saved = { kind: LastKind; path: string; favs: string[] };

// Read the saved data (called once when this file loads). Anything missing or broken becomes the empty start.
function load(): Saved {
  // The empty start: nothing used yet, no favourites.
  const empty: Saved = { kind: "none", path: "", favs: [] };
  // Reading and parsing can fail, so guard it.
  try {
    // The saved text, or null when nothing was saved yet.
    const text = localStorage.getItem(STORAGE_KEY);
    // Nothing saved: start empty.
    if (text === null) return empty;
    // Turn the text back into an object.
    const data = JSON.parse(text) as Partial<Saved> | null;
    // Not an object: start empty.
    if (typeof data !== "object" || data === null) return empty;
    // Keep only values of the right type, so a broken file can never cause trouble later.
    return {
      kind: data.kind === "video" || data.kind === "picture" ? data.kind : "none",
      path: typeof data.path === "string" ? data.path : "",
      favs: Array.isArray(data.favs) ? data.favs.filter((entry): entry is string => typeof entry === "string") : [],
    };
  } catch {
    // Broken text: start empty.
    return empty;
  }
}

// The current data in memory.
let saved: Saved = load();

// Write the data into the browser storage.
function save(): void {
  // Saving can fail (storage full or blocked); then it simply is not remembered this time.
  try {
    localStorage.setItem(STORAGE_KEY, JSON.stringify(saved));
  } catch {
    // Nothing to do.
  }
}

// Which video was chosen for which screen: "all" for every screen, "own" for screens with their own choice ("" = none there).
export type ScreenPlan = { all: string; own: Record<string, string> };
const PLAN_KEY = "islet-wallpaper-screens";

// The saved plan (nothing saved or broken = null).
export function getPlan(): ScreenPlan | null {
  try {
    const plan = JSON.parse(localStorage.getItem(PLAN_KEY) ?? "null") as ScreenPlan | null;
    return plan && typeof plan.all === "string" && typeof plan.own === "object" ? plan : null;
  } catch {
    return null;
  }
}

// Remember a choice. screen = null: every screen (the single choices are forgotten).
export function setPlan(screen: number | null, path: string): void {
  const plan = getPlan() ?? { all: live, own: {} };
  const next: ScreenPlan = screen === null ? { all: path, own: {} } : { all: plan.all, own: { ...plan.own, [screen]: path } };
  try {
    localStorage.setItem(PLAN_KEY, JSON.stringify(next));
  } catch {
    // Storage blocked: not remembered.
  }
}

// The path of the live video that plays right now (empty = none). Only kept while the app runs: a restarted app has no live window until wallpaperBoot.ts starts one.
let live = "";

// Which live video plays right now (empty text = none).
export function getLive(): string {
  return live;
}

// Remember which live video plays right now (empty text = none).
export function setLive(path: string): void {
  live = path;
}

// The last wallpaper used: its kind and path.
export function getLast(): { kind: LastKind; path: string } {
  return { kind: saved.kind, path: saved.path };
}

// Remember the last wallpaper used (and save it).
export function setLast(kind: LastKind, path: string): void {
  saved.kind = kind;
  saved.path = path;
  save();
}

// How one video is laid on the screen: whole ("fit"), cropped to fill ("fill") or bent to the screen ("stretch").
export type VideoFit = "fit" | "fill" | "stretch";
// The choices, one per video path. wallpaper.html reads this same name.
const FIT_KEY = "islet-wallpaper-fit";

// All saved choices (an empty list when nothing is saved or the text is broken).
function fits(): Record<string, VideoFit> {
  try {
    return (JSON.parse(localStorage.getItem(FIT_KEY) ?? "{}") as Record<string, VideoFit>) ?? {};
  } catch {
    return {};
  }
}

// The choice made for this video (nothing = none made).
export function getFit(path: string): VideoFit | undefined {
  return fits()[path];
}

// Remember the choice for this video. The wallpaper window hears the change and applies it at once.
export function setFit(path: string, fit: VideoFit): void {
  try {
    localStorage.setItem(FIT_KEY, JSON.stringify({ ...fits(), [path]: fit }));
  } catch {
    // Storage blocked: the choice is simply not kept.
  }
}

// Is this file a favourite?
export function isFavourite(path: string): boolean {
  return saved.favs.includes(path);
}

// Add the file to the favourites, or remove it when it already is one. Gives back true when it is a favourite now.
export function toggleFavourite(path: string): boolean {
  // Already a favourite: remove it.
  if (saved.favs.includes(path)) {
    saved.favs = saved.favs.filter((entry) => entry !== path);
    save();
    return false;
  }
  // Not yet: add it.
  saved.favs.push(path);
  save();
  return true;
}
