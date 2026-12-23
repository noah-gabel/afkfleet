// A wheel of numbers that goes round: a hand drags it, a scroll or a key turns it, and it comes to rest on
// a number with the motion style's own spring. Whatever happens to it on its way starts from where it
// is and as fast as it goes, so it can be caught, thrown again or sent elsewhere at any time.
import { type RefObject, useCallback, useEffect, useLayoutEffect, useRef } from "react";
import { driveNumber, isMoving } from "./engine";
import { mannerOf } from "./styles";

/** A row's height, in pixels, and how many are drawn: one more on each side than can be seen. */
export const ROW = 30;
export const ROWS = 7;
/** How far a thrown wheel goes on, as the time it would keep its speed, in milliseconds. */
const GLIDE = 170;
/** A hand that rested this long before it let go doesn't throw. */
const RESTED = 80;

const around = (value: number, size: number) => ((value % size) + size) % size;

export interface Wheel {
  /** Turns it by `rows` from where it's going. */
  turn: (rows: number) => void;
  /** Sends it to `value`, the shorter way round. */
  goTo: (value: number) => void;
  /** The number it's going to, or stands on. */
  aim: () => number;
  /** A hand takes it, `y` down the page: it stops where it is. Says whether it was still going. */
  take: (y: number) => boolean;
  /** The hand moves. */
  drag: (y: number) => void;
  /** The hand lets go, with its speed. Says how far it was dragged in all, in pixels. */
  letGo: () => number;
}

/**
 * The wheel in `box`, whose children are its rows, with the numbers from 0 to `size` − 1. `value` is
 * where it stands at first and whenever that's changed from outside; `onAim` hears every new number it's
 * sent to, before it's there.
 */
export function useWheel(
  box: RefObject<HTMLElement | null>,
  { size, value, onAim }: { size: number; value: number; onAim: (value: number) => void },
): Wheel {
  /** In rows, and counted on past the end: 25 is 1 o'clock, and the next one after 24. */
  const at = useRef({ now: value, to: value });
  const way = useRef<object>({});
  const hand = useRef<{ from: number; y: number; last: [y: number, when: number][] } | null>(null);
  const listener = useRef(onAim);
  listener.current = onAim;

  const write = useCallback(
    (now: number) => {
      at.current.now = now;
      const first = Math.round(now) - Math.floor(ROWS / 2);
      for (const [index, row] of [...(box.current?.children ?? [])].entries()) {
        if (row instanceof HTMLElement && row.dataset.row !== undefined) {
          const place = first + index;
          const text = String(around(place, size)).padStart(2, "0");
          if (row.textContent !== text) {
            row.textContent = text;
          }
          const off = place - now;
          const far = Math.min(1, Math.abs(off) / (ROWS / 2 - 0.4));
          row.style.transform = `translateY(${(off * ROW).toFixed(2)}px) scale(${(1 - far * 0.16).toFixed(3)})`;
          row.style.opacity = (1 - far * 0.85).toFixed(3);
        }
      }
    },
    [box, size],
  );

  /** Off to the row `to`, with a push of `speed` rows per millisecond. */
  const send = useCallback(
    (to: number, speed = 0) => {
      const element = box.current;
      at.current.to = to;
      if (element === null) {
        return;
      }
      const manner = mannerOf(element);
      const { now } = at.current;
      if (manner.reduced) {
        way.current = {};
        write(to);
        return;
      }
      const owner = way.current;
      driveNumber(
        owner,
        {
          from: now,
          to,
          ...(speed === 0 ? {} : { push: speed }),
          spring: manner.spring("go", 1.15, Math.abs(to - now) * ROW),
          near: 0.004,
        },
        (next) => {
          // A hand that took it meanwhile has another way.
          if (way.current === owner) {
            write(next);
          }
        },
      );
    },
    [box, write],
  );

  const aim = useCallback(() => around(at.current.to, size), [size]);

  const goTo = useCallback(
    (next: number) => {
      const from = at.current.to;
      const off = around(next - from, size);
      const to = from + (off > size / 2 ? off - size : off);
      if (to !== from || Math.abs(at.current.now - to) > 0.01) {
        send(to);
      }
      listener.current(around(to, size));
    },
    [send, size],
  );

  // As it stands before the first picture, and wherever something else puts it later.
  useLayoutEffect(() => write(at.current.now), [write]);
  useEffect(() => {
    if (value !== around(at.current.to, size) && hand.current === null) {
      const off = around(value - at.current.to, size);
      send(at.current.to + (off > size / 2 ? off - size : off));
    }
  }, [value, size, send]);

  return {
    aim,
    goTo,
    turn: useCallback(
      (rows) => {
        send(at.current.to + rows);
        listener.current(around(at.current.to, size));
      },
      [send, size],
    ),
    take: useCallback((y) => {
      const goes = isMoving(way.current);
      way.current = {};
      // From where it was last drawn, not where it would be by now: that's what the hand took.
      const { now, to } = at.current;
      hand.current = { from: now, y, last: [[y, performance.now()]] };
      return goes && Math.abs(to - now) > 0.1;
    }, []),
    drag: useCallback(
      (y) => {
        if (hand.current !== null) {
          const when = performance.now();
          hand.current.last = [
            ...hand.current.last.filter(([, then]) => when - then < RESTED),
            [y, when],
          ];
          write(hand.current.from + (hand.current.y - y) / ROW);
        }
      },
      [write],
    ),
    letGo: useCallback(() => {
      const held = hand.current;
      hand.current = null;
      if (held === null) {
        return 0;
      }
      const recent = held.last.filter(([, then]) => performance.now() - then < RESTED);
      const [first, last] = [recent[0], recent.at(-1)];
      const time = first === undefined || last === undefined ? 0 : last[1] - first[1];
      const speed =
        first === undefined || last === undefined || time < 8
          ? 0
          : (first[0] - last[0]) / ROW / time;
      const moved = Math.abs((held.last.at(-1)?.[0] ?? held.y) - held.y);
      send(Math.round(at.current.now + speed * GLIDE), speed);
      listener.current(around(at.current.to, size));
      return moved;
    }, [send, size]),
  };
}
