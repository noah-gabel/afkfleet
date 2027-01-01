// The new interface's one native select. WebView2 paints its open list from the select's colours and
// its options', and that list isn't in the DOM, so the look is here alone and takes no `className`:
// scripts/theme-guard.mjs refuses a `<select>` anywhere else, and one here that's see-through.
import type { ComponentProps } from "react";

const LOOK =
  "h-8 min-w-0 rounded-lg border border-input bg-field px-2 text-sm text-foreground control-size disabled:opacity-50 aria-invalid:border-destructive [&_option]:bg-popover [&_option]:text-popover-foreground";

/** A `<select>`; it goes into a Field, which names it. */
export function Select(props: Omit<ComponentProps<"select">, "className">) {
  return <select {...props} className={LOOK} />;
}
