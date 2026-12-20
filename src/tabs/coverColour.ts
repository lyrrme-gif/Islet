// coverColour.ts: picks TWO vivid colours from an album cover, for the wave and the time line of the Music tab (musicWave.ts, musicLine.ts).
// The cover is drawn very small on a canvas; every pixel votes for its colour family (hue), a bright and saturated pixel counts the most. The winning family is colour "a". Colour "b" is the strongest family whose hue is clearly different from "a"; when the cover has only one colour family, "b" is a lighter neighbour of "a" (a slightly shifted hue), so the two always make a nice pair. Both are lifted to a light, strong colour so they still show well on the black island. A grey, black or white cover gives null (the wave stays white).
// The cover is measured in two rounds: first the vivid colour families (pick), then, for a muted cover, the cover's overall tone (pickSoft). A cover that is truly grey, black or white (or cannot be read) gets the fixed FALLBACK pair, so EVERY song has a palette and the effects never stay white.

export type Rgb = [number, number, number]; // red, green, blue, each 0..255
export interface Palette { a: Rgb; b: Rgb } // the main colour and its partner

export const FALLBACK: Palette = { a: [150, 190, 255], b: [205, 170, 255] }; // a cool ice-blue and violet, for covers without any colour of their own

const SIZE = 32; // the cover is shrunk to 32 x 32 pixels: enough to see the colours, and cheap
const BINS = 12; // the colour wheel is cut into 12 families of 30 degrees
const MIN_VOTE = 0.035; // the winning family must hold at least this share of all pixels (as vivid weight), else the cover has no real colour (grey, black or white)
const FAR = 3; // "clearly different hue" = at least 3 families away on the wheel (90 degrees)
const SECOND_SHARE = 0.25; // the partner family needs at least this share of the winner's weight, else it is too rare to matter

const cache = new Map<string, Palette | null>(); // covers already measured (the same song comes back often)

// Red, green, blue (0..255) to hue (0..360), saturation and lightness (0..1).
function toHsl(r: number, g: number, b: number): [number, number, number] {
  const R = r / 255, G = g / 255, B = b / 255; // 0..1
  const max = Math.max(R, G, B), min = Math.min(R, G, B); // strongest and weakest channel
  const l = (max + min) / 2; // lightness
  const d = max - min; // how far apart the channels are (0 = grey)
  if (d === 0) return [0, 0, l]; // grey: no hue
  const s = d / (1 - Math.abs(2 * l - 1)); // saturation
  const h = max === R ? ((G - B) / d) % 6 : max === G ? (B - R) / d + 2 : (R - G) / d + 4; // hue in sixths of the wheel
  return [((h * 60) + 360) % 360, s, l];
}

// Hue (0..360), saturation and lightness (0..1) back to red, green, blue (0..255).
function fromHsl(h: number, s: number, l: number): Rgb {
  const hh = ((h % 360) + 360) % 360; // keep the hue on the wheel
  const c = (1 - Math.abs(2 * l - 1)) * s; // the colourful part
  const x = c * (1 - Math.abs(((hh / 60) % 2) - 1)); // the second strongest channel
  const m = l - c / 2; // what is added to all three
  const [r, g, b] = hh < 60 ? [c, x, 0] : hh < 120 ? [x, c, 0] : hh < 180 ? [0, c, x] : hh < 240 ? [0, x, c] : hh < 300 ? [x, 0, c] : [c, 0, x]; // which sixth of the wheel
  return [Math.round((r + m) * 255), Math.round((g + m) * 255), Math.round((b + m) * 255)];
}

// Makes a raw average colour strong and light, so it shows on black.
function lift(r: number, g: number, b: number, hueShift = 0, lightBonus = 0): Rgb {
  const [h, s, l] = toHsl(r, g, b);
  return fromHsl(h + hueShift, Math.min(1, Math.max(s, 0.55)), Math.min(0.82, Math.max(l, 0.6) + lightBonus)); // strong and light
}

// Distance of two colour families on the wheel (0..6).
function wheelGap(i: number, j: number): number {
  const d = Math.abs(i - j) % BINS; // steps apart
  return Math.min(d, BINS - d); // the short way round
}

