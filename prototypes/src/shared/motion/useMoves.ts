// A list whose parts travel: a row that changes its place goes there, a new one fades and rises in, one
// that's gone fades out while the others close the gap. The list has `relative`, and each part that
// moves a `data-key` of its own.
//
// It measures where the parts stood and where they stand after React changed them, and plays the
// difference ("first, last, invert, play"). A part taken off the page by React is put back for the time
// it fades, as a ghost that nothing can click or focus.
import { type RefObject, useEffect, useLayoutEffect, useRef } from "react";
import { arrive, leave, type Manner, makeGhost, mannerOf, offsetOf, travel } from "./play";

interface Place {
  element: HTMLElement;
  x: number;
  y: number;
}
interface Kept {
  parts: ReadonlyMap<string, Place>;
  width: number;
  /** How many parts stand beside each other: it changes with the width, at one point. */
  columns: number;
}

/** More at once than this is another list, not a list that changed: it only fades in. */
const MOST = 12;

function measure(list: HTMLElement): Kept {
  const parts = new Map<string, Place>();
  const columns = new Set<number>();
  for (const child of list.children) {
    if (child instanceof HTMLElement && child.dataset.key !== undefined) {
      // Where it stands, whatever motion it's in.
      const { offsetLeft: x, offsetTop: y } = child;
      parts.set(child.dataset.key, { element: child, x, y });
      columns.add(x);
    }
  }
  return { parts, width: list.clientWidth, columns: columns.size };
}

/** Whether any of `element` is in sight. One that isn't needn't travel. */
function inSight(element: HTMLElement): boolean {
  const { top, bottom } = element.getBoundingClientRect();
  return bottom > -200 && top < window.innerHeight + 200;
}

function lay(ghost: HTMLElement, list: HTMLElement, { x, y }: Place, size: [number, number]) {
  makeGhost(ghost);
  Object.assign(ghost.style, {
    position: "absolute",
    margin: "0",
    left: `${x}px`,
    top: `${y}px`,
    width: `${size[0]}px`,
    height: `${size[1]}px`,
  });
  list.append(ghost);
  leave(ghost);
}

/** Moves the parts of `list` from where `before` has them to where they stand. */
function settle(
  list: HTMLElement,
  before: Kept,
  now: Kept,
  sizes: ReadonlyMap<string, [number, number]>,
) {
  const gone = [...before.parts].filter(([key]) => !now.parts.has(key));
  const come = [...now.parts].filter(([key]) => !before.parts.has(key));
  const another = gone.length + come.length > MOST;
  let manner: Manner | null = null;
  // Another width moves everything at once, step by step: only a change of the columns is a jump.
  if (before.width === now.width || before.columns !== now.columns) {
    for (const [key, place] of now.parts) {
      const was = before.parts.get(key);
      if (was === undefined || was.element !== place.element || another) {
        continue;
      }
      const [x, y] = [was.x - place.x, was.y - place.y];
      if ((x !== 0 || y !== 0) && inSight(place.element)) {
        const seen = offsetOf(place.element);
        manner ??= mannerOf(list, "move");
        travel(place.element, x + seen.x, y + seen.y, manner);
      }
    }
  }
  for (const [, { element }] of come) {
    if (inSight(element)) {
      arrive(element);
    }
  }
  if (!another) {
    for (const [key, place] of gone) {
      // React moved it elsewhere, or this list is on its way out itself.
      if (!place.element.isConnected && list.isConnected) {
        lay(place.element, list, place, sizes.get(key) ?? [0, 0]);
      }
    }
  }
}

/** `list` moves its parts. It returns nothing: the parts are found by their `data-key`. */
export function useMoves(list: RefObject<HTMLElement | null>) {
  const kept = useRef<Kept | null>(null);
  // An element that's gone has no size any more, so each one's is kept while it stands.
  const sizes = useRef(new Map<string, [number, number]>());
  const update = useRef(() => {});
  update.current = () => {
    const element = list.current;
    if (element === null) {
      kept.current = null;
      return;
    }
    const before = kept.current;
    const now = measure(element);
    kept.current = now;
    if (before !== null) {
      settle(element, before, now, sizes.current);
    }
    sizes.current = new Map(
      [...now.parts].map(([key, { element: part }]) => [
        key,
        [part.offsetWidth, part.offsetHeight],
      ]),
    );
  };
  // After every change of React's, before it's painted.
  useLayoutEffect(() => update.current());
  // And after any other: a width that changes, or a part that grew by itself.
  useEffect(() => {
    const element = list.current;
    if (element === null) {
      return;
    }
    const watch = new ResizeObserver(() => update.current());
    watch.observe(element);
    return () => watch.disconnect();
  }, [list]);
}
