// The two states the island can be in. "type" only exists for the checker: it makes TypeScript complain if we ever write a third, misspelled value.
export type Mode = "closed" | "open";

// The two ways the island can move between its states: "curve" = the CSS speed curve (Phase 3a), "spring" = our own spring (Phase 3b).
export type Motion = "curve" | "spring";

// The ONE place that remembers what the island is doing right now. Every other file reads it from here.
export const state: { mode: Mode; motion: Motion } = {
  // When the app starts, the island is closed.
  mode: "closed",
  // When the app starts, we use the CSS curve (the one you liked). Press the M key to switch to the spring.
  motion: "curve",
};
