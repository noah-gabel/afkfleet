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

/**
 * How hard a spring of stiffness 1 pulls over a motion's time: its frequency times that time. With the
 * user's own spring, bounce 0.35 and stiffness 0.5, something is at its end for the first time after just
 * about that time, and at rest after the small swing that follows.
 */
export const PULL = 6;

/** The spring for a motion of `time`, over a way of `far` pixels, that swings at most `most` past it. */
export function springFor(
  time: number,
  { bounce, stiffness }: { bounce: number; stiffness: number },
  far: number,
  most: number,
): Spring {
  const pull = (PULL * stiffness) / Math.max(1, time);
  const damping = 1 - bounce;
  if (damping >= 1 || far <= most) {
    return { pull, damping };
  }
  if (!Number.isFinite(far)) {
    return { pull, damping: 1 };
  }
  // How far past its end a spring of some damping swings is known; this is the damping for `most`.
  const past = Math.log(most / far);
  return { pull, damping: Math.max(damping, -past / Math.hypot(Math.PI, past)) };
}

/** One that never swings, and is at rest after `time`. */
export const calmSpring = (time: number): Spring => ({
  pull: settlesAt(1) / Math.max(1, time),
  damping: 1,
});
