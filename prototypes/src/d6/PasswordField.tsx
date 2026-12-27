// The field a password is typed into (D6): at the door, and wherever one is asked for again.
import { useEffect, useRef } from "react";
import { Field, INPUT } from "../d3/shared/fields";
import { Button, cx } from "../shared/ui";

/** A password's field, with a way to see what was typed. */
export function PasswordField({
  name,
  label,
  hint,
  problem,
  shown,
  onShow,
  value,
  onChange,
  isFirst = false,
}: {
  name: string;
  label: string;
  hint?: string;
  problem: string | null;
  shown: boolean;
  /** Left out where another field's button shows this one too. */
  onShow?: () => void;
  value: string;
  onChange: (value: string) => void;
  /** The first thing to do where it stands. */
  isFirst?: boolean;
}) {
  const field = useRef<HTMLInputElement>(null);
  useEffect(() => {
    if (isFirst) {
      field.current?.focus({ preventScroll: true });
    }
  }, [isFirst]);
  return (
    <Field name={name} label={label} hint={hint} problem={problem}>
      {({ id, describedBy, invalid }) => (
        <span className="flex gap-2">
          <input
            ref={field}
            id={id}
            type={shown ? "text" : "password"}
            autoComplete="off"
            aria-describedby={describedBy}
            aria-invalid={invalid}
            value={value}
            onChange={(event) => onChange(event.target.value)}
            className={cx(INPUT, "flex-1")}
          />
          {onShow === undefined ? null : (
            <Button
              variant="outline"
              aria-label={shown ? "Hide the password" : "Show the password"}
              onClick={onShow}
            >
              {shown ? "Hide" : "Show"}
            </Button>
          )}
        </span>
      )}
    </Field>
  );
}
