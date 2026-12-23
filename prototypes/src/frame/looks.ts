// The three looks D2 chose between, as their numbers: what the tuning panel starts from. The user took
// look 2 with these values (D2-1); the other two stay here to compare. The rest of a look, its colours
// and what a card or a sheet is made of, is in tokens.css under "The looks", chosen by `data-look` on
// the app window.

import type { Values } from "./choices";
import type { Tuning } from "./tuning";

export type LookId = "1" | "2" | "3";

export const LOOK_NAMES: Values<LookId> = [
  { value: "1", label: "1 · Graphite" },
  { value: "2", label: "2 · Soft depth" },
  { value: "3", label: "3 · Quiet" },
];

/** Whether the person asked their PC for less motion, as it's set now. */
export const PC_REDUCES = window.matchMedia("(prefers-reduced-motion: reduce)");

/**
 * What every look starts from: the values the user tuned by hand and handed back. The looks don't differ
 * in these; they differ in their surfaces, their depth, their type and their room.
 */
const SHARED = {
  speed: 1,
  bounce: 0.35,
  stiffness: 0.5,
  spacing: 1,
  radius: 8,
  hue: 262,
  tint: "cool",
} as const;

/** Every look as it's designed. */
const DESIGNED: Record<LookId, Omit<Tuning, "reduceMotion">> = {
  "1": { ...SHARED, type: 1, shadow: 0, blur: 0, state: 1 },
  "2": { ...SHARED, type: 1.07, shadow: 1, blur: 5, state: 1 },
  "3": { ...SHARED, type: 1.07, shadow: 1, blur: 0, state: 1 },
};

/** The blur behind a sheet once it's switched on, whatever the look (D2-2). */
export const BLUR = 5;

/** What the panel starts from. Whoever asks their PC for less motion gets none. */
export const designedOf = (look: LookId): Tuning => ({
  ...DESIGNED[look],
  reduceMotion: PC_REDUCES.matches,
});
