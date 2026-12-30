// tidy.ts: lines the tiles up after a drag or resize: even gaps, shared tops and bottoms, no half-pixel strays.
import { gapBetween, overlaps, usedWidth } from "./layout";
import type { Placement } from "./layout";

// How close (pixels) an edge must be to snap.
const NEAR = 14;

// Tidy the list in place. maxW / maxH = the widget area. If the result would not fit, nothing changes.
export function tidy(list: Placement[], maxW: number, maxH: number): void {
  // Work on copies.
  const next = list.map((p) => ({ ...p })).sort((a, b) => a.x - b.x || a.y - b.y);
  next.forEach((p, i) => {
    // The top and bottom walls pull.
    if (p.y < NEAR) p.y = 0;
    if (maxH - (p.y + p.h) < NEAR) p.h + p.y > maxH - NEAR && p.y > 0 ? (p.y = maxH - p.h) : (p.h = maxH - p.y);
    const earlier = next.slice(0, i);
    // Share a top or a bottom with a tile that is almost level.
    for (const o of earlier) {
      if (Math.abs(o.y - p.y) < NEAR) p.y = o.y;
      if (Math.abs(o.y + o.h - (p.y + p.h)) < NEAR) p.h = o.y + o.h - p.y;
    }
    // The tiles to the left that share some height: keep exactly one gap when close.
    const left = earlier.filter((o) => o.y < p.y + p.h && p.y < o.y + o.h);
    const edge = Math.max(0, ...left.map((o) => o.x + o.w + gapBetween(o, p)));
    if (p.x < edge + NEAR) p.x = edge;
  });
  // Too wide, or something overlaps now: keep what the user had.
  if (usedWidth(next) > maxW || next.some((a, i) => next.slice(i + 1).some((b) => overlaps(a, b)))) return;
  for (const p of list) Object.assign(p, next.find((n) => n.id === p.id));
}
