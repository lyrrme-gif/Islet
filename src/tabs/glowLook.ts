// glowLook.ts: the "LYRA GLOW" look (task 123). It is the look the user had in Lyra: a black card with big soft glows in the cover colours that drift slowly and swell with the sound.
// The old code (Lyra's musicWave.ts, git commit 26fbf44) is rewritten here: nothing is created again on every frame, the strength follows the theme, and the glow also reacts to the loudness and to a beat.
// This file only PAINTS onto the small canvas it is given. The cut to the island's shape and the stretching to full size are done by musicAura.ts (the Music tab and the music pill both use it).

type Rgb = number[]; // [red, green, blue], each 0..255

// The "lighter" blend ADDS glows that overlap, so a light colour would burn out to pure white and the text on it could not be read. Every colour is pulled down to at most this brightness first.
const TONE_CAP = 150; // the brightest a body glow colour may be (luminance, 0..255)
const CORE_CAP = 175; // the lighter core in the middle may be a bit brighter
const GREY_BELOW = 0.2; // a colour with less colour than this (0..1) counts as grey (a black-and-white cover)

// How bright a colour looks to the eye, 0..255 (green counts most, blue least).
function luminance(c: Rgb): number {
  return 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2]; // the usual weights
}

// How much colour a colour has: 0 = grey, 1 = fully vivid.
function saturation(c: Rgb): number {
  const high = Math.max(c[0], c[1], c[2]); // the strongest channel
  if (high === 0) return 0; // black has no colour
  return (high - Math.min(c[0], c[1], c[2])) / high; // the gap between strongest and weakest channel
}

// Pull a colour down to at most "cap" brightness, then scale it by "mul" (a colour that is already dark is only scaled).
function tone(c: Rgb, cap: number, mul: number): Rgb {
  const lum = luminance(c); // its brightness now
  const k = (lum > cap ? cap / lum : 1) * mul; // how much to scale all three channels (keeps the hue)
  return [c[0] * k, c[1] * k, c[2] * k]; // the new colour
}

// One soft glow: a circle of light that fades to nothing, stretched into an ellipse (rx wide, ry high), centred at x, y, in colour c with strength a.
function drawGlow(paint: CanvasRenderingContext2D, x: number, y: number, rx: number, ry: number, c: Rgb, a: number): void {
  if (ry < 0.5 || a <= 0.001) return; // too small or too faint to see: skip it
  const alpha = Math.min(0.95, a); // never fully solid
  const rgb = `${Math.round(c[0])},${Math.round(c[1])},${Math.round(c[2])}`; // the colour as text for the gradient
  paint.save(); // remember the pen's state
  paint.translate(x, y); // the glow's middle becomes the pen's origin
  paint.scale(rx / ry, 1); // stretch sideways: circle -> ellipse
  const g = paint.createRadialGradient(0, 0, 0, 0, 0, ry); // from the middle (full) to the edge (nothing)
  g.addColorStop(0, `rgba(${rgb},${alpha})`); // the bright middle
  g.addColorStop(0.4, `rgba(${rgb},${alpha * 0.62})`); // still strong
  g.addColorStop(0.75, `rgba(${rgb},${alpha * 0.2})`); // fading
  g.addColorStop(1, `rgba(${rgb},0)`); // gone at the edge, so there is never a hard border
  paint.fillStyle = g; // paint with it
  paint.fillRect(-ry, -ry, ry * 2, ry * 2); // a square that covers the whole circle (the scale makes it an ellipse)
  paint.restore(); // give the pen back as it was
}

// What the caller says about the music right now.
export interface GlowOptions {
  glow: number; // how bright the sound makes it, 0..1 (eased by the caller)
  beat: number; // 1 right at a beat, fading to 0
  strength: number; // overall strength: the theme's strength times the fade in / out (0 = invisible)
}

// Paint one frame of the glow onto "paint" (a small canvas of w x h pixels that was cleared before).
// phase = how far the drift has gone, in radians: every move below is a whole number of cycles per 2*PI, so the loop closes without a jump.
export function paintGlow(paint: CanvasRenderingContext2D, w: number, h: number, phase: number, colA: Rgb, colB: Rgb, o: GlowOptions): void {
  const grey = saturation(colA) < GREY_BELOW; // a black-and-white cover gets a calmer, dimmer glow (no burnt-out white)
  const body = (grey ? 0.65 : 0.82) * o.strength; // the base strength of every glow
  const mul = grey ? 0.5 : 0.78; // how much the colours are dimmed before painting
  const c0 = tone(colA, TONE_CAP, mul); // the main colour, tamed
  const c1 = tone(colB, TONE_CAP, mul); // the partner colour, tamed
  const core: Rgb = grey ? c0 : tone([c0[0] + (255 - c0[0]) * 0.18, c0[1] + (255 - c0[1]) * 0.18, c0[2] + (255 - c0[2]) * 0.18], CORE_CAP, 1); // the lit-up middle: the main colour a little lighter
  const breath = 1 + 0.1 * o.glow + 0.14 * o.beat; // the glows swell with the sound and a bit more at a beat
  const lift = 0.9 + 0.2 * o.glow + 0.25 * o.beat; // and get a little brighter
  const s1 = Math.sin(phase), c1s = Math.cos(phase); // one cycle per loop
  const s2 = Math.sin(2 * phase + 1.3), c2 = Math.cos(2 * phase + 0.6); // two cycles per loop (faster, other starting point)
  const sm = Math.sin(-phase + 2.1); // one cycle the other way round

  paint.globalCompositeOperation = "lighter"; // overlapping glows add up their light
  // The big body: a diagonal chain of three overlapping glows (upper left of the middle -> lower right).
  drawGlow(paint, w * (0.32 + 0.1 * s1), h * (0.22 + 0.14 * c1s), w * (0.3 + 0.03 * s2) * breath, h * (0.62 + 0.06 * c2) * breath, c0, 0.78 * body * lift);
  drawGlow(paint, w * (0.46 + 0.09 * c1s), h * (0.46 + 0.16 * s1), w * (0.34 + 0.03 * c2) * breath, h * (0.7 + 0.06 * s2) * breath, c0, 0.9 * body * lift);
  drawGlow(paint, w * (0.6 + 0.08 * s2), h * (0.7 + 0.14 * sm), w * (0.26 + 0.03 * s1) * breath, h * (0.52 + 0.05 * c1s) * breath, c0, 0.62 * body * lift);
  // The brighter core, like the lit-up area round the sung line.
  drawGlow(paint, w * (0.44 + 0.12 * sm), h * (0.44 + 0.18 * c2), w * (0.2 + 0.02 * s1) * breath, h * (0.42 + 0.04 * c2) * breath, core, 0.55 * body * lift);
  // A small accent in the partner colour, low on the right.
  drawGlow(paint, w * (0.66 + 0.08 * c1s), h * (0.88 + 0.08 * s2), w * 0.18 * breath, h * 0.34 * breath, c1, 0.34 * body * lift);
  paint.globalCompositeOperation = "source-over"; // back to normal painting
}
