// musicAura.ts: the COLOUR BACKGROUND behind the Music tab and behind the music pill (only with the cover colours on). Two looks, chosen by the caller: "aura" (the soft blobs below) or "glow" (the Lyra glow, glowLook.ts); "off" draws nothing.
// Three big soft blobs of light in the two cover colours drift slowly behind the player and the lyrics, glow brighter with the sound and swell at a beat. The blobs are drawn very small (a quarter of the size) and stretched, which makes them blurry for free and cheap. The cut to the island's shape is done at full screen resolution, so the colour reaches the very edge.

import type { Palette } from "./coverColour"; // the two cover colours
import { glassSwell } from "../glass/glass"; // where the island edge swells right now (every theme)
import { swollenOutline } from "../glass/blackSwell"; // the outline with that swell
import { paintGlow } from "./glowLook"; // the Lyra glow look (task 123)

export type AuraLook = "aura" | "glow" | "off"; // which look to draw (the settings tabMusicBackdrop / musicPillGlow use the same words)
export function auraLook(value: unknown): AuraLook { // turns a setting value into a look; anything unknown (or missing) = the soft blobs, so a bad value can never break the picture
  return value === "glow" || value === "off" ? value : "aura";
}

const WHITE = [255, 255, 255]; // the colour without a palette (nothing is drawn then)
const SCALE = 4; // the blobs are drawn with 1/4 of the pixels they cover
// How strong the colour is in each theme: k multiplies every blob, cap is the strongest a blob may get. Black keeps the full aurora; Glass shows only a faint hint (the desktop shines through, so strong colour would wash out the text); Frost is as strong as Black (music.css fades it out toward the top, which is plain black).
const LOOKS: Record<string, { k: number; cap: number; glow: number }> = { default: { k: 1, cap: 0.5, glow: 1 }, glass: { k: 0.4, cap: 0.26, glow: 0.45 }, frost: { k: 1, cap: 0.5, glow: 1 } }; // glow = the strength of the Lyra glow in that theme

// What the tab hands over on every frame.
export interface AuraInput {
  time: number; // the browser's frame time in milliseconds
  playing: boolean; // true = the blobs drift and glow, false = they dim and nearly stop
  level: number; // how loud the sound is, 0..1
  beat: number; // 1 right at a beat, fading to 0
  palette?: Palette | null; // the two cover colours; null or missing = nothing is drawn (the aura fades out)
}

// The island's real outline right now (body, rounded corners and, when attached, the flared shoulders): the same path that draws the black island (#notch-shape). Its "d" glides with the island, so the computed value is read on every frame. The result is cached while the text stays the same.
let shapeText = ""; // the last "d" text
let shapePath: Path2D | null = null; // and its Path2D
function islandShape(): Path2D | null {
  const el = document.querySelector<SVGPathElement>("#notch-shape path"); // the black shape's path
  if (!el) return null; // no shape: the caller falls back to the island box
  const raw = getComputedStyle(el).getPropertyValue("d"); // looks like: path("M 0 0 ...")
  const m = /path\(\s*["']([^"']*)["']\s*\)/.exec(raw); // the drawing commands inside the quotes
  if (!m || !m[1]) return null; // not readable
  if (m[1] !== shapeText) { shapeText = m[1]; shapePath = new Path2D(m[1]); } // new outline: rebuild
  return shapePath;
}

