// The three looks D2 chooses between, as their numbers: what the tuning panel starts from and Reset puts
// back. The rest of a look, its colours and what a card or a sheet is made of, is in tokens.css under
// "The looks", chosen by `data-look` on the app window.

import type { Values } from "./choices";
import type { Tuning } from "./tuning";

export type LookId = "1" | "2" | "3";

export const LOOK_NAMES: Values<LookId> = [
  { value: "1", label: "1 · Graphite" },
  { value: "2", label: "2 · Soft depth" },
  { value: "3", label: "3 · Quiet" },
];

/** Whether the person asked their PC for less motion. */
const PC_REDUCES = window.matchMedia("(prefers-reduced-motion: reduce)").matches;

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

/** Every look as it's designed. Whoever asks their PC for less motion starts without any. */
const DESIGNED: Record<LookId, Tuning> = {
  "1": { ...SHARED, type: 1, shadow: 0, blur: 0, state: 1, reduceMotion: PC_REDUCES },
  "2": { ...SHARED, type: 1.07, shadow: 1, blur: 5, state: 1, reduceMotion: PC_REDUCES },
  "3": { ...SHARED, type: 1.07, shadow: 1, blur: 0, state: 1, reduceMotion: PC_REDUCES },
};

/** What the panel starts from and Reset puts back. */
export const designedOf = (look: LookId): Tuning => DESIGNED[look];
