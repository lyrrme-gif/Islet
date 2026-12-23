// settingsHero.ts: the LIVE PREVIEW on top of a settings page: a small screen with an Islet on it that follows your look and theme. Click it to open / close the island.
import { getSetting } from "./settingsStore"; // the chosen values
import type { Page } from "./settingsPages"; // the page shown

let open = false; // is the preview island open? (kept while you change settings)

export function makeHero(page: Page): HTMLElement {
  const hero = document.createElement("button"); // the small screen (a button, so the keyboard reaches it)
  hero.type = "button"; // never submits anything
  hero.className = open ? "hero open" : "hero"; // open or closed
  hero.dataset.look = String(getSetting("look")); // notch or pill
  hero.dataset.theme = String(getSetting("theme")); // black, glass or frost
  hero.dataset.shadow = String(getSetting("islandShadow")); // shadow on / off
  hero.setAttribute("aria-label", "Preview: click to open or close the island"); // for screen readers
  hero.innerHTML = `<span class="hero-wall"></span><span class="hero-island"><svg viewBox="0 0 24 24"><path d="${page.icon}"/></svg><b>${page.label}</b><em></em><u></u></span><small>Click the island</small>`; // wallpaper, island (icon, name, sound bars, water line), hint
  if (page.id === "wallpaper") hero.querySelector<HTMLElement>(".hero-wall")!.style.filter = `blur(${Number(getSetting("wallpaperBlur")) / 4}px) brightness(${1 - Number(getSetting("wallpaperDim")) / 100})`; // show blur and dim
  hero.addEventListener("click", () => hero.classList.toggle("open", (open = !open))); // open / close
  return hero;
}
