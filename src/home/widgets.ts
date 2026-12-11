// widgets.ts: what a HOME WIDGET is. The Home tab (home.ts) shows a grid of widgets; every widget lives in its own file and only says what it is (this type). It is the same idea as a tab, one level down.

// A widget: a name for the code, a name for people, its size on the Home grid, a function that builds its box once, and an optional switch that says "you are on screen now" or "you are not".
export type Widget = {
  // A short name for the code, for example "clock". It must be different for every widget.
  id: string;
  // The name people read (shown in the settings later).
  label: string;
  // How many grid columns the widget covers (the Home grid has 4 columns).
  cols: number;
  // How many grid rows the widget covers (the Home grid has 2 rows).
  rows: number;
  // Builds the box of this widget. It is called once, at start.
  build: () => HTMLElement;
  // Optional. Called with true when the Home tab is on screen (the island is open AND Home is chosen) and with false when it is not. A widget uses it to stop its own work (timers, animations) while nobody sees it.
  setActive?: (on: boolean) => void;
};
