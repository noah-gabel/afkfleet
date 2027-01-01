// A screen's title, with what the screen offers at its right.
import { type ReactNode, useEffect, useRef } from "react";

/**
 * The title's row. When the control that led here is gone, so that the focus fell back to the page,
 * the title takes it: the keyboard goes on from the screen that opened.
 */
export function Title({ title, children }: { title: string; children?: ReactNode }) {
  const heading = useRef<HTMLHeadingElement>(null);
  useEffect(() => {
    if (document.activeElement === document.body) {
      heading.current?.focus({ preventScroll: true });
    }
  }, []);
  return (
    <div className="flex min-h-8 flex-wrap items-center justify-between gap-2">
      <h1 ref={heading} tabIndex={-1} className="type-title outline-none">
        {title}
      </h1>
      {children}
    </div>
  );
}
