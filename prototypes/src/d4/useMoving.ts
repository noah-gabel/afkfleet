// Moving an item, by hand or by the keys. It isn't moved here: it's sent to the bot, and until the answer
// comes the item stays lifted over its goal. Then it lands (motion/useStacks.ts sees it in its new slot) or
// it goes back to where it was, so a move always ends. While something is held, what the bot does meanwhile
// changes the held stack's number and the other slots where they are, and moves nothing under the pointer
// (D2-8); a stack the bot has used up is gone from the hand too, and a line says so.
import { type RefObject, useCallback, useEffect, useLayoutEffect, useRef, useState } from "react";
import { drive, holdAt, settle } from "../shared/motion/engine";
import { mannerOf } from "../shared/motion/styles";
import { between } from "../shared/motion/useStacks";
import { cannotLie, isSame, type Move } from "../shared/world/facts";
import type { Item } from "../shared/world/types";

/** How far a pointer goes before it moves a stack: less is a press. */
const SLACK = 4;
const LIFT = 1.12;

/** The bot's page a grid is on. Option C has two: the hotbar in its band, and the whole inventory. */
const pageOf = (grid: HTMLElement | null) =>
  grid?.closest<HTMLElement>('[data-name="bot-page"]') ?? null;

interface Hand {
  stack: HTMLElement;
  name: string;
  from: number;
  /** Where the pointer took it, and where its slot was then: the page may scroll meanwhile. */
  start: { x: number; y: number };
  cell: { x: number; y: number };
  last: { x: number; y: number; at: number };
  speed: { x: number; y: number };
  isMoving: boolean;
}

export interface Moving {
  /** The slot whose item was taken by the keys or by "Move it", and waits for its goal. */
  lifted: number | null;
  lift: (from: number) => void;
  /** The lifted one goes over the slot `at`. */
  over: (at: number) => void;
  /** The lifted one is put into the slot `at`. */
  put: (at: number) => void;
  /** The lifted one goes back. */
  leave: () => void;
}

