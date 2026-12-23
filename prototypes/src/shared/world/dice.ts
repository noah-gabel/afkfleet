// The fake world's chance. Its state is a number the world keeps, so a reducer stays pure and every
// start goes the same way: a screenshot today looks like one tomorrow.

export interface Dice {
  /** From 0 up to, but not, 1. */
  roll: () => number;
  /** From `low` up to `high`. */
  between: (low: number, high: number) => number;
  /** Whether something happens in `seconds` that comes round about every `mean` seconds. */
  within: (seconds: number, mean: number) => boolean;
  /** One of `all`; undefined out of nothing. */
  pick: <T>(all: readonly T[]) => T | undefined;
  /** What the world keeps for the next time. */
  state: () => number;
}

/** The dice as they lay at `start` (mulberry32). */
export function diceAt(start: number): Dice {
  let state = start;
  const roll = () => {
    state = (state + 0x6d2b79f5) | 0;
    let mixed = Math.imul(state ^ (state >>> 15), 1 | state);
    mixed = (mixed + Math.imul(mixed ^ (mixed >>> 7), 61 | mixed)) ^ mixed;
    return ((mixed ^ (mixed >>> 14)) >>> 0) / 4294967296;
  };
  return {
    roll,
    between: (low, high) => low + roll() * (high - low),
    within: (seconds, mean) => roll() < seconds / mean,
    pick: (all) => all[Math.floor(roll() * all.length)],
    state: () => state,
  };
}
