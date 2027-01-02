// How something stands, in a word: a mark and the word in the state's colour.
import type { ReactNode } from "react";

import { cx } from "./cx";

/** What a state means at a glance. */
export type Tone = "success" | "info" | "warning" | "destructive" | "neutral";

/** The class that gives a part the tone's colour, `--tone` (../styles.css). */
export const TONE: Record<Tone, string> = {
  success: "tone-success",
  info: "tone-info",
  warning: "tone-warning",
  destructive: "tone-destructive",
  neutral: "tone-neutral",
};

/** `bare` leaves the tinted ground out, where many stand under each other. */
export function State({
  tone,
  bare = false,
  children,
}: {
  tone: Tone;
  bare?: boolean;
  children: ReactNode;
}) {
  return (
    <span
      data-slot="state"
      className={cx(
        "inline-flex w-fit shrink-0 items-center gap-1.5 text-xs font-semibold whitespace-nowrap text-(--tone)",
        bare ? null : "rounded-pill px-2 py-px tone-ground",
        TONE[tone],
      )}
    >
      <span
        aria-hidden
        className={cx(
          "size-2 shrink-0 rounded-full",
          // What's stopped has a hollow mark: the shape says it too.
          tone === "neutral" ? "border-2 border-(--tone)" : "bg-(--tone)",
        )}
      />
      {children}
    </span>
  );
}
