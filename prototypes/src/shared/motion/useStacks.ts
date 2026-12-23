// How stacks of items come into a bot's slots, change them and leave. A slot is a `data-cell` with its
// number and keeps standing; what lies in it is a `data-stack`.
import { type RefCallback, type RefObject, useCallback, useLayoutEffect, useRef } from "react";
import type { Item } from "../world/types";
import { leaveBehind, mannerOf, play, travel } from "./play";

type Slots = readonly (Item | null)[];

/** A stack that goes is seen leaving from its slot, unless it only changed it. */
export function useStackLeaving(): RefCallback<HTMLElement> {
  return useCallback((element: HTMLElement | null) => {
    if (element === null) {
      return;
    }
    const cell = element.closest("[data-cell]");
    return () => leaveBehind(element, cell);
  }, []);
}

/** The slot `item` lay in before and no longer does, of those nobody took yet. */
function cameFrom(item: Item, before: Slots, now: Slots, taken: ReadonlySet<number>): number {
  return before.findIndex(
    (was, at) =>
      was !== null &&
      was.name === item.name &&
      was.count === item.count &&
      now[at]?.name !== item.name &&
      !taken.has(at),
  );
}

/** Lets what changed in `slots` be seen in the cells of `grid`. */
export function useStacks(grid: RefObject<HTMLElement | null>, slots: Slots) {
  const known = useRef<Slots | null>(null);
  // The stacks on the page, kept to tell one that moved from one that's gone.
  const stacks = useRef(new Map<number, HTMLElement>());
  useLayoutEffect(() => {
    const before = known.current;
    known.current = slots;
    const old = stacks.current;
    const now = new Map<number, HTMLElement>();
    for (const cell of grid.current?.querySelectorAll<HTMLElement>("[data-cell]") ?? []) {
      const stack = cell.querySelector<HTMLElement>(":scope > button > [data-stack]");
      if (stack !== null) {
        now.set(Number(cell.dataset.cell), stack);
      }
    }
    stacks.current = now;
    if (before === null || before === slots) {
      return;
    }
    const taken = new Set<number>();
    for (const [at, item] of slots.entries()) {
      const stack = now.get(at);
      if (item === null || stack === undefined || before[at]?.name === item.name) {
        continue;
      }
      const from = cameFrom(item, before, slots, taken);
      const cell = grid.current?.querySelector(`[data-cell="${from}"]`);
      if (cell == null) {
        const manner = mannerOf(stack, "arrive");
        play(
          stack,
          "arrive",
          manner.reduced
            ? [{ opacity: 0 }, { opacity: 1 }]
            : [
                { opacity: 0, transform: "translateY(-90%) scale(0.85)" },
                { opacity: 1, offset: 0.5 },
                { opacity: 1, transform: "none" },
              ],
          manner,
        );
        continue;
      }
      taken.add(from);
      const gone = old.get(from);
      if (gone !== undefined) {
        gone.dataset.moved = "";
      }
      const [was, is] = [cell.getBoundingClientRect(), stack.getBoundingClientRect()];
      travel(stack, was.left - is.left, was.top - is.top, mannerOf(stack, "move"));
    }
  }, [grid, slots]);
}
