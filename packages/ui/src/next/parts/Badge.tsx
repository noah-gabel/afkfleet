// Small labels: what something is, and how many wait.
import type { ReactNode } from "react";

/** What something is, in a word: an account's edition, a role. */
export function Badge({ children }: { children: ReactNode }) {
  return (
    <span className="inline-flex h-5 shrink-0 items-center rounded-pill bg-badge px-2 text-mark whitespace-nowrap text-muted-foreground">
      {children}
    </span>
  );
}

/** How many wait behind a control, beside its name; nothing for none. `what` says it in words. */
export function Count({ count, what }: { count: number; what: string }) {
  return count === 0 ? null : (
    <span className="inline-flex h-4.5 min-w-4.5 items-center justify-center rounded-pill bg-primary px-1 font-mono text-mark font-semibold text-primary-foreground">
      <span aria-hidden>{count > 99 ? "99+" : count}</span>
      <span className="sr-only">{what}</span>
    </span>
  );
}
