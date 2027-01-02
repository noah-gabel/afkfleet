// A part that's read as a table: compact in any window (D2-4).
import type { ReactNode } from "react";

/** The text's size is inherited as it was worked out, so it's set again here. */
export function Dense({ children }: { children: ReactNode }) {
  return (
    <div data-density="compact" className="text-sm">
      {children}
    </div>
  );
}
