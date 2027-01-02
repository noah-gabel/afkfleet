// Lists. A row says who or what it is, one fact and how it stands, and opens a window with the rest;
// nothing unfolds inside a list (docs/design/decisions.md, T-13).
import { ChevronRightIcon } from "lucide-react";
import type { ReactNode } from "react";

import { cx } from "./cx";

/** A list with a hairline between its rows; `within` a card it lies on a quiet ground instead. */
export function Rows({
  label,
  within = false,
  children,
}: {
  label: string;
  within?: boolean;
  children: ReactNode;
}) {
  return (
    <ul
      aria-label={label}
      className={cx("overflow-hidden rule-y", within ? "surface-quiet" : "surface-card")}
    >
      {children}
    </ul>
  );
}

/** A row that opens what it's about. To a screen reader its name is all that it says. */
export function Row({
  picture,
  name,
  mark,
  fact,
  state,
  onOpen,
}: {
  picture: ReactNode;
  name: string;
  /** A small label beside the name. */
  mark?: ReactNode;
  fact?: string;
  state?: ReactNode;
  onOpen: () => void;
}) {
  return (
    <li>
      <button
        type="button"
        onClick={onOpen}
        className="flex min-h-14 w-full items-center gap-3 px-3 py-2 text-left [--focus-offset:-2px] hover:bg-accent"
      >
        {picture}
        <span className="flex min-w-0 flex-1 flex-col">
          <span className="flex min-w-0 items-center gap-2">
            <span className="truncate font-semibold">{name}</span>
            {mark}
          </span>
          {fact === undefined ? null : (
            <span className="truncate text-note text-muted-foreground">{fact}</span>
          )}
        </span>
        {state}
        <ChevronRightIcon aria-hidden className="size-4 shrink-0 text-muted-foreground" />
      </button>
    </li>
  );
}

/** A row of settings: its name, what it's at, and its control. */
export function Setting({
  name,
  now,
  children,
}: {
  name: string;
  now: string;
  children: ReactNode;
}) {
  return (
    <li className="flex min-h-14 flex-wrap items-center gap-x-3 gap-y-2 px-3 py-2">
      <span className="flex min-w-0 flex-1 basis-48 flex-col">
        <span className="font-semibold">{name}</span>
        <span className="text-note text-muted-foreground">{now}</span>
      </span>
      {children}
    </li>
  );
}

/** An icon in a small box, for what has no picture of its own. */
export function Tile({ children }: { children: ReactNode }) {
  return (
    <span
      aria-hidden
      className="inline-flex size-9 shrink-0 items-center justify-center rounded-lg bg-control text-muted-foreground [&_svg]:size-4.5"
    >
      {children}
    </span>
  );
}
