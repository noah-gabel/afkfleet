// The lines under each other, the newest last. It follows the chat only while nobody is on it: with the
// pointer or the keyboard's focus in it, or scrolled up, every line stays where it is, whatever comes, goes
// or folds, and what came is counted at its foot (D2-8). Each part of it that can be told apart has a
// `data-row`, and one that holds other lines too, such as a fold, is one part.
import { ArrowDownIcon } from "lucide-react";
import {
  type FocusEvent,
  type KeyboardEvent,
  type PointerEvent,
  type ReactNode,
  type Ref,
  useCallback,
  useEffect,
  useImperativeHandle,
  useLayoutEffect,
  useRef,
  useState,
} from "react";
import { count } from "../shared/format";
import { arrive, relocate } from "../shared/motion/acts";
import { cx } from "../shared/ui";

/** How near to its end the list still counts as at its end, in pixels. */
const NEAR = 24;

export interface StreamTools {
  /** Shows the row `row` in the middle, and gives the keyboard's focus to `focus` in it. */
  show: (row: number, focus?: string) => void;
}

/** What stays where it is: a row, and how far below the list's top it stands. */
interface Anchor {
  row: string;
  top: number;
}

const rowOf = (target: EventTarget | null): HTMLElement | null =>
  target instanceof Element ? target.closest<HTMLElement>("[data-row]") : null;

/** The parts of `list` in sight, or nearly. What's inside a part goes where it goes. */
const partsIn = (list: HTMLElement): readonly HTMLElement[] =>
  [...list.children].filter(
    (one): one is HTMLElement =>
      one instanceof HTMLElement &&
      one.dataset.row !== undefined &&
      one.offsetTop + one.offsetHeight > list.scrollTop - 40 &&
      one.offsetTop < list.scrollTop + list.clientHeight + 40,
  );

