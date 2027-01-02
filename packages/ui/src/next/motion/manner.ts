// How things move now (docs/design/decisions.md, D2-1, D2-8): all of it on the user's one spring, and
// only after something the person did. What moves by itself under the pointer isn't built here.
import { calmSpring, type Kind, type Spring, springFor, TIMES } from "./spring";

/** The spring for `kind`, over a way of `far` pixels; `pace` under 1 is quicker. What fades never swings. */
export const springOf = (kind: Kind, far = 0, pace = 1): Spring =>
  kind === "fade" ? calmSpring(TIMES.fade * pace) : springFor(TIMES[kind] * pace, far);

/** `less`: nothing travels, it fades. `off`: everything is at its end at once. */
export type Manner = "full" | "less" | "off";

/**
 * How things move now: less where Windows is asked for less motion, read each time, so a change holds at
 * once. Off is for tests and pictures alone, which set `data-motion="off"` on `<html>`.
 */
export function mannerNow(): Manner {
  if (document.documentElement.dataset.motion === "off") {
    return "off";
  }
  const isLess =
    typeof globalThis.matchMedia === "function" &&
    globalThis.matchMedia("(prefers-reduced-motion: reduce)").matches;
  return isLess ? "less" : "full";
}
