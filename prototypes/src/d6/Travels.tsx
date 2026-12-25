// The name on its way between two pages of the door (D6): large on the first screen, small over the others.
// Each page is put on the screen anew, so what leaves says where it stood, and the next one goes on from there,
// with its speed. Between two pages where it stands at the same place nothing moves.
import { createContext, type ReactNode, useContext, useLayoutEffect, useRef } from "react";
import { displace, drive, handOver, seen } from "../shared/motion/engine";
import { mannerOf } from "../shared/motion/styles";

/** One that left, and the middle and the size of its place, without any motion it was in. */
interface Left {
  element: HTMLElement;
  x: number;
  y: number;
  width: number;
  height: number;
  at: number;
}

/** What left, by its name. */
export const TravelsContext = createContext<Map<string, Left>>(new Map());

/** What left longer ago than this, in milliseconds, was on another screen. */
const SAME_MOMENT = 200;

function placeOf(element: HTMLElement): Left {
  const { left, top, width, height } = element.getBoundingClientRect();
  return {
    element,
    x: left + width / 2 - seen(element, "x").value,
    y: top + height / 2 - seen(element, "y").value,
    width: element.offsetWidth,
    height: element.offsetHeight,
    at: performance.now(),
  };
}

export function Travels({ name, children }: { name: string; children: ReactNode }) {
  const all = useContext(TravelsContext);
  const box = useRef<HTMLSpanElement>(null);
  useLayoutEffect(() => {
    const element = box.current;
    if (element === null) {
      return;
    }
    const before = all.get(name);
    all.delete(name);
    const now = placeOf(element);
    const isThere = now.width > 0 && before !== undefined && before.width > 0;
    if (isThere && before.element !== element && now.at - before.at < SAME_MOMENT) {
      const way = { x: before.x - now.x, y: before.y - now.y };
      const manner = mannerOf(element);
      const isElsewhere = Math.hypot(way.x, way.y) > 1 || Math.abs(before.width - now.width) > 1;
      if (isElsewhere && !manner.reduced) {
        handOver(before.element, element, way.x, way.y);
        displace(element, { wide: before.width / now.width, tall: before.height / now.height });
        const goal = { spring: manner.spring("go", 2, Math.hypot(way.x, way.y)) };
        drive(element, { x: goal, y: goal, scaleX: goal, scaleY: goal });
      }
    }
    return () => {
      all.set(name, placeOf(element));
    };
  }, [all, name]);
  return (
    <span ref={box} data-motion={`brand-${name}`} className="relative z-10 inline-flex">
      {children}
    </span>
  );
}
