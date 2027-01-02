// What somebody types into. Each goes into a Field, which names it.
import { EyeIcon, EyeOffIcon } from "lucide-react";
import { type ComponentProps, useState } from "react";

import { cx } from "./cx";

const LOOK =
  "min-w-0 rounded-lg border border-input bg-field px-2.5 text-sm control-size can-be-off placeholder:text-muted-foreground aria-invalid:border-destructive";

/** One line of text; `className` gives it its width, or the mono type for names and amounts. */
export function TextInput({ className, ...props }: ComponentProps<"input">) {
  return <input type="text" {...props} className={cx("h-8", LOOK, className)} />;
}

/** A password, with a button that shows it; `toggleLabel` names that ("Show password"). */
export function PasswordInput({
  toggleLabel,
  ...props
}: Omit<ComponentProps<"input">, "type" | "className"> & { toggleLabel: string }) {
  const [shown, setShown] = useState(false);
  const Icon = shown ? EyeOffIcon : EyeIcon;
  return (
    <div className="relative flex control-size">
      <TextInput {...props} type={shown ? "text" : "password"} className="w-full pr-9" />
      <button
        type="button"
        aria-label={toggleLabel}
        aria-pressed={shown}
        disabled={props.disabled}
        onClick={() => setShown((now) => !now)}
        className="absolute inset-y-0 right-0 flex w-8 items-center justify-center rounded-lg text-muted-foreground can-be-off hover:text-foreground"
      >
        <Icon className="size-4" aria-hidden />
      </button>
    </div>
  );
}

/** Several lines, as tall as what's in it. */
export function TextArea({ className, onFocus, ...props }: ComponentProps<"textarea">) {
  return (
    <textarea
      {...props}
      // Chromium scrolls only the caret into view, which can leave the box and its outline cut off
      // at a scroller's edge (ADR-0020, L4).
      onFocus={(event) => {
        event.currentTarget.scrollIntoView({ block: "nearest", inline: "nearest" });
        onFocus?.(event);
      }}
      className={cx("field-sizing-content min-h-16 py-2", LOOK, className)}
    />
  );
}
