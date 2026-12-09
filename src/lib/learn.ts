/** Remembers how long things really take on this PC, so estimates get better after each run. */
const KEY = 'nexora.durations';

function read(): Record<string, number> {
  try {
    return JSON.parse(localStorage.getItem(KEY) ?? '{}') as Record<string, number>;
  } catch {
    return {};
  }
}

export function learned(key: string): number | undefined {
  const v = read()[key];
  return typeof v === 'number' && v > 0 ? v : undefined;
}

/** Blends the new duration (seconds) with what was known: recent runs count most. */
export function learn(key: string, seconds: number) {
  if (!(seconds > 0) || seconds > 6 * 3600) return;
  try {
    const all = read();
    const prev = all[key];
    all[key] = Math.round(prev ? prev * 0.4 + seconds * 0.6 : seconds);
    localStorage.setItem(KEY, JSON.stringify(all));
  } catch {
    /* storage unavailable: estimates fall back to the built-in guesses */
  }
}
