// fun.ts: four Home widgets from the picture set: Weather sentence, Quote, Photo and Pet.
import { el, widget } from "./islandwidgets"; // the shared widget frame
import { askWeather, formatTemp, getWeatherNow } from "./weather"; // the weather the Weather widget uses
import { getSetting } from "../settingsStore"; // one saved setting

// ---- Weather sentence: "28° now in London, sunny" in big words ----
let sayBox: HTMLElement;
function paintSay(): void {
  askWeather(); // fetch when the kept answer is old
  const now = getWeatherNow();
  // The bright words are the facts, the dim words join them. textContent, because the city comes from outside.
  const parts = now ? [formatTemp(now.temp), " now in ", now.city || "your city", ", it is ", now.condition.toLowerCase()] : ["Looking", " at the sky"];
  sayBox.replaceChildren(...parts.map((text, i) => { const word = el(i % 2 ? "span" : "b", ""); word.textContent = text; return word; }));
}
export const sayWidget = widget("weathersay", "Weather sentence", () => (sayBox = el("div", "fun-say")), 5000, paintSay);

// ---- Quote: the user's own line, or one of ours that changes every day ----
const LINES = ["Small steps still count", "Start before you feel ready", "One thing at a time", "You are doing better than you think", "Done is better than perfect", "Be kind to yourself today", "Keep going"];
let quoteBox: HTMLElement;
function paintQuote(): void {
  const own = String(getSetting("quoteText") ?? "").trim();
  quoteBox.textContent = own || LINES[Math.floor(Date.now() / 86_400_000) % LINES.length];
}
export const quoteWidget = widget("quote", "Quote", () => (quoteBox = el("div", "fun-quote")), 5000, paintQuote);

// ---- Photo: a picture the user picks; a click picks another one ----
const PHOTO_KEY = "islet-home-photo";
function buildPhoto(): HTMLElement {
  const box = el("label", "fun-photo", `<img alt=""><span>Click to add a photo</span><input type="file" accept="image/*" hidden>`);
  box.dataset.keepOpen = ""; // a click here must not close the island
  const img = box.querySelector("img")!;
  const show = (address: string) => { img.src = address; box.dataset.has = "yes"; };
  try { const saved = localStorage.getItem(PHOTO_KEY); if (saved) show(saved); } catch { /* no storage: start empty */ }
  box.querySelector("input")!.addEventListener("change", async (event) => {
    const file = (event.target as HTMLInputElement).files?.[0];
    if (!file) return;
    // Shrink it first: the browser storage also holds the settings, so it must stay small.
    const bitmap = await createImageBitmap(file);
    const scale = Math.min(1, 600 / Math.max(bitmap.width, bitmap.height));
    const canvas = document.createElement("canvas");
    canvas.width = Math.round(bitmap.width * scale);
    canvas.height = Math.round(bitmap.height * scale);
    canvas.getContext("2d")!.drawImage(bitmap, 0, 0, canvas.width, canvas.height);
    const small = canvas.toDataURL("image/jpeg", 0.82);
    show(small);
    try { localStorage.setItem(PHOTO_KEY, small); } catch { /* storage full: shown until restart */ }
  });
  return box;
}
export const photoWidget = widget("photo", "Photo", buildPhoto, 3_600_000, () => {});

// ---- Pet: our own cat, drawn with smooth shapes. It blinks, and wears a red hat in December ----
const CAT = `<svg viewBox="0 0 100 100"><path class="tail" d="M70 86q22 2 16-22"/><ellipse class="fur" cx="50" cy="74" rx="24" ry="20"/><path class="fur" d="M24 46V16l18 12h16l18-12v30z"/><ellipse class="fur" cx="50" cy="44" rx="28" ry="23"/><g class="eyes"><ellipse cx="39" cy="43" rx="4" ry="5.5"/><ellipse cx="61" cy="43" rx="4" ry="5.5"/></g><path class="nose" d="M46 52h8l-4 4z"/><path class="mouth" d="M43 59q3.5 4 7 0q3.5 4 7 0"/><g class="hat"><path d="M30 27q18-30 46-10l-8 4 4 8z"/><circle cx="76" cy="17" r="5"/></g></svg>`;
let petBox: HTMLElement;
export const petWidget = widget("pet", "Pet", () => (petBox = el("div", "fun-pet", CAT)), 60_000, () => { petBox.dataset.hat = new Date().getMonth() === 11 ? "yes" : "no"; });