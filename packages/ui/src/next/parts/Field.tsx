// A label over a control, and one line under it: what it's for, or what's wrong with it.
import { type ReactNode, useId } from "react";

import { cx } from "./cx";

/** What a control needs from its field. */
export interface ControlProps {
  readonly id: string;
  readonly "aria-invalid": boolean;
  readonly "aria-describedby": string | undefined;
}

/**
 * The field around the control that `children` draws with its `ControlProps`. An `error` stands in
 * the `hint`'s place, and a screen reader hears it when it comes.
 */
export function Field({
  label,
  hint,
  error,
  children,
}: {
  label: string;
  hint?: string | undefined;
  error?: string | undefined;
  children: (props: ControlProps) => ReactNode;
}) {
  const id = useId();
  const line = error ?? hint;
  return (
    <div className="flex min-w-0 flex-col gap-1">
      <label htmlFor={id} className="text-note font-semibold">
        {label}
      </label>
      {children({
        id,
        "aria-invalid": error !== undefined,
        "aria-describedby": line === undefined ? undefined : `${id}-line`,
      })}
      <p
        id={`${id}-line`}
        aria-live="polite"
        className={cx(
          "text-note whitespace-pre-line empty:hidden",
          error === undefined ? "text-muted-foreground" : "text-destructive",
        )}
      >
        {line}
      </p>
    </div>
  );
}