// Looks at the pixels and gives the two colours, or null when the cover has no real colour.
function pick(data: Uint8ClampedArray): Palette | null {
  const weight = new Float64Array(BINS); // total vote of every colour family
  const sum = new Float64Array(BINS * 3); // the votes' red, green, blue added up per family (weighted)
  for (let i = 0; i < data.length; i += 4) { // every pixel
    if (data[i + 3] < 200) continue; // see-through pixel: no vote
    const [h, s, l] = toHsl(data[i], data[i + 1], data[i + 2]); // its colour
    if (l < 0.12 || l > 0.92) continue; // nearly black or white: no vote
    const w = s * s * (1 - Math.abs(2 * l - 1) * 0.6); // vivid pixels count most; the very dark and the very light a bit less
    const bin = Math.min(BINS - 1, Math.floor(h / (360 / BINS))); // its family
    weight[bin] += w; // vote
    sum[bin * 3] += data[i] * w; sum[bin * 3 + 1] += data[i + 1] * w; sum[bin * 3 + 2] += data[i + 2] * w; // remember its colour, weighted
  }
  let best = 0; // the winning family
  for (let k = 1; k < BINS; k++) if (weight[k] > weight[best]) best = k;
  if (weight[best] / (SIZE * SIZE) < MIN_VOTE) return null; // almost no colour at all
  const avg = (k: number): Rgb => [sum[k * 3] / weight[k], sum[k * 3 + 1] / weight[k], sum[k * 3 + 2] / weight[k]]; // a family's average colour
  const [r, g, b] = avg(best); // the winner
  let second = -1; // the partner family: the strongest one that is clearly another hue
  for (let k = 0; k < BINS; k++) if (wheelGap(k, best) >= FAR && weight[k] >= weight[best] * SECOND_SHARE && (second < 0 || weight[k] > weight[second])) second = k;
  const a = lift(r, g, b); // main colour
  if (second >= 0) { const [r2, g2, b2] = avg(second); return { a, b: lift(r2, g2, b2) }; } // a real second colour from the cover
  return { a, b: lift(r, g, b, 38, 0.08) }; // only one colour family: the partner is a lighter neighbour on the wheel
}

// Second round for a muted cover (brownish photo, faded colours): the average tone of the cover, lifted, with the cover's own hue. A cover with no tone at all (grey, black and white) gives the fixed FALLBACK.
function pickSoft(data: Uint8ClampedArray): Palette {
  let r = 0, g = 0, b = 0, total = 0; // the votes' colours added up, and the sum of the votes
  for (let i = 0; i < data.length; i += 4) { // every pixel
    if (data[i + 3] < 200) continue; // see-through pixel: no vote
    const [, s, l] = toHsl(data[i], data[i + 1], data[i + 2]); // its saturation and lightness
    if (l < 0.12 || l > 0.92) continue; // nearly black or white: no vote
    const w = 0.05 + s; // a little colour counts more than none
    r += data[i] * w; g += data[i + 1] * w; b += data[i + 2] * w; total += w; // vote
  }
  if (total > 0) {
    const R = r / total, G = g / total, B = b / total; // the average tone
    if (toHsl(R, G, B)[1] >= 0.1) return { a: lift(R, G, B), b: lift(R, G, B, 38, 0.08) }; // a real tone: use its hue and a lighter neighbour
  }
  return FALLBACK; // no tone at all
}

// The two wave colours for a cover (a picture address or a data: address). It ALWAYS gives a palette: the cover's own colours, its soft tone, or the FALLBACK pair (no cover, a picture that cannot be read, a grey cover). The answer comes asynchronously because the picture has to load first.
export function coverPalette(src: string): Promise<Palette> {
  if (!src) return Promise.resolve(FALLBACK); // no cover
  if (cache.has(src)) return Promise.resolve(cache.get(src) ?? FALLBACK); // measured before
  return new Promise((resolve) => {
    const img = new Image(); // a throw-away picture
    img.onload = () => { // loaded: measure it
      try {
        const canvas = document.createElement("canvas"); // a throw-away canvas
        canvas.width = SIZE; canvas.height = SIZE;
        const ctx = canvas.getContext("2d", { willReadFrequently: true })!; // the pen
        ctx.drawImage(img, 0, 0, SIZE, SIZE); // draw the cover small
        const pixels = ctx.getImageData(0, 0, SIZE, SIZE).data; // the pixels
        const palette = pick(pixels) ?? pickSoft(pixels); // vote; a muted cover gets its soft tone, a grey one the fallback
        if (cache.size > 40) cache.clear(); // keep the memory small
        cache.set(src, palette); // remember
        resolve(palette);
      } catch { resolve(FALLBACK); } // a picture the page may not read: the fallback colours
    };
    img.onerror = () => resolve(FALLBACK); // could not load: the fallback colours
    img.src = src; // start loading
  });
}
