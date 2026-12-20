// engineActions.ts: THE PAGE SIDE OF THE BRIDGE (task 139, step P1). Some engine tools are done by the page, not by Rust (the timer, the to-do list, the calendar ...). When the model asks for one, Rust (enginepage.rs) sends the event "engine-page-tool" with a call number, the tool's name and its arguments. This file finds the action that was registered under that name, runs it, shows its island chip and answers Rust with the command engine_page_result. Each later step of task 139 adds its actions with registerEngineAction; this file never needs to change for that.

// invoke = call a Rust command; listen = hear the events Rust pushes.
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
// The chip on the island and what it is given.
import { showEngineChip, type EngineChip } from "./popups/engineChip";

// What an action gives back: did it work, one short sentence for the model, and (optional) the chip to show on the island.
export type ActionResult = { ok: boolean; text: string; chip?: EngineChip };
// An action: gets the arguments the model chose and does the work (it may take a moment).
export type EngineAction = (args: Record<string, unknown>) => ActionResult | Promise<ActionResult>;

// All registered actions, by the tool's name.
const actions = new Map<string, EngineAction>();

// Add one action. The name must be the same as in the PAGE_DEFS table of enginepage.rs.
export function registerEngineAction(name: string, action: EngineAction): void {
  // Two actions with the same name would fight, so refuse it.
  if (actions.has(name)) throw new Error(`Engine action "${name}" is registered twice`);
  actions.set(name, action);
}

// Run the action for one call and work out the answer (never throws: a crash becomes a failure sentence).
async function run(name: string, args: Record<string, unknown>): Promise<ActionResult> {
  // Find the action.
  const action = actions.get(name);
  if (!action) return { ok: false, text: `The page has no action called ${name}.` };
  try {
    // Do the work.
    const result = await action(args);
    // Give the work its face on the island (only a finished job gets a chip).
    if (result.chip) showEngineChip(result.chip);
    return result;
  } catch (error) {
    // Something broke inside the action: tell the model plainly.
    console.error("engine action failed", name, error);
    return { ok: false, text: `${name} failed: ${error instanceof Error ? error.message : String(error)}` };
  }
}

// Start listening to Rust. main.ts calls this once.
export function initEngineActions(): void {
  listen<{ id: number; name: string; args: Record<string, unknown> }>("engine-page-tool", async (event) => {
    // The call: its number, the tool's name and the arguments.
    const { id, name, args } = event.payload;
    // Do it.
    const result = await run(name, args ?? {});
    // Answer Rust (the call waits for this).
    invoke("engine_page_result", { id, ok: result.ok, text: result.text }).catch(() => {});
  }).catch(() => {
    // No Rust (for example a plain test browser): there is nobody to ask us.
  });
}

// For the console test: runs an action by hand and shows its chip, e.g. notch.engineAction("timer_set", { minutes: 5 }).
export function testEngineAction(name: string, args: Record<string, unknown> = {}): Promise<ActionResult> {
  return run(name, args);
}
