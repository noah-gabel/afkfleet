// A list whose parts move: a row that changes its place goes there, others make room for a new one before
// it comes, and close the gap behind one that's gone. The list has `relative`, and each part that moves
// a `data-key` of its own.
//
// It measures where the parts stood and where they stand after React changed them, and moves them from
// the one to the other. A part taken off the page by React is put back for the time it's seen leaving,
// as a ghost that nothing can click or focus.
import { type RefObject, useEffect, useLayoutEffect, useRef } from "react";
import {
  arrive,
  capped,
  inSight,
  leaveFrom,
  type Place,
  placeOf,
  relocate,
  type Way,
} from "./acts";
import { pressedNow } from "./pressed";

interface Part {
  element: HTMLElement;
  place: Place;
}
interface Kept {
  parts: ReadonlyMap<string, Part>;
  width: number;
  /** How many parts stand beside each other: it changes with the width, at one point. */
  columns: number;
}

/** A width that changes by this much at once wasn't dragged there: the column was folded. */
const JUMP = 40;
/** More at once than this is another list, not a list that changed: it only fades in. */
const MOST = 12;
/** What follows what, in milliseconds: the room opens, then the new one comes. */
const ROOM_FIRST = 50;
/** One that goes is seen going before the others close up. */
const GONE_FIRST = 35;
/** Each part starts this much after the one before it, the first few of them. */
const ONE_BY_ONE = 12;
const FEW = 4;

function measure(list: HTMLElement): Kept {
  const parts = new Map<string, Part>();
  const columns = new Set<number>();
  for (const child of list.children) {
    if (child instanceof HTMLElement && child.dataset.key !== undefined) {
      // Where it stands, whatever motion it's in.
      parts.set(child.dataset.key, { element: child, place: placeOf(child) });
      columns.add(child.offsetLeft);
    }
  }
  return { parts, width: list.clientWidth, columns: columns.size };
}

/** Where a new part comes from: the control that was just pressed for it, a few steps of that way. */
function wayTo(element: HTMLElement): Way | undefined {
  // On a stage of the motion lab the play button isn't what adds a line.
  const control = element.closest("[data-stage]")?.querySelector("[data-adds]") ?? pressedNow(400);
  if (control === null) {
    return undefined;
  }
  const [from, to] = [control.getBoundingClientRect(), element.getBoundingClientRect()];
  if (to.width > from.width * 2.5) {
    // A row across its whole list only comes from above or below: sideways it would leave its card. From
    // below only at the end: elsewhere the rows that make room for it go that way.
    const next = element.nextElementSibling;
    const isLast = !(next instanceof HTMLElement && next.dataset.key !== undefined);
    return { x: 0, y: isLast && from.top > to.top ? 16 : -12 };
  }
  return capped(
    {
      x: from.left + from.width / 2 - (to.left + to.width / 2),
      y: from.top + from.height / 2 - (to.top + to.height / 2),
    },
    44,
  );
}

/** Moves the parts of `list` from where `before` has them to where they stand. */
function settleParts(list: HTMLElement, before: Kept, now: Kept) {
  const gone = [...before.parts].filter(([key]) => !now.parts.has(key));
  const come = [...now.parts].filter(([key]) => !before.parts.has(key));
  const another = gone.length + come.length > MOST;
  // A window that's dragged moves everything step by step, and nothing follows it. A change of the columns
  // is a jump, and so is a width that's another one at once.
  const wider = Math.abs(before.width - now.width);
  if (!another && (wider === 0 || wider > JUMP || before.columns !== now.columns)) {
    let nth = 0;
    for (const [key, { element, place }] of now.parts) {
      const was = before.parts.get(key);
      if (was === undefined || was.element !== element) {
        continue;
      }
      const way = { x: was.place.left - place.left, y: was.place.top - place.top };
      if ((way.x !== 0 || way.y !== 0) && inSight(element)) {
        relocate(
          element,
          way,
          (gone.length > 0 ? GONE_FIRST : 0) + Math.min(nth, FEW) * ONE_BY_ONE,
        );
        nth += 1;
      }
    }
  }
  for (const [key, { element }] of come) {
    if (inSight(element)) {
      const way = another ? undefined : wayTo(element);
      arrive(element, {
        key,
        wait: now.parts.size > come.length ? ROOM_FIRST : 0,
        ...(way === undefined ? {} : { way }),
      });
    }
  }
  if (!another) {
    for (const [key, { element, place }] of gone) {
      // React moved it elsewhere, or this list is on its way out itself.
      if (!element.isConnected && list.isConnected) {
        leaveFrom(element, list, key, place, { way: { x: 28, y: 0 } });
      }
    }
  }
}

/** `list` moves its parts. It returns nothing: the parts are found by their `data-key`. */
export function useMoves(list: RefObject<HTMLElement | null>) {
  const kept = useRef<Kept | null>(null);
  const update = useRef(() => {});
  update.current = () => {
    const element = list.current;
    const before = kept.current;
    kept.current = element === null ? null : measure(element);
    if (element !== null && before !== null && kept.current !== null) {
      settleParts(element, before, kept.current);
    }
  };
  // After every change of React's, before it's painted.
  useLayoutEffect(() => update.current());
  // And after any other: a width that changes, or a part that grew by itself.
  const watch = useRef<ResizeObserver | null>(null);
  const watched = useRef(new WeakSet<Element>());
  useEffect(() => {
    const element = list.current;
    if (element === null) {
      return;
    }
    watch.current = new ResizeObserver(() => update.current());
    watch.current.observe(element);
    watched.current = new WeakSet();
    return () => watch.current?.disconnect();
  }, [list]);
  useEffect(() => {
    for (const { element } of kept.current?.parts.values() ?? []) {
      // Asked once each: asking again would tell it again.
      if (!watched.current.has(element)) {
        watched.current.add(element);
        watch.current?.observe(element);
      }
    }
  });
}
