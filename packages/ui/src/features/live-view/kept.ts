// Which picture the person made the large one, kept on this PC for every bot (D7-1). It's no
// secret and says nothing of a bot: one of two words, beside the theme's choice (app/theme.ts).
import type { Big } from "./state";

/** Its key in `localStorage`. */
export const BIG_KEY = "afkfleet.live-view-big";

/** The kept choice; the bot's eyes where there's none, or anything else. */
export function keptBig(): Big {
  try {
    return localStorage.getItem(BIG_KEY) === "map" ? "map" : "eyes";
  } catch {
    return "eyes";
  }
}

/** Keeps a choice. Where nothing can be kept, it holds as long as the view is open. */
export function keepBig(big: Big): void {
  try {
    localStorage.setItem(BIG_KEY, big);
  } catch {
    // The PC keeps nothing for the app: the next view begins with the bot's eyes.
  }
}
