// What stands over the chat's lines, in every option: how far back the lines go that the app has, with the
// way to more, and once what a line without a name means.
import { ChevronUpIcon } from "lucide-react";
import type { ReactNode } from "react";
import { count } from "../shared/format";
import { dayName } from "../shared/world/events";
import type { Bot } from "../shared/world/types";
import { useWorld } from "../shared/world/world";
import { type Further, useEarlier, useReads } from "./reads";

const BUTTON =
  "inline-flex h-6 items-center gap-1 rounded-sm px-1.5 font-semibold text-console-fg underline-offset-2 motion-fade hover:underline";

/** The first row of a stream: it isn't a line, and never counts as one. */
function HeadRow({ name, children }: { name: string; children: ReactNode }) {
  return (
    <li
      data-name={name}
      className="flex flex-wrap items-center gap-x-2 px-1.5 pb-1 font-sans text-note text-console-muted"
    >
      {children}
    </li>
  );
}

const DAY_S = 86_400;
/** How many days before the one of `clock` the moment `at` was. */
const daysAgo = (at: number, clock: number): number =>
  Math.floor(clock / DAY_S) - Math.floor(at / DAY_S);

/** Over the first line of another day: its name. `before`: when the line above it came; null over the first. */
export function DayRow({ at, before }: { at: number; before: number | null }) {
  const { clock } = useWorld().world;
  const day = daysAgo(at, clock);
  return day === (before === null ? 0 : daysAgo(before, clock)) ? null : (
    <li
      data-name="chat-day"
      className="flex items-center gap-2 px-1.5 py-1 font-sans text-note text-console-muted"
    >
      {dayName(day, clock)}
    </li>
  );
}

/**
 * Over all lines: since when they are, and the page before them. The button is no stop of the Tab key: on the
 * way to the chat's field it would take the list to its first line. The keys that lead up load that page too.
 */
export function EarlierRow({ bot }: { bot: Bot }) {
  const reads = useReads(bot);
  const { many, more } = useEarlier(bot);
  return many === 0 ? null : (
    <HeadRow name="earlier">
      <span data-name="shown-since">
        {count(reads.length)} lines, since {reads[0]?.time}
      </span>
      <button
        type="button"
        data-name="earlier-more"
        tabIndex={-1}
        onClick={more}
        className={BUTTON}
      >
        <ChevronUpIcon aria-hidden className="size-3.5" />
        Show earlier lines
      </button>
    </HeadRow>
  );
}

/**
 * Over a filter's lines: how far back it looked, and the way further. `what`: what it lets through, for many.
 */
export function FurtherRow({
  bot,
  what,
  many,
  looked,
  look,
}: {
  bot: Bot;
  what: string;
  /** How many of them there are. */
  many: number;
  looked: Further | null;
  look: (() => void) | null;
}) {
  const reads = useReads(bot);
  if (looked === null && look === null) {
    return null;
  }
  return (
    <HeadRow name="further">
      <span data-name="further-said" aria-live="polite">
        {looked === null
          ? `${count(many)} ${what} in the ${count(reads.length)} lines shown, since ${reads[0]?.time}.`
          : `${count(many)} ${what} since ${looked.time}: looked through ${count(looked.through)} earlier lines${
              looked.isEnd ? ". The chat doesn't go further back." : "."
            }`}
      </span>
      {look === null ? null : (
        <button type="button" data-name="further-look" onClick={look} className={BUTTON}>
          <ChevronUpIcon aria-hidden className="size-3.5" />
          Look further back
        </button>
      )}
    </HeadRow>
  );
}
