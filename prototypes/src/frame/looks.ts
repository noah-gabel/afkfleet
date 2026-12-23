// The three looks D2 chooses between, as their numbers: what the tuning panel starts from and Reset puts
// back. The rest of a look, its colours and what a card or a sheet is made of, is in tokens.css under
// "The looks", chosen by `data-look` on the app window.

import { type MovesId, STYLES } from "../shared/motion/styles";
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

/** How brisk each look is, over the times of the motion's style: under 1 is quicker. */
export const TEMPO: Record<LookId, number> = { "1": 0.8, "2": 1, "3": 0.9 };

/** Every look as it's designed. Whoever asks their PC for less motion starts without any. */
const DESIGNED: Record<LookId, Omit<Tuning, "bounce">> = {
  "1": {
    speed: 1,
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

/** What the panel starts from and Reset puts back: the look's values, and the spring of the motion's style. */
export function designedOf(look: LookId, moves: MovesId): Tuning {
  return { ...DESIGNED[look], bounce: STYLES[moves].bounce };
}