export function useMoving(
  grid: RefObject<HTMLElement | null>,
  {
    slots,
    can,
    move,
    said,
    onTake,
    onSend,
    onFail,
  }: {
    slots: readonly (Item | null)[];
    /** Whether the person can move anything now. */
    can: boolean;
    /** The move that's on its way. */
    move: Move | null;
    /** Another number once a move has ended. */
    said: number | null;
    /** The pointer has taken one. */
    onTake: () => void;
    onSend: (from: number, to: number) => void;
    /** It went back before anything was sent, and why. */
    onFail: (text: string) => void;
  },
): Moving {
  const [lifted, setLifted] = useState<number | null>(null);
  const hand = useRef<Hand | null>(null);
  /** The stack that's over its goal, by the keys or on its way. */
  const carried = useRef<{ stack: HTMLElement; name: string } | null>(null);
  const now = useRef({ slots, can, move, onTake, onSend, onFail });
  now.current = { slots, can, move, onTake, onSend, onFail };

  const cellAt = useCallback(
    (at: number) => grid.current?.querySelector<HTMLElement>(`[data-cell="${at}"]`) ?? null,
    [grid],
  );
  const stackAt = useCallback(
    (at: number) =>
      cellAt(at)?.querySelector<HTMLElement>(":scope > button > [data-stack]") ?? null,
    [cellAt],
  );

  const raise = useCallback((stack: HTMLElement) => {
    stack.dataset.held = "";
    stack.style.zIndex = "2";
    const manner = mannerOf(stack);
    if (!manner.reduced && manner.id === "2") {
      const lift = { to: LIFT, spring: manner.spring("go", 0.6) };
      drive(stack, { scaleX: lift, scaleY: lift });
    }
  }, []);
  const putBack = useCallback((stack: HTMLElement) => {
    delete stack.dataset.held;
    delete stack.dataset.into;
    // In another slot by now, or gone: then it isn't this one's to move.
    if (stack.isConnected && stack.dataset.moved === undefined) {
      settle(
        stack,
        () => mannerOf(stack).spring("go"),
        () => {
          stack.style.zIndex = "";
        },
      );
    }
  }, []);
  /** Brings `stack`, whose slot is `from`, over the slot `to`, and holds it there. */
  const carry = useCallback(
    (stack: HTMLElement, from: number, to: number) => {
      const [home, goal] = [cellAt(from), cellAt(to)];
      if (home === null || goal === null) {
        return;
      }
      const way = between(goal.getBoundingClientRect(), home.getBoundingClientRect());
      const manner = mannerOf(stack);
      if (manner.reduced) {
        // Nothing travels: it's just there.
        holdAt(stack, { value: way.x, speed: 0 }, { value: way.y, speed: 0 });
        return;
      }
      const spring = manner.spring("go", 0.8, Math.hypot(way.x, way.y));
      drive(stack, { x: { to: way.x, spring }, y: { to: way.y, spring } });
    },
    [cellAt],
  );
  /** Marks the slot it would go to; `its` is that slot, where it's in another grid of the page. */
  const markGoal = useCallback(
    (at: number | null, from = -1, its: HTMLElement | null = null) => {
      const cell = at === null || at === from ? null : (its ?? cellAt(at));
      for (const one of pageOf(grid.current)?.querySelectorAll<HTMLElement>("[data-goal]") ?? []) {
        if (one !== cell) {
          delete one.dataset.goal;
        }
      }
      if (cell !== null && at !== null) {
        cell.dataset.goal = cannotLie(now.current.slots, from, at) === null ? "yes" : "no";
      }
    },
    [grid, cellAt],
  );

  /** Sends what lies in `from` to `to`, if it can lie there; `stack` goes back if not. */
  const send = useCallback(
    (stack: HTMLElement, name: string, from: number, to: number) => {
      const cannot = cannotLie(now.current.slots, from, to);
      if (cannot !== null) {
        putBack(stack);
        now.current.onFail(cannot);
        return;
      }
      if (isSame(now.current.slots[from], now.current.slots[to])) {
        stack.dataset.into = "";
      }
      if (cellAt(to) === null) {
        // Its goal is in the page's other grid, which shows it on its way.
        putBack(stack);
      } else {
        carried.current = { stack, name };
        carry(stack, from, to);
      }
      now.current.onSend(from, to);
    },
    [carry, putBack, cellAt],
  );

  // A move that's on its way holds its item over the goal, also in a grid it wasn't sent from.
  const from = move?.from;
  const to = move?.to;
  useLayoutEffect(() => {
    if (from === undefined || to === undefined) {
      return;
    }
    const stack = stackAt(from);
    if (stack === null || cellAt(to) === null) {
      return;
    }
    raise(stack);
    carry(stack, from, to);
    return () => {
      // In its new slot, or back: useStacks ran before this and has taken over what moved.
      requestAnimationFrame(() => putBack(stack));
    };
  }, [from, to, stackAt, cellAt, raise, carry, putBack]);

  // Refused before it was on its way.
  // biome-ignore lint/correctness/useExhaustiveDependencies: another answer is the reason
  useEffect(() => {
    const held = carried.current;
    if (held !== null && now.current.move === null) {
      carried.current = null;
      putBack(held.stack);
    }
  }, [said, putBack]);

  // What the hand or the keys have is used up, or something else lies there now.
  useLayoutEffect(() => {
    const held = hand.current;
    if (held !== null && !held.stack.isConnected) {
      hand.current = null;
      markGoal(null);
      if (held.isMoving) {
        now.current.onFail(`${held.name} isn't in that slot any more. Nothing moved.`);
      }
    }
    if (lifted !== null && slots[lifted] == null) {
      setLifted(null);
      markGoal(null);
      now.current.onFail("That slot is empty by now. Nothing moved.");
    }
  }, [slots, lifted, markGoal]);

  const leave = useCallback(() => {
    if (lifted !== null) {
      const stack = stackAt(lifted);
      if (stack !== null) {
        putBack(stack);
      }
      markGoal(null);
      setLifted(null);
    }
  }, [lifted, stackAt, putBack, markGoal]);

  useLayoutEffect(() => {
    const element = grid.current;
    if (element === null || !can) {
      return;
    }
    const down = (event: PointerEvent) => {
      const cell =
        event.target instanceof Element ? event.target.closest<HTMLElement>("[data-cell]") : null;
      const stack = cell?.querySelector<HTMLElement>(":scope > button > [data-stack]");
      if (event.button !== 0 || cell === null || stack == null || now.current.move !== null) {
        return;
      }
      const { left, top } = cell.getBoundingClientRect();
      hand.current = {
        stack,
        name: stack.dataset.stack ?? "",
        from: Number(cell.dataset.cell),
        start: { x: event.clientX, y: event.clientY },
        cell: { x: left, y: top },
        last: { x: event.clientX, y: event.clientY, at: event.timeStamp },
        speed: { x: 0, y: 0 },
        isMoving: false,
      };
    };
    const targetAt = (x: number, y: number) =>
      [...(pageOf(element) ?? element).querySelectorAll<HTMLElement>("[data-cell]")].find(
        (cell) => {
          const { left, right, top, bottom } = cell.getBoundingClientRect();
          return (
            x >= left && x < right && y >= top && y < bottom && cell.closest("[inert]") === null
          );
        },
      );
    /** Under the pointer, wherever its slot has gone since. */
    const follow = (held: Hand) => {
      const { left = held.cell.x, top = held.cell.y } =
        cellAt(held.from)?.getBoundingClientRect() ?? {};
      holdAt(
        held.stack,
        { value: held.last.x - held.start.x - (left - held.cell.x), speed: held.speed.x },
        { value: held.last.y - held.start.y - (top - held.cell.y), speed: held.speed.y },
      );
    };
    const go = (event: PointerEvent) => {
      const held = hand.current;
      if (held === null) {
        return;
      }
      if ((event.buttons & 1) === 0) {
        // Let go where the page didn't hear of it, such as outside the window.
        up(event);
        return;
      }
      if (!held.isMoving) {
        if (Math.hypot(event.clientX - held.start.x, event.clientY - held.start.y) < SLACK) {
          return;
        }
        held.isMoving = true;
        raise(held.stack);
        element.setPointerCapture(event.pointerId);
        now.current.onTake();
      }
      const time = event.timeStamp - held.last.at;
      if (time > 0) {
        // The last few moves count, the newest the most.
        held.speed = {
          x: held.speed.x * 0.4 + ((event.clientX - held.last.x) / time) * 0.6,
          y: held.speed.y * 0.4 + ((event.clientY - held.last.y) / time) * 0.6,
        };
      }
      held.last = { x: event.clientX, y: event.clientY, at: event.timeStamp };
      follow(held);
      const over = targetAt(event.clientX, event.clientY);
      markGoal(over === undefined ? null : Number(over.dataset.cell), held.from, over);
    };
    const up = (event: PointerEvent) => {
      const held = hand.current;
      if (held === null) {
        return;
      }
      hand.current = null;
      if (!held.isMoving) {
        return;
      }
      markGoal(null);
      const goal = targetAt(event.clientX, event.clientY);
      const at = goal === undefined ? held.from : Number(goal.dataset.cell);
      if (event.type !== "pointerup" || at === held.from) {
        putBack(held.stack);
        return;
      }
      send(held.stack, held.name, held.from, at);
    };
    const scrolled = () => {
      if (hand.current?.isMoving === true) {
        follow(hand.current);
      }
    };
    element.addEventListener("pointerdown", down);
    // On the window: a quick hand has left the grid before the first move is told.
    window.addEventListener("pointermove", go);
    window.addEventListener("pointerup", up);
    window.addEventListener("pointercancel", up);
    window.addEventListener("scroll", scrolled, true);
    return () => {
      element.removeEventListener("pointerdown", down);
      window.removeEventListener("pointermove", go);
      window.removeEventListener("pointerup", up);
      window.removeEventListener("pointercancel", up);
      window.removeEventListener("scroll", scrolled, true);
    };
  }, [grid, can, cellAt, raise, putBack, markGoal, send]);

  return {
    lifted,
    lift: (at) => {
      const stack = stackAt(at);
      if (stack !== null && can && move === null) {
        raise(stack);
        setLifted(at);
      }
    },
    over: (at) => {
      const stack = lifted === null ? null : stackAt(lifted);
      if (stack !== null && lifted !== null) {
        carry(stack, lifted, at);
        markGoal(at, lifted);
      }
    },
    put: (at) => {
      if (lifted === null) {
        return;
      }
      const stack = stackAt(lifted);
      markGoal(null);
      setLifted(null);
      if (stack === null) {
        return;
      }
      if (at === lifted) {
        putBack(stack);
      } else {
        send(stack, stack.dataset.stack ?? "", lifted, at);
      }
    },
    leave,
  };
}
