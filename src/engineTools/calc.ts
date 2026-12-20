// calc.ts (engine tools): A SMALL, SAFE CALCULATOR (task 139, P11). It reads a sum written as text ("12.5% of 80", "sqrt(144) + 3^2", "(4 + 6) * 2.5") and gives back the number. It never uses eval (that could run anything the model typed): it reads the text itself, piece by piece. It has no imports, so it can be tested alone.

// Turn the text into a list of pieces: numbers, words (functions / constants) and signs.
function tokens(text: string): string[] {
  // Lower case, the unicode signs the model likes turned into plain ones, and a comma that is a thousands sign removed.
  const clean = text.toLowerCase().replace(/×/g, "*").replace(/÷/g, "/").replace(/−/g, "-").replace(/(\d),(?=\d{3}\b)/g, "$1");
  // Numbers (with a dot), words, and the signs.
  const found = clean.match(/\d+\.?\d*|\.\d+|[a-z]+|[-+*/^%(),]/g);
  // Anything left over that is not a space is not understood.
  if (!found || found.join("").length !== clean.replace(/\s+/g, "").length) throw new Error("I could not read that sum.");
  return found;
}

// The functions the calculator knows (one number in, one number out).
const FUNCS: Record<string, (x: number) => number> = {
  sqrt: Math.sqrt, abs: Math.abs, round: Math.round, floor: Math.floor, ceil: Math.ceil,
  sin: (x) => Math.sin((x * Math.PI) / 180), cos: (x) => Math.cos((x * Math.PI) / 180), tan: (x) => Math.tan((x * Math.PI) / 180),
  log: Math.log10, ln: Math.log, exp: Math.exp,
};
// The constants.
const CONSTS: Record<string, number> = { pi: Math.PI, e: Math.E };

// Work out a sum. Throws an Error with a plain sentence when it cannot.
export function calculate(text: string): number {
  // The pieces and where we are in them.
  const t = tokens(text);
  let i = 0;
  // Look at the next piece without taking it.
  const peek = () => t[i];

  // expression = terms joined by + or -.
  function expression(): number {
    let value = term();
    while (peek() === "+" || peek() === "-") value = t[i++] === "+" ? value + term() : value - term();
    return value;
  }
  // term = powers joined by *, / or "of" (12% of 80 = 0.12 * 80, "of" is the word for times).
  function term(): number {
    let value = power();
    while (peek() === "*" || peek() === "/" || peek() === "of" || peek() === "x") {
      const op = t[i++];
      const right = power();
      if (op === "/") {
        if (right === 0) throw new Error("You cannot divide by zero.");
        value /= right;
      } else value *= right;
    }
    return value;
  }
  // power = a number raised to another (right to left: 2^3^2 = 2^9).
  function power(): number {
    const base = unary();
    if (peek() === "^") {
      i++;
      return Math.pow(base, power());
    }
    return base;
  }
  // unary = an optional minus or plus in front.
  function unary(): number {
    if (peek() === "-") { i++; return -unary(); }
    if (peek() === "+") { i++; return unary(); }
    return postfix();
  }
  // postfix = an atom followed by any number of % (percent = divide by 100).
  function postfix(): number {
    let value = atom();
    while (peek() === "%") { i++; value /= 100; }
    return value;
  }
  // atom = a number, a constant, a function call or a bracket.
  function atom(): number {
    const piece = t[i++];
    if (piece === undefined) throw new Error("The sum ends too early.");
    // A number.
    if (/^[\d.]/.test(piece)) return Number(piece);
    // A bracket.
    if (piece === "(") {
      const inside = expression();
      if (t[i++] !== ")") throw new Error("A bracket is not closed.");
      return inside;
    }
    // A constant (pi, e).
    if (piece in CONSTS) return CONSTS[piece];
    // A function: name ( number ).
    if (piece in FUNCS) {
      if (t[i++] !== "(") throw new Error(`${piece} needs a bracket after it.`);
      const inside = expression();
      if (t[i++] !== ")") throw new Error("A bracket is not closed.");
      return FUNCS[piece](inside);
    }
    throw new Error(`I do not know "${piece}".`);
  }

  // Read the whole sum; anything left over means a mistake.
  const result = expression();
  if (i < t.length) throw new Error("I could not read that sum.");
  if (!Number.isFinite(result)) throw new Error("That sum has no answer.");
  return result;
}

// Show a number nicely: at most 10 significant digits (no 0.30000000000000004), thousands spaced by commas.
export function showNumber(n: number): string {
  // Round away the floating point dust.
  const rounded = Number(n.toPrecision(10));
  // Very big or very small numbers use the short e form.
  if (Math.abs(rounded) >= 1e15 || (rounded !== 0 && Math.abs(rounded) < 1e-9)) return rounded.toExponential(4);
  return rounded.toLocaleString("en-US", { maximumFractionDigits: 10 });
}
