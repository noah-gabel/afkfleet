// Whether the page behind a window is blurred (docs/design/decisions.md, D2-2): on, until somebody turns
// it off on this PC. It's the third thing the UI keeps in `localStorage`, beside the theme
// (../../app/theme.ts) and the live view's large picture (../../features/live-view/kept.ts): no secret,
// and anything but "off", or a read that fails, counts as on.

/** Where this PC remembers it. */
export const BLUR_KEY = "afkfleet.blur";

/** What this PC remembers. */
export function readBlur(): boolean {
  try {
    return localStorage.getItem(BLUR_KEY) !== "off";
  } catch {
    return true;
  }
}

/** Remembers it, if this PC lets it. */
export function saveBlur(on: boolean): void {
  try {
    localStorage.setItem(BLUR_KEY, on ? "on" : "off");
  } catch {
    // It holds for this run all the same.
  }
}