// Makes the drawing function for one canvas. The returned function is called on every frame. "look" says which look is wanted right now (read on every frame, so a change in the settings shows at once); the Music tab and the pill each pass their own.
// "opts" is for a place with words on top (the music pill): strength = how much of the colour is kept (0..1), quiet = how much the middle is faded out (0..1) so the words there stay readable while the colour stays strong at both ends.
export function createAura(canvas: HTMLCanvasElement, look: () => AuraLook = () => "aura", opts: { strength?: number; quiet?: number } = {}): (input: AuraInput) => void {
  const keep = opts.strength ?? 1; // how much colour is kept
  const quiet = opts.quiet ?? 0; // how much the middle is faded
  const ctx = canvas.getContext("2d")!; // the pen
  const colA = [255, 255, 255]; // main colour right now (glides toward the wanted one)
  const colB = [255, 255, 255]; // partner colour right now
  let show = 0; // how much of the aura is visible (glides, so switching fades)
  let glow = 0.4; // how bright it is, 0..1 (eases toward the sound level)
  let phase = 0; // how far the blobs have drifted
  let last = 0; // time of the previous frame
  let wiped = true; // is the canvas empty right now (so a hidden aura costs nothing)
  const mask = document.createElement("canvas"); // the island's shape, the aura is cut to it
  const pen = mask.getContext("2d")!; // its pen
  const soft = document.createElement("canvas"); // the small picture with the blobs
  const paint = soft.getContext("2d")!; // its pen
  const calm = window.matchMedia("(prefers-reduced-motion: reduce)"); // true when the person asked Windows for less motion: then nothing drifts

  return ({ time, playing, level, beat, palette: given }) => {
    const mode = look(); // the look wanted right now
    const palette = mode === "off" ? null : given; // no look = no colours = the aura fades out and costs nothing
    const dt = Math.min(50, Math.max(0, time - last)); // milliseconds since the last frame (capped)
    last = time; // remember
    const ease = 1 - Math.exp(-dt / 450); // colours glide in about half a second
    const goalA = palette?.a ?? WHITE, goalB = palette?.b ?? WHITE; // wanted colours
    for (let i = 0; i < 3; i++) { colA[i] += (goalA[i] - colA[i]) * ease; colB[i] += (goalB[i] - colB[i]) * ease; } // glide each channel
    show += ((palette ? 1 : 0) - show) * ease; // fade in or out
    if (show < 0.01) { // nothing to show: clear once, then do no work
      if (!wiped) { ctx.clearRect(0, 0, canvas.width, canvas.height); wiped = true; }
      return;
    }
    const w = canvas.clientWidth, h = canvas.clientHeight; // size on screen
    if (w < 8 || h < 8) return; // not laid out yet (tab hidden)
    const pw = Math.ceil(w / SCALE), ph = Math.ceil(h / SCALE); // the small picture
    const dpr = window.devicePixelRatio || 1; // screen pixels per CSS pixel
    const fw = Math.round(w * dpr), fh = Math.round(h * dpr); // the full-size picture
    if (canvas.width !== fw || canvas.height !== fh) { canvas.width = fw; canvas.height = fh; } // resize only when needed
    if (soft.width !== pw || soft.height !== ph) { soft.width = pw; soft.height = ph; }
    glow += ((playing ? 0.35 + 0.65 * Math.min(1, Math.max(0, level)) : 0.18) - glow) * (1 - Math.exp(-dt / (level > glow ? 120 : 500))); // rise fast, fall slowly
    if (!calm.matches) phase += dt * (playing ? 0.00045 : 0.0001); // slow drift (none when the person wants less motion)

    paint.clearRect(0, 0, pw, ph); // wipe the last frame
    wiped = false;
    // ---- the island's shape, so the aura never shows outside the black and also fills the shoulders and the water edge ----
    const cr = canvas.getBoundingClientRect(); // where the canvas is on screen
    const island = document.getElementById("notch"); // the island box
    if (!island) return; // no island: draw nothing
    const outline = islandShape(); // the island's outline (path coordinates are measured from the shape picture's corner)
    const sr = document.getElementById("notch-shape")?.getBoundingClientRect(); // the shape picture's corner on screen
    if (mask.width !== fw || mask.height !== fh) { mask.width = fw; mask.height = fh; } // same size as the aura
    pen.setTransform(1, 0, 0, 1, 0, 0);
    pen.clearRect(0, 0, fw, fh);
    if (outline && sr) { // the real outline
      pen.setTransform(dpr, 0, 0, dpr, (sr.left - cr.left) * dpr, (sr.top - cr.top) * dpr); // path pixels to screen pixels
      pen.fill(outline);
    } else { // fallback: the island box with its rounded corners
      const nr = island.getBoundingClientRect();
      const cs = getComputedStyle(island);
      const rad = (v: string): number => Math.max(0, parseFloat(v) || 0); // a corner radius
      pen.setTransform(dpr, 0, 0, dpr, 0, 0);
      pen.beginPath();
      pen.roundRect(nr.left - cr.left, nr.top - cr.top, nr.width, nr.height, [rad(cs.borderTopLeftRadius), rad(cs.borderTopRightRadius), rad(cs.borderBottomRightRadius), rad(cs.borderBottomLeftRadius)]);
      pen.fill();
    }
    const swell = glassSwell(); // the water edge, null = flat
    if (swell) { // add the swollen outline (a second fill, so the two shapes simply join)
      pen.setTransform(dpr, 0, 0, dpr, -cr.left * dpr, -cr.top * dpr); // window pixels to screen pixels
      pen.fill(swollenOutline(island, swell));
    }
    const blobs: { x: number; y: number; r: number; c: number[]; k: number }[] = [ // where each blob is: centre (0..1 across / down), radius (share of the width), colour and strength
      { x: 0.22 + 0.12 * Math.sin(phase * 1.3), y: 0.35 + 0.2 * Math.sin(phase * 0.9 + 1), r: 0.34, c: colA, k: 1 }, // main colour, drifts near the player
      { x: 0.7 + 0.14 * Math.sin(phase * 0.8 + 2), y: 0.55 + 0.22 * Math.sin(phase * 1.1 + 4), r: 0.38, c: colB, k: 0.9 }, // partner colour, drifts near the lyrics
      { x: 0.5 + 0.3 * Math.sin(phase * 0.6 + 5), y: 0.8 + 0.1 * Math.sin(phase * 1.4), r: 0.3, c: [(colA[0] + colB[0]) / 2, (colA[1] + colB[1]) / 2, (colA[2] + colB[2]) / 2], k: 0.7 }, // the mix, low along the bottom
    ];
    const theme = LOOKS[document.documentElement.dataset.theme ?? ""] ?? LOOKS.default; // the strength for the theme on screen right now (read once per frame)
    if (mode === "glow") paintGlow(paint, pw, ph, phase, colA, colB, { glow, beat, strength: theme.glow * show }); // the Lyra glow look: other shapes on the same small picture (strength = theme x fade in / out)
    else for (const b of blobs) { // the soft blobs look (the current one)
      const cx = b.x * pw, cy = b.y * ph; // centre in small pixels
      const r = b.r * pw * (1 + 0.18 * beat + 0.12 * glow); // radius: swells with the sound and at a beat
      const alpha = Math.min(theme.cap, (0.1 + 0.22 * glow + 0.18 * beat) * b.k * theme.k) * show; // never too strong: the text must stay readable (less in Glass)
      const g = paint.createRadialGradient(cx, cy, 0, cx, cy, r);
      const rgb = `${Math.round(b.c[0])},${Math.round(b.c[1])},${Math.round(b.c[2])}`;
      g.addColorStop(0, `rgba(${rgb},${alpha})`); g.addColorStop(1, `rgba(${rgb},0)`);
      paint.fillStyle = g;
      paint.fillRect(0, 0, pw, ph);
    }
    ctx.clearRect(0, 0, fw, fh);
    ctx.globalAlpha = keep; // a place with words on top keeps only part of the colour
    ctx.drawImage(soft, 0, 0, pw * SCALE * dpr, ph * SCALE * dpr); // stretch the soft colour to full size
    ctx.globalAlpha = 1; // back to full
    if (quiet > 0) { // fade the middle out, where the words are (the two ends keep their colour)
      const hole = ctx.createLinearGradient(0, 0, fw, 0); // left to right across the whole picture
      hole.addColorStop(0, "rgba(0,0,0,0)"); hole.addColorStop(0.2, `rgba(0,0,0,${quiet * 0.6})`); hole.addColorStop(0.35, `rgba(0,0,0,${quiet})`); hole.addColorStop(0.65, `rgba(0,0,0,${quiet})`); hole.addColorStop(0.8, `rgba(0,0,0,${quiet * 0.6})`); hole.addColorStop(1, "rgba(0,0,0,0)"); // none at the ends, full in the middle
      ctx.globalCompositeOperation = "destination-out"; // erase by this much
      ctx.fillStyle = hole; ctx.fillRect(0, 0, fw, fh); // apply
      ctx.globalCompositeOperation = "source-over"; // back to normal
    }
    ctx.globalCompositeOperation = "destination-in"; // keep only what lies inside the island shape
    ctx.drawImage(mask, 0, 0);
    ctx.globalCompositeOperation = "source-over"; // back to normal
  };
}
