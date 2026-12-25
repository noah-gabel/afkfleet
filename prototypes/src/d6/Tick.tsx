// A box to tick, for something a person says they did before the page goes on.
import { CheckIcon } from "lucide-react";

export function Tick({
  name,
  on,
  onChange,
  children,
}: {
  name: string;
  on: boolean;
  onChange: (on: boolean) => void;
  children: string;
}) {
  return (
    <label data-name={name} className="flex min-h-7 cursor-pointer items-center gap-2 control-size">
      <span className="relative inline-flex size-4.5 shrink-0">
        <input
          type="checkbox"
          checked={on}
          onChange={(event) => onChange(event.target.checked)}
          className="peer size-full appearance-none rounded border border-input bg-field checked:border-primary checked:bg-primary"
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
