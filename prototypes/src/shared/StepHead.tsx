// The question a step of a sheet asks. It takes the focus when the step comes, so a keyboard and a screen
// reader go on from it.
import { type ReactNode, useEffect, useRef } from "react";

export function StepHead({ title, line }: { title: string; line?: ReactNode }) {
  const heading = useRef<HTMLHeadingElement>(null);
  useEffect(() => heading.current?.focus({ preventScroll: true }), []);
  return (
    <div className="flex min-w-0 flex-col gap-1">
      <h3 ref={heading} tabIndex={-1} className="text-base font-semibold outline-none">
        {title}
      </h3>
      {line === undefined ? null : <p className="text-muted-foreground">{line}</p>}
    </div>
  );
}
