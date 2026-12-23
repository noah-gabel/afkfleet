// The three styles of motion the prototype compares. All go on the same spring, the user's own, and take
// the same times to go somewhere. They differ in what a change means, not in a number: where a thing
// comes from, what it does on the way, and what stays put. What each does at a moment is in acts.ts,
// grow.ts and useStacks.ts; here are its name, its times and its spring.
//
// A style belongs to a scope, an element with `data-moves`: the app window, or one column of the motion
// lab. The tuning panel sets the spring and scales the times.
import { calmSpring, type Spring, springFor } from "./spring";

export type MovesId = "1" | "2" | "3";

/** `go`: a thing goes somewhere. `room`: others make room. `fade`: something comes in sight or goes. */
export type Kind = "go" | "room" | "fade";

/** The spring everything starts from, as the tuning panel names it. */
export const SPRING = { bounce: 0.35, stiffness: 0.5 };
/** How far a spring swings past the end of its way at most, in pixels: a long way isn't thrown further. */
const PAST = 5;

export interface Style {
  name: string;
  /** What it's about, in one line. */
  about: string;
  /**
   * How long each takes, in milliseconds: until it's first at its end, for what goes on the spring, and
   * until it's at rest, for what fades.
   */
  times: Record<Kind, number>;
}

const GOES = { go: 140, room: 120 };
export const STYLES: Record<MovesId, Style> = {
  "1": {
    name: "Travel",
    about: "Everything comes from somewhere and goes somewhere, and one sees it on its way.",
    times: { ...GOES, fade: 170 },
  },
  "2": {
    name: "Settle",
    about: "Things are set down where they belong: from a little above, with a little depth.",
    times: { ...GOES, fade: 150 },
  },
  "3": {
    name: "Dissolve",
    about:
      "Things change where they are: one fades as the other comes, and almost nothing travels.",
    times: { ...GOES, fade: 240 },
  },
};

export const isMoves = (value: unknown): value is MovesId =>
  typeof value === "string" && Object.hasOwn(STYLES, value);

/** A way for which no swing is small enough: for what's laid out or read at every step. */
export const FOREVER = Number.POSITIVE_INFINITY;

/** How things move where an element stands. */
export interface Manner {
  id: MovesId;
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
  const named = scope?.dataset.moves;
  const id = isMoves(named) ? named : "1";
  const { times } = STYLES[id];
  const pace = numberIn(scope, "--motion-pace", 1);
  const spring = {
    bounce: numberIn(scope, "--motion-bounce", SPRING.bounce),
    stiffness: numberIn(scope, "--motion-pull", SPRING.stiffness),
  };
  return {
    id,
    reduced: element.closest('[data-motion="reduce"]') !== null,
    beat: (ms) => ms * pace,
    spring: (kind, longer = 1, far = 0) => {
      const time = times[kind] * pace * longer;
      return kind === "fade"
        ? calmSpring((time * SPRING.stiffness) / spring.stiffness)
        : springFor(time, spring, far, PAST);
    },
  };
}
