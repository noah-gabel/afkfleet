// How stacks of items come into a bot's slots, change them and leave, and how a person moves one by hand.
// A slot is a `data-cell` with its number and keeps standing; what lies in it is a `data-stack`.
import { type RefCallback, type RefObject, useCallback, useLayoutEffect, useRef } from "react";
import type { Item } from "../world/types";
import { arrive, capped, leaveBehind, light, type Way } from "./acts";
import { drive, handOver, holdAt, isMoving, settle } from "./engine";
import { mannerOf } from "./styles";

type Slots = readonly (Item | null)[];

/** Several that go at once go one after the other. */
const ONE_BY_ONE = 28;
let going = 0;

const centre = ({ left, top, width, height }: DOMRect): Way => ({
  x: left + width / 2,
  y: top + height / 2,
});
export const between = (from: DOMRect, to: DOMRect): Way => {
  const [one, other] = [centre(from), centre(to)];
  return { x: one.x - other.x, y: one.y - other.y };
};

/** A stack that goes is seen leaving from its slot, unless it only changed it. */
export function useStackLeaving(name: string): RefCallback<HTMLElement> {
  return useCallback(
    (element: HTMLElement | null) => {
      if (element === null) {
        return;
      }
      const cell = element.closest("[data-cell]");
      return () => {
        if (going === 0) {
          setTimeout(() => {
            going = 0;
          });
        }
        leaveBehind(element, {
          into: cell,
          key: name,
          what: "item",
          way: { x: 0, y: -16 },
          wait: Math.min(4, going) * ONE_BY_ONE,
        });
        going += 1;
      };
    },
    [name],
  );
}

/** The slot `item` lay in before and no longer does, of those nobody took yet. */
function cameFrom(item: Item, before: Slots, now: Slots, taken: ReadonlySet<number>): number {
  return before.findIndex(
    (was, at) =>
      was !== null &&
      was.name === item.name &&
      was.count === item.count &&
      (now[at]?.name !== item.name || now[at]?.count !== item.count) &&
      !taken.has(at),
  );
}

/** Over the others while it moves. */
function above(stack: HTMLElement) {
  stack.style.zIndex = "1";
  return () => {
    stack.style.zIndex = "";
  };
}

const HELD = "held";

/** `stack` is in another slot now; `old` is what it was in the one it left, `way` beside. */
function change(
  stack: HTMLElement,
  cell: Element,
  old: HTMLElement | undefined,
  way: Way,
  solid: boolean,
) {
  const manner = mannerOf(stack);
  const byHand = old?.dataset[HELD] !== undefined;
  if (!byHand && (manner.reduced || manner.id === "3")) {
    // It fades out there, as anything that leaves does, and in here.
    arrive(stack, { into: cell, key: stack.dataset.stack ?? "", what: "item", solid });
    light(cell);
    return;
  }
  if (old !== undefined) {
    old.dataset.moved = "";
    const wasMoving = isMoving(old);
    handOver(old, stack, way.x, way.y);
    const down = above(stack);
    if (manner.id === "2" && !byHand && !wasMoving) {
      // Picked up a little, carried over, and set down.
      const lift = { spring: manner.spring("go", 1.15), push: 0.0045 / manner.beat(1) };
      drive(stack, { scaleX: lift, scaleY: lift });
    }
    const far = Math.hypot(way.x, way.y);
    settle(
      stack,
      (channel) => (channel === "opacity" ? manner.spring("fade") : manner.spring("go", 1.05, far)),
      down,
    );
  }
}

/**
 * Lets what changed in `slots` be seen in the cells of `grid`, and a hand change them with `onMove`. `solid`:
 * a stack that comes is never seen through, where a pale one means that it isn't known (D4).
 */
export function useStacks(
  grid: RefObject<HTMLElement | null>,
  slots: Slots,
  onMove?: (from: number, to: number) => void,
  solid = false,
) {
  const known = useRef<Slots | null>(null);
  // The stacks on the page, kept to tell one that moved from one that's gone.
  const stacks = useRef(new Map<number, HTMLElement>());
  useLayoutEffect(() => {
    const before = known.current;
    known.current = slots;
    const old = stacks.current;
    const now = new Map<number, HTMLElement>();
    const cells = new Map<number, HTMLElement>();
    for (const cell of grid.current?.querySelectorAll<HTMLElement>("[data-cell]") ?? []) {
      const at = Number(cell.dataset.cell);
      cells.set(at, cell);
      const stack = cell.querySelector<HTMLElement>(":scope > button > [data-stack]");
      if (stack !== null) {
        now.set(at, stack);
      }
    }
    stacks.current = now;
    if (before === null || before === slots) {
      return;
    }
    const taken = new Set<number>();
    for (const [at, item] of slots.entries()) {
      const [stack, cell] = [now.get(at), cells.get(at)];
      if (item === null || stack === undefined || cell === undefined || old.get(at) === stack) {
        continue;
      }
      const from = cameFrom(item, before, slots, taken);
      const left = cells.get(from);
      if (left !== undefined) {
        taken.add(from);
        change(
          stack,
          cell,
          old.get(from),
          between(left.getBoundingClientRect(), cell.getBoundingClientRect()),
          solid,
        );
        continue;
      }
      // Picked up: it comes from the bot, if its picture is in sight.
      const bot = grid.current
        ?.closest("[data-stage], [data-name='bot-page']")
        ?.querySelector("[data-name='bot-head']")
        ?.getBoundingClientRect();
      const inStage = grid.current?.closest("[data-stage]") != null;
      const way =
        bot === undefined
          ? { x: 0, y: -40 }
          : capped(between(bot, cell.getBoundingClientRect()), inStage ? 400 : 90);
      const down = above(stack);
      arrive(stack, { into: cell, key: item.name, what: "item", way, solid });
      setTimeout(down, 1_000);
      if (mannerOf(stack).id === "3") {
        light(cell);
      }
    }
  }, [grid, slots, solid]);
  useDrag(grid, onMove);
}

