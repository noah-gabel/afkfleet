// A part of a screen that's read as a table: compact in any window.
import type { ReactNode } from "react";
import { cx } from "./ui";

export function Dense({ className, children }: { className?: string; children: ReactNode }) {
  return (
    // The text's size is inherited as it was worked out, so it's set again here.
    <div data-density="compact" className={cx("text-sm", className)}>
      {children}
    </div>
  );
}
