// A spring, worked out and not stepped: where it is and how fast it goes at any time after it was let
// go. So a motion that's turned around in the middle goes on from its place and with its speed, and a
// frame that comes late doesn't change its course.

/** One place on a way: where, and how fast, per millisecond. */
export interface Moment {
  readonly value: number;
  readonly speed: number;
}

export interface Spring {
  /** How hard it pulls: its frequency, per millisecond. */
  readonly pull: number;
  /** 1 comes to rest without swinging past its end; less swings. */
  readonly damping: number;
}

/** The user's spring (docs/design/decisions.md, D2-1). */
export const BOUNCE = 0.35;
export const STIFFNESS = 0.5;

/** `go`: something goes somewhere. `room`: others make room for it. `fade`: it comes in sight or goes. */
export type Kind = "go" | "room" | "fade";

/** How long each takes, in milliseconds: until it's first at its end, or faded. */
export const TIMES: Readonly<Record<Kind, number>> = { go: 140, room: 120, fade: 150 };

/** How far one swings past the end of its way at most, in pixels: a long way isn't thrown further. */
const PAST = 5;
/** One is at rest where it stays this close to its end, as a part of its way. */
export const SETTLED = 0.002;
/**
 * How hard a spring of stiffness 1 pulls: its frequency times its motion's time. With the user's spring
 * something is at its end for the first time after about that time, and at rest after the small swing
 * that follows.
 */
const PULL = 6;

/** Where a spring is after `time`, let go at `off` from its end with `speed`; its end is 0. */
export function springAt(
  time: number,
  off: number,
  speed: number,
  { pull, damping }: Spring,
): Moment {
  const fades = Math.exp(-damping * pull * time);
  if (damping >= 1) {
    const slope = speed + pull * off;
    return { value: (off + slope * time) * fades, speed: (speed - slope * pull * time) * fades };
  }
  const swing = pull * Math.sqrt(1 - damping * damping);
  const [cos, sin] = [Math.cos(swing * time), Math.sin(swing * time)];
  const lean = (speed + damping * pull * off) / swing;
  return {
    value: fades * (off * cos + lean * sin),
    speed: fades * (speed * cos - ((damping * pull * speed + pull * pull * off) / swing) * sin),
  };
}

/** When a spring of `damping` is at rest, as its frequency times the time. */
function settlesAt(damping: number): number {
  let end = 40;
  while (end > 1 && Math.abs(springAt(end - 0.02, 1, 0, { pull: 1, damping }).value) < SETTLED) {
    end -= 0.02;
  }
  return end;
}

/** The user's spring for a motion of `time`, over a way of `far` pixels: a long way swings less. */
export function springFor(time: number, far: number): Spring {
  const pull = (PULL * STIFFNESS) / time;
  const damping = 1 - BOUNCE;
  if (far <= PAST) {
    return { pull, damping };
  }
  // How far past its end a spring of some damping swings is known; this is the damping for `PAST`.
  const past = Math.log(PAST / far);
  return { pull, damping: Math.max(damping, -past / Math.hypot(Math.PI, past)) };
}

const CALM = settlesAt(1);
/** One that never swings, and is at rest after `time`. */
export const calmSpring = (time: number): Spring => ({ pull: CALM / time, damping: 1 });

const SAMPLES = 40;

/**
 * The user's spring as a CSS easing, for the little the stylesheet moves by itself, such as a switch's
 * knob, and how long it takes for a motion of `time`. styles.css holds both; a test compares them.
 */
export function easing(time: number): { css: string; ms: number } {
  const damping = 1 - BOUNCE;
  const end = settlesAt(damping);
  const points = Array.from({ length: SAMPLES + 1 }, (_, at) =>
    at === SAMPLES ? 1 : 1 - springAt((end * at) / SAMPLES, 1, 0, { pull: 1, damping }).value,
  );
  return {
    css: `linear(${points.map((point) => Number(point.toFixed(3))).join(", ")})`,
    ms: Math.round((time * end) / (PULL * STIFFNESS)),
  };
}
