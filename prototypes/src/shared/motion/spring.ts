// A spring, worked out and not stepped: where it is and how fast it goes at any time after it was let go
// or pushed. So a motion that's turned around in the middle goes on from its place and its speed, and a
// frame that comes late doesn't change its course.

/** One place on a way: how far from the end, and how fast, per millisecond. */
export interface Moment {
  value: number;
  speed: number;
}

export interface Spring {
  /** How hard it pulls: its frequency, per millisecond. */
  pull: number;
  /** 1 comes to rest without swinging past its end; less swings. */
  damping: number;
}

/** Where a spring is after `time`, let go at `off` from its end with `speed`. */
export function springAt(
  time: number,
  off: number,
  speed: number,
  { pull, damping }: Spring,
): Moment {
  const fades = Math.exp(-Math.min(1, damping) * pull * time);
  if (damping >= 1) {
    const slope = speed + pull * off;
    return {
      value: (off + slope * time) * fades,
      speed: (speed - slope * pull * time) * fades,
    };
  }
  const swing = pull * Math.sqrt(1 - damping * damping);
  const [cos, sin] = [Math.cos(swing * time), Math.sin(swing * time)];
  const lean = (speed + damping * pull * off) / swing;
  return {
    value: fades * (off * cos + lean * sin),
    speed: fades * (speed * cos - ((damping * pull * speed + pull * pull * off) / swing) * sin),
  };
}

/** A spring is at rest where it stays this close to its end, as a part of its way. */
export const SETTLED = 0.002;
const known = new Map<number, number>();

/** When a spring of `damping` is at rest, in its frequency times the time. */
export function settlesAt(damping: number): number {
  const before = known.get(damping);
  if (before !== undefined) {
    return before;
  }
  let end = 40;
  while (end > 1 && Math.abs(springAt(end - 0.02, 1, 0, { pull: 1, damping }).value) < SETTLED) {
    end -= 0.02;
  }
  known.set(damping, end);
  return end;
}

/** The spring that is at rest after `time`, if it has the `damping` it's designed with. */
export function springOf(time: number, designed: number, damping = designed): Spring {
  return { pull: settlesAt(designed) / Math.max(1, time), damping };
}
