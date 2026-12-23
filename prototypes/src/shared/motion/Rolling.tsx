// A number that changes where it stands: a balance, a counter. After something the person did it counts to
// its new value, in a style where things travel; in the others, or with less motion, the new number takes
// the old one's place. What changes by itself is simply there (D2-8). A value that comes while it counts
// is taken from where the number is, with its speed.
import { useLayoutEffect, useRef } from "react";
import { arrive, leaveFrom, placeOf } from "./acts";
import { driveNumber, isMoving, seen } from "./engine";
import { FOREVER, mannerOf } from "./styles";

export function Rolling({
  value,
  own,
  format,
}: {
  value: number;
  /** Whether this value came of something the person did. */
  own: boolean;
  /** How the number is written, on its way too. */
  format: (value: number) => string;
}) {
  const box = useRef<HTMLSpanElement>(null);
  const face = useRef<HTMLSpanElement>(null);
  /** What's written, and the number behind it. */
  const last = useRef({ value, text: format(value) });
  const way = useRef({});
  const isOwn = useRef(own);
  isOwn.current = own;
  const text = format(value);
  useLayoutEffect(() => {
    const [around, element] = [box.current, face.current];
    const before = last.current;
    last.current = { value, text };
    if (around === null || element === null || before.text === text) {
      return;
    }
    const isCounting = isMoving(way.current);
    if (!isOwn.current && !isCounting) {
      return;
    }
    const manner = mannerOf(element);
    const write = (now: string) => {
      // Between two whole numbers there's nothing to lay out again.
      if (element.textContent !== now) {
        element.textContent = now;
      }
    };
    if (manner.id !== "3" && !manner.reduced) {
      // It never shows more than there is, also when it's turned around with some speed. From where it's
      // seen: a second change in the same direction finds it still on its way to the first.
      const from = isCounting ? seen(way.current, "number").value : before.value;
      const [least, most] = [Math.min(from, value), Math.max(from, value)];
      driveNumber(
        way.current,
        {
          from,
          to: value,
          spring: manner.spring("go", 1.3, FOREVER),
          near: Math.max(1, most - least) / 500,
        },
        (now) => write(format(Math.min(most, Math.max(least, now)))),
      );
      return;
    }
    const old = element.cloneNode(true) as HTMLElement;
    old.textContent = before.text;
    leaveFrom(old, around, before.text, placeOf(element), { what: "word" });
    arrive(element, { what: "word", key: text });
  }, [value, text, format]);
  return (
    <span ref={box} className="relative inline-block">
      <span ref={face} className="inline-block whitespace-nowrap">
        {text}
      </span>
    </span>
  );
}
