// math.ts (engine tools): QUICK MATH BY VOICE (task 139, P11). One tool, calculate: language models are unreliable at arithmetic, so "what is 18 percent of 240" or "square root of 1764" is worked out here, exactly, by the small calculator in calc.ts. The answer goes to the model (it says it aloud as a subtitle) and shows as a chip. The row is in enginepage.rs.

// Register an action with the bridge.
import { registerEngineAction } from "../engineActions";
// The calculator and the number formatter.
import { calculate, showNumber } from "./calc";
// The view on the island.
import { viewsOn, showSum } from "./views";
// Reading the model's arguments.
import { str } from "./args";

// calculate: work out a sum.
registerEngineAction("calculate", (args) => {
  // The sum as text.
  const sum = str(args, "expression");
  if (!sum) return { ok: false, text: "There was no sum to work out." };
  try {
    // Work it out and show it nicely.
    const answer = showNumber(calculate(sum));
    if (viewsOn()) showSum(sum, answer);
    return { ok: true, text: `${sum} = ${answer}`, chip: viewsOn() ? undefined : { text: `= ${answer}`, icon: "info", tone: "info" as const } };
  } catch (error) {
    // A sum that cannot be read: the sentence tells the model what went wrong.
    return { ok: false, text: error instanceof Error ? error.message : String(error) };
  }
});