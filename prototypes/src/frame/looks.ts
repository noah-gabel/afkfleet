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

/** Every look as it's designed. Whoever asks their PC for less motion starts without any. */
export const DESIGNED: Record<LookId, Tuning> = {
  "1": {
    speed: 1,
    bounce: 0,
    stiffness: 1,
    spacing: 1,
    type: 1,
    round: 1,
    shadow: 0,
    blur: 0,
    state: 1,
    hue: 249,
    tint: "cool",
    reduceMotion: PC_REDUCES,
  },
  "2": {
    speed: 1,
    bounce: 0.15,
    stiffness: 1,
    spacing: 1.2,
    type: 1.07,
    round: 1,
    shadow: 1,
    blur: 5,
    state: 1,
    hue: 268,
    tint: "warm",
    reduceMotion: PC_REDUCES,
  },
  "3": {
    speed: 1,
    bounce: 0,
    stiffness: 1,
    spacing: 1.1,
    type: 1.07,
    round: 1,
    shadow: 1,
    blur: 0,
    state: 1,
    hue: 263,
    tint: "neutral",
    reduceMotion: PC_REDUCES,
  },
};
