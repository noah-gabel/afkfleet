// Options C and D: a stream whose folds stand still while somebody is on it, a fold with its lines, and an
// announcement that was said more than once.
import { ChevronDownIcon } from "lucide-react";
import { memo, type ReactNode, useCallback, useMemo, useRef, useState } from "react";
import { count } from "../shared/format";
import { cx } from "../shared/ui";
import type { Read } from "../shared/world/chatRules";
import {
  cameOf,
  type Folding,
  NO_PLACES,
  type Places,
  placesOf,
  type Row,
  rowsOf,
} from "./foldRows";
import { LineParts, LineRow, lineBox, lineData } from "./Line";
import { ALL_ALLOWED, type Allowed, classLook, inColour, lookOf, Mark } from "./looks";

/** The rows of `shown`, with which folds are open, and where all of them stay while somebody is on them. */
export function useFolds(shown: readonly Read[], folding: Folding) {
  const [open, setOpen] = useState<readonly string[]>([]);
  const [places, setPlaces] = useState<Places>(NO_PLACES);
  const { switches, mine, hasSales } = folding;
  const { noise, sales, announcements } = switches;
  const { unfolded } = mine;
  const rule = useMemo<Folding>(
    () => ({ switches: { noise, sales, announcements }, mine: { unfolded }, hasSales }),
    [noise, sales, announcements, unfolded, hasSales],
  );
  const rows = useMemo(() => rowsOf(shown, rule, places), [shown, rule, places]);
  // As it's shown now, for when somebody comes or goes.
  const now = useRef({ shown, rule, open });
  now.current = { shown, rule, open };
  /** While somebody is on the stream, and while a fold is open, none goes to where its newest line is. */
  const onStill = useCallback((isStill: boolean) => {
    const { shown: lines, rule: folds, open: opened } = now.current;
    setPlaces((before) => ({
      since: isStill ? (lines.at(-1)?.id ?? 0) : null,
      at: placesOf(rowsOf(lines, folds, before), ({ id }) => isStill || opened.includes(id)),
    }));
  }, []);
  const press = useCallback((id: string, at: number) => {
    setOpen((all) => (all.includes(id) ? all.filter((one) => one !== id) : [...all, id]));
    setPlaces((before) => ({ ...before, at: { ...before.at, [id]: at } }));
  }, []);
  const close = useCallback((id: string) => setOpen((all) => all.filter((one) => one !== id)), []);
  return { rows, open, onStill, press, close };
}

/** What a fold's lines are called, for one and for many, and in "Don't fold …". */
export interface FoldWords {
  one: string;
  many: string;
  them: string;
}

/** Many lines as one. Open, it holds them all, the newest first: that's the one it had said. */
export function Fold({
  row: { id, at, lines },
  words,
  isOpen,
  allowed = ALL_ALLOWED,
  onPress,
  onNever,
  children,
}: {
  row: Extract<Row, { is: "fold" }>;
  words: FoldWords;
  isOpen: boolean;
  allowed?: Allowed;
  onPress: (id: string, at: number) => void;
  onNever: (id: string) => void;
  /** Its lines, once it's open. */
  children: ReactNode;
}) {
  const [first] = lines;
  const last = lines.at(-1);
  if (first === undefined || last === undefined || last.gives === null) {
    return null;
  }
  const came = cameOf(lines);
  const newest = came.at(-1) ?? last;
  const many = came.length;
  const { colour, icon } = classLook(last.gives, allowed);
  return (
    <li
      data-name="fold"
      data-row={`fold-${id}`}
      data-class={id}
      data-many={many}
      data-holds={lines.length}
      style={inColour(colour)}
    >
      {/* It stays in sight above its lines, so it can be closed from anywhere among them. */}
      <div
        className={cx("flex items-center gap-2 bg-console-bg", isOpen && "sticky -top-1.5 z-10")}
      >
        <button
          type="button"
          data-name={`fold-${id}`}
          aria-expanded={isOpen}
          onClick={() => onPress(id, at)}
          className="flex min-w-0 flex-1 items-center gap-[0.75ch] rounded-sm border-l-3 border-transparent py-px pr-1 pl-1.5 text-left text-console-muted -outline-offset-2 hover:text-console-fg"
        >
          <span className="shrink-0">{newest.time}</span>
          <span className="flex w-3.5 shrink-0 justify-center">
            <Mark icon={icon} />
          </span>
          <span className="min-w-0 truncate">
            <span data-name="fold-count" className="font-semibold">
              {count(many)} {many === 1 ? words.one : words.many}
            </span>{" "}
            since {first.time}, the last: {newest.text.trim()}
          </span>
          <ChevronDownIcon
            aria-hidden
            className={cx("size-3.5 shrink-0 motion-turn", isOpen && "rotate-180")}
          />
        </button>
        {isOpen ? (
          <button
            type="button"
            data-name="never-fold"
            onClick={({ currentTarget }) => {
              // This button goes with the fold: the keys go on from the list.
              currentTarget.closest("ol")?.focus({ preventScroll: true });
              onNever(id);
            }}
            className="shrink-0 rounded-sm px-1 font-sans text-mark whitespace-nowrap text-console-fg underline underline-offset-4 -outline-offset-2 hover:no-underline"
          >
            Don't fold {words.them} for me
          </button>
        ) : null}
      </div>
      {isOpen ? (
        <ol
          aria-label="The newest first"
          className="ml-3 flex flex-col gap-0.5 border-l border-console-muted pl-1"
        >
          {children}
        </ol>
      ) : null}
    </li>
  );
}

/** A fold's lines, the newest first, where nothing can be done with them. */
export const Inside = memo(function Inside({
  lines,
  bot,
}: {
  lines: readonly Read[];
  bot: string;
}) {
  return lines
    .toReversed()
    .map((read) => <LineRow key={read.id} read={read} bot={bot} {...ALL_ALLOWED} />);
});

/** An announcement, whole and quiet, with how often it was said once it was said again. */
export const Repeat = memo(function Repeat({
  at,
  lines,
  bot,
  allowed = ALL_ALLOWED,
}: {
  at: number;
  lines: readonly Read[];
  bot: string;
  allowed?: Allowed;
}) {
  const [first] = lines;
  const last = lines.at(-1);
  if (first === undefined || last === undefined) {
    return null;
  }
  const look = lookOf(last, allowed);
  return (
    <li
      {...lineData(last)}
      data-row={at}
      data-holds={lines.length}
      style={inColour(look.colour)}
      className={lineBox(look)}
    >
      <LineParts read={last} look={look} bot={bot}>
        <Said lines={lines} />
      </LineParts>
    </li>
  );
});

export const Said = ({ lines }: { lines: readonly Read[] }) =>
  lines.length < 2 ? null : (
    <span
      data-name="said-again"
      className="shrink-0 font-sans text-mark leading-5 whitespace-nowrap text-console-muted"
    >
      said {count(lines.length)} times since {lines[0]?.time}
    </span>
  );
