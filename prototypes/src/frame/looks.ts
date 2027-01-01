// The look's numbers, which the tuning panel starts from: "Soft depth" with the values the user tuned by hand and
// handed back (D2-1). Its colours, and what a card or a sheet is made of, are in tokens.css under "THE LOOK".
import type { Tuning } from "./tuning";

/** Whether the person asked their PC for less motion, as it's set now. */
export const PC_REDUCES = window.matchMedia("(prefers-reduced-motion: reduce)");

/** The blur behind a sheet once it's switched on (D2-2). */
export const BLUR = 5;

const DESIGNED: Omit<Tuning, "reduceMotion"> = {
  speed: 1,
  bounce: 0.35,
  stiffness: 0.5,
  spacing: 1,
  type: 1.07,
  radius: 8,
  shadow: 1,
  blur: BLUR,
  state: 1,
  hue: 262,
  tint: "cool",
};

/** What the panel starts from. Whoever asks their PC for less motion gets none. */
export const designed = (): Tuning => ({ ...DESIGNED, reduceMotion: PC_REDUCES.matches });
