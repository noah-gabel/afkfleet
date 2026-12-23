// The frame's two controls, for the bar and the tuning panel: a button that does something, and a choice
// of a few values.
import { type ReactNode, useId } from "react";
import type { Values } from "./choices";

/** A button of the bar that does something, not one of a choice's. */
export function BarButton({
  title,
  pressed,
  expanded,
  disabled = false,
  submits = false,
  onClick,
  children,
}: {
  title?: string;
  /** For a button that opens something under it. */
  expanded?: boolean;
  /** Its `title` then says why. */
  disabled?: boolean;
  /** For a button that keeps something on. */
  pressed?: boolean;
  /** For a form's button, which has no click of its own. */
  submits?: boolean;
  onClick?: () => void;
  children: ReactNode;
}) {
  return (
    <button
      type={submits ? "submit" : "button"}
      title={title}
      aria-pressed={pressed}
      aria-expanded={expanded}
      disabled={disabled}
      onClick={onClick}
      className="inline-flex h-6 items-center gap-1.5 rounded-md border border-frame-muted px-2 font-semibold whitespace-nowrap enabled:hover:bg-frame-accent disabled:text-frame-muted aria-expanded:bg-frame-accent aria-pressed:bg-frame-foreground aria-pressed:text-frame"
    >
      {children}
    </button>
  );
}

/** One choice: its name, then a button for each value. */
export function Choice<T extends string>({
  name,
  values,
  value,
  onChange,
}: {
  name: string;
  values: Values<T>;
  value: T;
  onChange: (value: T) => void;
}) {
  const nameId = useId();
  return (
    <fieldset aria-labelledby={nameId} className="flex min-w-0 items-center gap-1.5">
      <span id={nameId} className="text-frame-muted">
        {name}
      </span>
      <span className="flex gap-0.5">
        {values.map((one) => (
          <button
            key={one.value}
            type="button"
            aria-pressed={one.value === value}
            onClick={() => onChange(one.value)}
            className="h-6 rounded-md px-2 whitespace-nowrap hover:bg-frame-accent aria-pressed:bg-frame-foreground aria-pressed:font-semibold aria-pressed:text-frame"
          >
            {one.label}
          </button>
        ))}
      </span>
    </fieldset>
  );
}
