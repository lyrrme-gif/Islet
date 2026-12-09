// The four states the island can be in: "closed" (the normal small pill with the idle row), "open" (the big island), "mini" (the tiny empty pill after some idle minutes), "hidden" (slid away above the screen edge after some idle minutes, when the Idle look setting says hidden). "type" only exists for the checker: it makes TypeScript complain if we ever write a misspelled value.
export type Mode = "closed" | "open" | "mini" | "hidden";

// The two LOOKS the island can have: "attached" (stuck to the top edge, flared shoulders, no gap) and "floating" (a free pill with a gap under the top edge, all corners round). The look is separate from the mode: any mode can be drawn in either look.
export type Look = "attached" | "floating";

// The ONE place that remembers what the island is doing right now. Every other file reads it from here.
export const state: { mode: Mode; look: Look } = {
  // When the app starts, the island is closed.
  mode: "closed",
  // When the app starts, the island is attached (the notch shape the user chose).
  look: "attached",
};
