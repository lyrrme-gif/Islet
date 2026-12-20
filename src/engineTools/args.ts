// args.ts: small helpers every engine tool of the page uses to read the arguments the model sent (task 139). The model's arguments are loose JSON, so each helper checks the type and gives back a safe value.

// A number argument (undefined when it is missing, not a number or not finite).
export function num(args: Record<string, unknown>, key: string): number | undefined {
  // A real number, or a number written as text ("10").
  const value = args[key];
  const n = typeof value === "number" ? value : typeof value === "string" && value.trim() !== "" ? Number(value) : NaN;
  return Number.isFinite(n) ? n : undefined;
}

// A text argument, trimmed (empty text when it is missing).
export function str(args: Record<string, unknown>, key: string): string {
  const value = args[key];
  return typeof value === "string" ? value.trim() : "";
}

// Turn a length in milliseconds into short words: "45 s", "10 min", "1 h 30 min".
export function lengthWords(ms: number): string {
  // Whole seconds.
  const total = Math.max(0, Math.round(ms / 1000));
  const h = Math.floor(total / 3600);
  const m = Math.floor((total % 3600) / 60);
  const s = total % 60;
  // Under a minute: seconds only.
  if (h === 0 && m === 0) return `${s} s`;
  // Build the parts that are not zero (seconds only show when there are no hours).
  const parts: string[] = [];
  if (h > 0) parts.push(`${h} h`);
  if (m > 0) parts.push(`${m} min`);
  if (s > 0 && h === 0) parts.push(`${s} s`);
  return parts.join(" ");
}

// Read a local date and time the model wrote: "2026-12-21 07:30" (or with a T), or only "07:30" (= the next time the clock shows that). Gives the moment in milliseconds, or undefined when the text does not fit.
export function parseWhen(text: string, now: number = Date.now()): number | undefined {
  // Date part (optional), then hours and minutes.
  const m = /^(?:(\d{4})-(\d{1,2})-(\d{1,2})[ T])?(\d{1,2}):(\d{2})$/.exec(text.trim());
  if (!m) return undefined;
  const hour = Number(m[4]);
  const minute = Number(m[5]);
  // A clock that does not exist.
  if (hour > 23 || minute > 59) return undefined;
  // With a date: exactly that moment.
  if (m[1]) {
    const at = new Date(Number(m[1]), Number(m[2]) - 1, Number(m[3]), hour, minute, 0, 0).getTime();
    return Number.isFinite(at) ? at : undefined;
  }
  // Without a date: today at that time, or tomorrow when it has already passed.
  const today = new Date(now);
  today.setHours(hour, minute, 0, 0);
  return today.getTime() > now ? today.getTime() : today.getTime() + 86_400_000;
}

// Read a local day the model wrote: "2026-12-25" gives midnight of that day (milliseconds), anything else gives undefined.
export function parseDay(text: string): number | undefined {
  const m = /^(\d{4})-(\d{1,2})-(\d{1,2})$/.exec(text.trim());
  if (!m) return undefined;
  const at = new Date(Number(m[1]), Number(m[2]) - 1, Number(m[3]), 0, 0, 0, 0).getTime();
  return Number.isFinite(at) ? at : undefined;
}