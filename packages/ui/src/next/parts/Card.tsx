// A titled box of a screen.
import { type ReactNode, useId } from "react";

import { cx } from "./cx";

/** A region with `title` as its name; `aside` stands at the title's right. */
export function Card({
  title,
  aside,
  className,
  children,
}: {
  title: string;
  aside?: ReactNode;
  className?: string;
  children: ReactNode;
}) {
  const id = useId();
  return (
    <section aria-labelledby={id} className={cx("min-w-0 surface-card pad-card", className)}>
      <div className="mb-2 flex min-h-7 flex-wrap items-center justify-between gap-x-3 gap-y-1">
        <h2 id={id} className="type-section">
          {title}
        </h2>
        {aside}
      </div>
      {children}
    </section>
  );
}
