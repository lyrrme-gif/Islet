// The two states the island can be in. "type" only exists for the checker: it makes TypeScript complain if we ever write a third, misspelled value.
export type Mode = "closed" | "open";

// The ONE place that remembers what the island is doing right now. Every other file reads it from here.
export const state: { mode: Mode } = {
  // When the app starts, the island is closed.
  mode: "closed",
};
