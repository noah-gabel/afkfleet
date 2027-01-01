// What somebody switches or picks.
import { CheckIcon } from "lucide-react";
import type { ComponentProps, ReactNode } from "react";

import { cx } from "./cx";

/** On or off. `label` names what it switches. */
export function Switch({
  label,
  on,
  onChange,
  disabled,
}: {
  label: string;
  on: boolean;
  onChange: (on: boolean) => void;
  disabled?: boolean;
}) {
  return (
    <button
      type="button"
      role="switch"
      aria-checked={on}
      aria-label={label}
      disabled={disabled}
      onClick={() => onChange(!on)}
      className="group inline-flex h-7 w-10 shrink-0 items-center rounded-pill control-size disabled:opacity-50"
    >
      <span
        aria-hidden
        data-slot="track"
        className="inline-flex h-5 w-10 items-center rounded-pill border border-input bg-muted px-0.5 group-aria-checked:border-primary group-aria-checked:bg-primary"
      >
        <span className="size-3.5 rounded-full bg-muted-foreground motion-knob group-aria-checked:translate-x-5 group-aria-checked:bg-primary-foreground" />
      </span>
    </button>
  );
}

/** A box to tick, with its sentence beside it. */
export function Tick({
  children,
  disabled,
  ...props
}: Omit<ComponentProps<"input">, "type" | "className"> & { children: ReactNode }) {
  return (
    <label
      data-disabled={disabled}
      className="flex min-h-7 w-fit items-center gap-2 control-size data-disabled:opacity-50"
    >
      <span className="relative inline-flex size-4.5 shrink-0">
        <input
          {...props}
          type="checkbox"
          disabled={disabled}
          className="peer size-full appearance-none rounded-sm border border-input bg-field checked:border-primary checked:bg-primary"
        />
        <CheckIcon
          aria-hidden
          className="pointer-events-none invisible absolute inset-0 m-auto size-3.5 text-primary-foreground peer-checked:visible"
        />
      </span>
      {children}
    </label>
  );
}

/** One of a few short values, side by side; `label` names what they're for. */
export function Segments<T extends string>({
  label,
  values,
  value,
  onChange,
}: {
  label: string;
  values: readonly { readonly value: T; readonly label: string }[];
  /** Null while nobody chose. */
  value: T | null;
  onChange: (value: T) => void;
}) {
  return (
    <fieldset aria-label={label} className="flex w-fit rounded-lg bg-control p-0.5 control-size">
      {values.map((one) => (
        <button
          key={one.value}
          type="button"
          aria-pressed={one.value === value}
          onClick={() => onChange(one.value)}
          className="h-6.5 rounded-md px-2.5 text-note font-semibold whitespace-nowrap text-muted-foreground hover:text-foreground aria-pressed:bg-segment-on aria-pressed:text-foreground"
        >
          {one.label}
        </button>
      ))}
    </fieldset>
  );
}

/** One of a few, large enough to say what each means. It stands on the page or in a window, never in a card. */
export function Choice({
  title,
  about,
  chosen,
  onChoose,
  disabled,
  children,
}: {
  title: string;
  about?: string;
  chosen: boolean;
  onChoose: () => void;
  disabled?: boolean;
  /** A picture at its left. */
  children?: ReactNode;
}) {
  return (
    <button
      type="button"
      aria-pressed={chosen}
      disabled={disabled}
      onClick={onChoose}
      className="flex w-full items-center gap-3 surface-choice p-3 text-left disabled:opacity-50"
    >
      {children}
      <span className="flex min-w-0 flex-1 flex-col gap-0.5">
        <span className="font-semibold">{title}</span>
        {about === undefined ? null : (
          <span className="text-note text-muted-foreground">{about}</span>
        )}
      </span>
      <CheckIcon
        aria-hidden
        className={cx("size-4 shrink-0 text-primary", chosen ? null : "invisible")}
      />
    </button>
  );
}
