// How everything moves (D2-1, D2-2): a thing is set down where it belongs, from a little above, with a little
// depth, and what it's set down on stays put. All of it goes on the same spring, the user's own. What happens at
// a moment is in acts.ts, grow.ts and useStacks.ts; here are the times and the spring.
//
// The motion belongs to a scope, an element with `data-moves`: the app window. The tuning panel sets the spring
// there and scales the times.
import { calmSpring, type Spring, springFor } from "./spring";

/** `go`: a thing goes somewhere. `room`: others make room. `fade`: something comes in sight or goes. */
export type Kind = "go" | "room" | "fade";

/** The spring everything starts from, as the tuning panel names it. */
export const SPRING = { bounce: 0.35, stiffness: 0.5 };
/** How far a spring swings past the end of its way at most, in pixels: a long way isn't thrown further. */
const PAST = 5;

/**
 * How long each takes, in milliseconds: until it's first at its end, for what goes on the spring, and until it's
 * at rest, for what fades.
 */
export const TIMES: Readonly<Record<Kind, number>> = { go: 140, room: 120, fade: 150 };

/** A way for which no swing is small enough: for what's laid out or read at every step. */
export const FOREVER = Number.POSITIVE_INFINITY;

/** How things move where an element stands. */
export interface Manner {
  /** Less motion was asked for: nothing travels, it crossfades. */
  reduced: boolean;
  /**
   * The spring for `kind`, over a way of `far` pixels, if that's known; what fades never swings, and
   * neither does what goes `FOREVER` far.
   */
  spring: (kind: Kind, longer?: number, far?: number) => Spring;
  /** `ms` as designed, in the time that holds here: a wait before a part follows. */
  beat: (ms: number) => number;
}

const numberIn = (scope: HTMLElement | null, name: string, otherwise: number) => {
  const value = Number.parseFloat(scope?.style.getPropertyValue(name) ?? "");
  return Number.isFinite(value) ? value : otherwise;
};

/** How `element` moves now. It reads what's set on its scope and asks the browser for no styles. */
export function mannerOf(element: Element): Manner {
  const scope = element.closest<HTMLElement>("[data-moves]");
  const pace = numberIn(scope, "--motion-pace", 1);
  const spring = {
    bounce: numberIn(scope, "--motion-bounce", SPRING.bounce),
    stiffness: numberIn(scope, "--motion-pull", SPRING.stiffness),
  };
  return {
    reduced: element.closest('[data-motion="reduce"]') !== null,
    beat: (ms) => ms * pace,
    spring: (kind, longer = 1, far = 0) => {
      const time = TIMES[kind] * pace * longer;
      return kind === "fade"
        ? calmSpring((time * SPRING.stiffness) / spring.stiffness)
        : springFor(time, spring, far, PAST);
    },
  };
}
