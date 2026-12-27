// lyrics.ts: the desktop music widget's lyrics, moving like the Music tab's (tabs/music.ts): the column glides to the sung line and its words light up one by one.
import { guessWords } from "../lyricsGuess"; // word times for songs that only have line times
import { getSetting } from "../settingsStore"; // the island's lyric settings

export type Timed = { t: number; text: string; words?: { t: number; text: string }[] }; // one timed line

// Fill "box" once; the function given back is called every screen frame.
export function lyricsView(box: HTMLElement, seek: (ms: number) => void) {
  let drawn = "", sung = -1, fitted = ""; // what is built, the line being sung, the box size it was centred in
  let shown: Timed[] = []; // the lines with their word times
  return (lines: Timed[], at: number, message: string, title: string): void => {
    const style = String(getSetting("musicLyricStyle")); // line, grow or the dim whole line
    const key = `${title}|${lines.length}|${style}|${message}`; // changes with the song or when lyrics arrive
    let fresh = false; // just built: jump there without scrolling
    if (key !== drawn) {
      drawn = key; fresh = true; sung = -1; box.dataset.style = style;
      const guess = getSetting("musicLyricGuess") === "on";
      shown = lines.map((l, i) => ({ ...l, words: l.words ?? (guess ? guessWords(l.text, l.t, lines[i + 1]?.t ?? null) ?? undefined : undefined) }));
      box.replaceChildren(...(shown.length ? shown : [{ t: 0, text: message }]).map((l: Timed) => { // one paragraph per line
        const p = document.createElement("p");
        if (style !== "line" && l.words) p.append(...l.words.map((w) => Object.assign(document.createElement("span"), { textContent: w.text }))); // one box per word
        else p.textContent = l.text || "\u266a"; // plain text: it comes from the internet
        p.addEventListener("click", () => { if (shown.length && !document.documentElement.classList.contains("edit")) seek(l.t); }); // click a line to jump there
        return p;
      }));
      box.scrollTop = 0;
    }
    const raw = shown.filter((l) => l.t <= at + 150).length - 1; // the line the position points at
    const before = sung;
    if (raw > sung || (raw < sung && at < (shown[sung]?.t ?? 0) - 800)) sung = raw; // forward at once, back only for a real seek
    const now = box.children[Math.max(sung, 0)] as HTMLElement | undefined; // before the first line, rest on it
    if (now && (sung !== before || fresh || fitted !== `${box.clientWidth}x${box.clientHeight}`)) {
      fitted = `${box.clientWidth}x${box.clientHeight}`;
      const old = box.querySelector(".sung");
      if (old && old !== box.children[sung]) { old.querySelectorAll("span").forEach((s) => { s.classList.add("on"); s.classList.remove("now"); }); old.classList.remove("sung"); } // it is over: it just fades
      if (sung >= 0 || !shown.length) now.classList.add("sung");
      box.scrollTo({ top: now.offsetTop - box.clientHeight / 2 + now.offsetHeight / 2, behavior: fresh ? "instant" : "smooth" }); // keep it in the middle
    }
    const words = shown[sung]?.words; // light the words of the sung line one by one
    if (!words) return;
    const spans = box.querySelectorAll(".sung span");
    let newest = -1;
    spans.forEach((s, i) => { const lit = words[i]?.t <= at + 40; s.classList.toggle("on", lit); if (lit) newest = i; });
    spans.forEach((s, i) => s.classList.toggle("now", i === newest)); // only the newest word glows
  };
}