/** How far a pointer goes before it moves a stack: less is a click. */
const SLACK = 4;

function useDrag(
  grid: RefObject<HTMLElement | null>,
  onMove: ((from: number, to: number) => void) | undefined,
) {
  const move = useRef(onMove);
  move.current = onMove;
  const canMove = onMove !== undefined;
  useLayoutEffect(() => {
    const element = grid.current;
    if (element === null || !canMove) {
      return;
    }
    let hand: {
      stack: HTMLElement;
      from: number;
      start: Way;
      last: Way & { at: number };
      speed: Way;
      isMoving: boolean;
    } | null = null;
    const down = (event: PointerEvent) => {
      const cell =
        event.target instanceof Element ? event.target.closest<HTMLElement>("[data-cell]") : null;
      const stack = cell?.querySelector<HTMLElement>(":scope > button > [data-stack]");
      if (event.button !== 0 || cell === null || stack == null) {
        return;
      }
      const start = { x: event.clientX, y: event.clientY };
      hand = {
        stack,
        from: Number(cell.dataset.cell),
        start,
        last: { ...start, at: event.timeStamp },
        speed: { x: 0, y: 0 },
        isMoving: false,
      };
    };
    const go = (event: PointerEvent) => {
      if (hand === null) {
        return;
      }
      const { stack, start, last } = hand;
      const [x, y] = [event.clientX - start.x, event.clientY - start.y];
      if (!hand.isMoving) {
        if (Math.hypot(x, y) < SLACK) {
          return;
        }
        hand.isMoving = true;
        stack.dataset[HELD] = "";
        above(stack);
        element.setPointerCapture(event.pointerId);
        const manner = mannerOf(stack);
        if (manner.id === "2" && !manner.reduced) {
          const lift = { to: 1.12, spring: manner.spring("go", 0.6) };
          drive(stack, { scaleX: lift, scaleY: lift });
        }
      }
      const time = event.timeStamp - last.at;
      if (time > 0) {
        // The last few moves count, the newest the most.
        hand.speed = {
          x: hand.speed.x * 0.4 + ((event.clientX - last.x) / time) * 0.6,
          y: hand.speed.y * 0.4 + ((event.clientY - last.y) / time) * 0.6,
        };
        hand.last = { x: event.clientX, y: event.clientY, at: event.timeStamp };
      }
      holdAt(stack, { value: x, speed: hand.speed.x }, { value: y, speed: hand.speed.y });
    };
    const up = (event: PointerEvent) => {
      const held = hand;
      hand = null;
      if (held === null || !held.isMoving) {
        return;
      }
      const target = [...element.querySelectorAll<HTMLElement>("[data-cell]")].find((cell) => {
        const { left, right, top, bottom } = cell.getBoundingClientRect();
        const { clientX: x, clientY: y } = event;
        return x >= left && x < right && y >= top && y < bottom;
      });
      const to = target === undefined ? held.from : Number(target.dataset.cell);
      if (event.type === "pointerup" && to !== held.from) {
        move.current?.(held.from, to);
      }
      // Still the same stack once React is done: it goes back to its own slot.
      requestAnimationFrame(() => {
        const { stack } = held;
        delete stack.dataset[HELD];
        if (stack.isConnected && stack.dataset.moved === undefined) {
          settle(
            stack,
            () => mannerOf(stack).spring("go"),
            () => {
              stack.style.zIndex = "";
            },
          );
        }
      });
    };
    element.addEventListener("pointerdown", down);
    element.addEventListener("pointermove", go);
    element.addEventListener("pointerup", up);
    element.addEventListener("pointercancel", up);
    return () => {
      element.removeEventListener("pointerdown", down);
      element.removeEventListener("pointermove", go);
      element.removeEventListener("pointerup", up);
      element.removeEventListener("pointercancel", up);
    };
  }, [grid, canMove]);
}
