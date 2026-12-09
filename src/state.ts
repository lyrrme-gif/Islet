// The three states the island can be in: "closed" (the normal small pill with the idle row), "open" (the big island), "mini" (the tiny empty pill after some idle minutes). "type" only exists for the checker: it makes TypeScript complain if we ever write a misspelled value.
export type Mode = "closed" | "open" | "mini";

// The ONE place that remembers what the island is doing right now. Every other file reads it from here.
export const state: { mode: Mode } = {
  // When the app starts, the island is closed.
  mode: "closed",
};
