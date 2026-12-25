// One row of the person's settings: its name, what it's at, and its control.
import type { ReactNode } from "react";

export function Setting({
  name,
  now,
  children,
}: {
  name: string;
  now: ReactNode;
  children?: ReactNode;
}) {
  return (
    <li
      data-name="setting-row"
      className="flex min-h-14 flex-wrap items-center gap-x-3 gap-y-2 px-3 py-2"
    >
      <span className="flex min-w-0 flex-1 basis-48 flex-col">
        <span className="font-semibold">{name}</span>
        <span className="text-note text-muted-foreground">{now}</span>
      </span>
      {children}
    </li>
  );
}
