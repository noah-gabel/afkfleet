// What stands where the content isn't: nothing is there yet, it's on its way, or it didn't come
// (docs/design/decisions.md, T-12).
import { CloudOffIcon } from "lucide-react";
import type { ReactNode } from "react";

import { Button } from "./Button";
import { cx } from "./cx";

/** Nothing yet, with the one next step as `action`. */
export function Empty({
  title,
  action,
  children,
}: {
  title: string;
  action?: ReactNode;
  children: ReactNode;
}) {
  return (
    <div className="flex flex-col items-center gap-3 rounded-xl border border-dashed border-input px-6 py-12 text-center">
      <p className="type-section">{title}</p>
      <p className="max-w-sm text-muted-foreground">{children}</p>
      {action}
    </div>
  );
}

/** What's on its way, as grey shapes of its size (`Shape`); a screen reader hears `what` loads. */
export function Loading({ what, children }: { what: string; children: ReactNode }) {
  return (
    <div role="status" className="flex flex-col gap-2">
      <span className="sr-only">Loading {what}</span>
      {children}
    </div>
  );
}

/** One thing that isn't there yet; `className` gives it its size. */
export function Shape({ className }: { className: string }) {
  return <span aria-hidden className={cx("block shrink-0 rounded-lg bg-control", className)} />;
}

/** It didn't come: why, and the button that asks again. */
export function Failed({ onAgain, children }: { onAgain: () => void; children: ReactNode }) {
  return (
    <div role="alert" className="flex flex-col items-center gap-3 px-6 py-12 text-center">
      <CloudOffIcon aria-hidden className="size-8 text-muted-foreground" />
      <p className="type-section">This didn't load</p>
      <p className="max-w-sm text-muted-foreground">{children}</p>
      <Button onClick={onAgain}>Try again</Button>
    </div>
  );
}