export function Stream({
  label,
  last,
  isOwn,
  fresh,
  head,
  onTop,
  onStill,
  onSight,
  onKeyDown,
  isStop = true,
  tools,
  className,
  children,
}: {
  label: string;
  /** The newest line in it. */
  last: number;
  /** Whether the person had the bot say that one just now: they want to see it. */
  isOwn: boolean;
  /** How many of its lines came after the line `id`. */
  fresh: (id: number) => number;
  /** What stands above the first line, in the list. */
  head?: ReactNode;
  /** Somebody scrolled up to its first line. */
  onTop?: (() => void) | undefined;
  /** Whether somebody is on it now, and nothing may move. */
  onStill?: (isStill: boolean) => void;
  /** The rows in sight, once that changed. */
  onSight?: (rows: readonly HTMLElement[]) => void;
  onKeyDown?: ((event: KeyboardEvent<HTMLOListElement>) => void) | undefined;
  /** Whether the list itself is a stop of the Tab key: it is where nothing in it can be pressed. */
  isStop?: boolean;
  tools?: Ref<StreamTools>;
  className?: string;
  children: ReactNode;
}) {
  const list = useRef<HTMLOListElement>(null);
  const follows = useRef(true);
  const pointer = useRef<{ x: number; y: number } | null>(null);
  const focused = useRef(false);
  /** How far down it was, to tell which way somebody scrolls. */
  const wasAt = useRef(0);
  const anchor = useRef<Anchor | null>(null);
  const known = useRef<number | null>(null);
  /** The newest line when it was at its end the last time; null while it is. */
  const [leftAt, setLeftAt] = useState<number | null>(null);
  const [isOn, setOn] = useState(false);

  /** Where each part in sight stands, below the list's top. */
  const places = useRef<ReadonlyMap<string, number>>(new Map());

  /** Notes which row must stay: the one with the focus, the one under the pointer, or the first in sight. */
  const hold = useCallback(() => {
    const element = list.current;
    if (element === null) {
      return;
    }
    places.current = new Map(
      partsIn(element).map((one) => [one.dataset.row ?? "", one.offsetTop - element.scrollTop]),
    );
    const at = pointer.current;
    const row =
      (focused.current ? rowOf(document.activeElement) : null) ??
      (at === null ? null : rowOf(document.elementFromPoint(at.x, at.y))) ??
      // The first that begins in sight: around it may be a part that holds it and began further up.
      [...element.querySelectorAll<HTMLElement>("[data-row]")].find(
        (one) => one.offsetTop >= element.scrollTop,
      );
    anchor.current =
      row == null || !element.contains(row)
        ? null
        : { row: row.dataset.row ?? "", top: row.offsetTop - element.scrollTop };
  }, []);

  const sight = useCallback(() => {
    const element = list.current;
    if (element === null || onSight === undefined) {
      return;
    }
    const { scrollTop, clientHeight } = element;
    onSight(
      [...element.querySelectorAll<HTMLElement>("[data-row]")].filter(
        ({ offsetTop, offsetHeight }) =>
          offsetTop >= scrollTop - 2 && offsetTop + offsetHeight <= scrollTop + clientHeight + 2,
      ),
    );
  }, [onSight]);

  const toEnd = useCallback(() => {
    const element = list.current;
    if (element !== null) {
      element.scrollTop = element.scrollHeight;
      follows.current = true;
      setLeftAt(null);
    }
  }, []);

  const isStill = useRef(false);
  isStill.current = isOn;
  // Each time its lines changed, and before that's painted: what must stay is put back where it was.
  // biome-ignore lint/correctness/useExhaustiveDependencies: `children` are what changed
  useLayoutEffect(() => {
    const element = list.current;
    // Where there was no line yet, none can be new: those that are there now were found further back.
    const before = known.current === 0 ? null : known.current;
    known.current = last;
    if (element === null) {
      return;
    }
    const isNew = before !== null && last > before;
    const follow = before === null || (isNew && isOwn) || (follows.current && !isStill.current);
    if (!follow) {
      // Or, where that one is gone, such as a fold that was undone, the first of the others still there.
      for (const [row, top] of [
        ...(anchor.current === null ? [] : [[anchor.current.row, anchor.current.top] as const]),
        ...places.current,
      ]) {
        const stays = element.querySelector<HTMLElement>(`[data-row="${row}"]`);
        if (stays !== null) {
          element.scrollTop += stays.offsetTop - element.scrollTop - top;
          break;
        }
      }
      if (isNew) {
        setLeftAt((at) => at ?? before);
      }
      hold();
      sight();
      return;
    }
    element.scrollTop = element.scrollHeight;
    follows.current = true;
    setLeftAt(null);
    if (before !== null) {
      for (const line of partsIn(element)) {
        const { row = "" } = line.dataset;
        const from = places.current.get(row);
        const by = (from ?? 0) - (line.offsetTop - element.scrollTop);
        if (from === undefined && Number(row) > before) {
          arrive(line, { wait: 30 });
        } else if (from !== undefined && by !== 0 && Math.abs(by) < element.clientHeight) {
          relocate(line, { x: 0, y: by });
        }
      }
    }
    hold();
    sight();
  }, [last, isOwn, children, hold, sight]);

  // Whoever was on it has left: it goes on from where the chat is by now.
  useEffect(() => {
    onStill?.(isOn);
    if (!isOn && follows.current) {
      toEnd();
    }
  }, [isOn, onStill, toEnd]);

  // It's at its end also where it only got another height, or its letters did.
  useLayoutEffect(() => {
    const element = list.current;
    if (element === null) {
      return;
    }
    const settle = () => {
      if (follows.current && !isStill.current) {
        element.scrollTop = element.scrollHeight;
      }
      hold();
      sight();
    };
    const watch = new ResizeObserver(settle);
    watch.observe(element);
    void document.fonts.ready.then(settle);
    return () => watch.disconnect();
  }, [hold, sight]);

  useImperativeHandle(
    tools,
    () => ({
      show: (row, focus) => {
        const element = list.current;
        const line = element?.querySelector<HTMLElement>(`[data-row="${row}"]`);
        if (element == null || line == null) {
          return;
        }
        element.scrollTop = line.offsetTop - (element.clientHeight - line.offsetHeight) / 2;
        follows.current = element.scrollHeight - element.scrollTop - element.clientHeight < NEAR;
        (focus === undefined ? line : line.querySelector<HTMLElement>(focus))?.focus({
          preventScroll: true,
        });
        hold();
      },
    }),
    [hold],
  );

  const missed = leftAt === null ? 0 : fresh(leftAt);
  return (
    <div className={cx("relative flex min-h-0 flex-col", className)}>
      <ol
        ref={list}
        data-name="stream"
        aria-label={label}
        tabIndex={isStop ? 0 : undefined}
        onKeyDown={onKeyDown}
        onScroll={({ currentTarget: { scrollHeight, scrollTop, clientHeight } }) => {
          follows.current = scrollHeight - scrollTop - clientHeight < NEAR;
          if (follows.current) {
            setLeftAt(null);
          }
          hold();
          sight();
          const isUp = scrollTop < wasAt.current;
          wasAt.current = scrollTop;
          if (isUp && scrollTop < NEAR && scrollHeight > clientHeight + NEAR) {
            onTop?.();
          }
        }}
        // Not `onPointerEnter`: it says nothing where what lay over the list, such as a menu or a note, goes away
        // from under a pointer that stands still.
        onPointerOver={({ pointerType, clientX, clientY }: PointerEvent) => {
          if (pointerType !== "touch") {
            pointer.current = { x: clientX, y: clientY };
            setOn(true);
            hold();
          }
        }}
        onPointerMove={({ clientX, clientY, pointerType }: PointerEvent) => {
          if (pointerType !== "touch") {
            pointer.current = { x: clientX, y: clientY };
            hold();
          }
        }}
        onPointerLeave={() => {
          pointer.current = null;
          setOn(focused.current);
          hold();
        }}
        onFocus={({ target, currentTarget }: FocusEvent) => {
          // On the list itself no line has the focus: then only scrolling up holds it.
          focused.current = target !== currentTarget && target.matches(":focus-visible");
          setOn(focused.current || pointer.current !== null);
          hold();
        }}
        onBlur={({ currentTarget, relatedTarget }: FocusEvent) => {
          if (!(relatedTarget instanceof Node && currentTarget.contains(relatedTarget))) {
            focused.current = false;
            setOn(pointer.current !== null);
          }
        }}
        className="relative flex min-h-0 flex-1 scroll-m-2 flex-col gap-0.5 overflow-y-auto rounded-md bg-console-bg p-1.5 font-mono text-xs leading-5 text-console-fg [overflow-anchor:none] -outline-offset-2"
      >
        {head}
        {children}
      </ol>
      {missed > 0 ? (
        <button
          type="button"
          data-name="to-the-end"
          onClick={toEnd}
          className="absolute right-4 bottom-1.5 inline-flex h-6 items-center gap-1 rounded-full surface-float px-2.5 text-note font-semibold text-foreground motion-fade hover:bg-accent"
        >
          <ArrowDownIcon aria-hidden className="size-3.5" />
          {count(missed)} new
        </button>
      ) : null}
    </div>
  );
}
