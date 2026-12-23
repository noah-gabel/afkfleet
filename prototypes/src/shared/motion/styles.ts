// The three styles of motion the prototype compares. They differ in what a change means, not in a
// number: where a thing comes from, what it does on the way, and what stays put. What each does at a
// moment is in acts.ts, grow.ts and useStacks.ts; here are its name, its times and its spring.
//
// A style belongs to a scope, an element with `data-moves`: the app window, or one column of the motion
// lab. The look says how brisk everything is, and the tuning panel scales it.
import { type Spring, springOf } from "./spring";

export type MovesId = "1" | "2" | "3";

/** `go`: a thing goes somewhere. `room`: others make room. `fade`: something comes in sight or goes. */
export type Kind = "go" | "room" | "fade";

export interface Style {
  name: string;
  /** What it's about, in one line. */
  about: string;
  /** How far its spring swings past its end: 0 doesn't. */
  bounce: number;
  /** How long each takes until it's at rest, in milliseconds, before the look's tempo. */
  times: Record<Kind, number>;
}

export const STYLES: Record<MovesId, Style> = {
  "1": {
    name: "Travel",
    about: "Everything comes from somewhere and goes somewhere: it moves there, and never swings.",
    bounce: 0,
    times: { go: 330, room: 290, fade: 170 },
  },
  "2": {
    name: "Settle",
    about: "Things are set down: a little depth, a hint of give, then rest.",
    bounce: 0.28,
    times: { go: 310, room: 300, fade: 150 },
  },
  "3": {
    name: "Dissolve",
    about:
      "Things change where they are: one fades as the other comes, and almost nothing travels.",
    bounce: 0,
    times: { go: 240, room: 220, fade: 240 },
  },
};

export const isMoves = (value: unknown): value is MovesId =>
  typeof value === "string" && Object.hasOwn(STYLES, value);

/** How things move where an element stands. */
export interface Manner {
  id: MovesId;
  /** Less motion was asked for: nothing travels, it crossfades. */
  reduced: boolean;
  /** The spring for `kind`; what fades never swings. */
  spring: (kind: Kind, longer?: number) => Spring;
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
  const { bounce, times } = STYLES[id];
  const pace = numberIn(scope, "--motion-pace", 1);
  const pull = numberIn(scope, "--motion-pull", 1);
  const damping = 1 - numberIn(scope, "--motion-bounce", bounce);
  return {
    id,
    reduced: element.closest('[data-motion="reduce"]') !== null,
    beat: (ms) => ms * pace,
    spring: (kind, longer = 1) => {
      const time = (times[kind] * pace * longer) / pull;
      return kind === "fade" ? springOf(time, 1) : springOf(time, 1 - bounce, damping);
    },
  };
}
