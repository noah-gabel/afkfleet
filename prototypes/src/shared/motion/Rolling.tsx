// A number that changes where it stands: a balance, a counter. It counts to its new value, in a style
// where things travel; in the others, or with less motion, the new number takes the old one's place. A
// value that comes while it counts is taken from where the number is, with its speed.
import { useLayoutEffect, useRef } from "react";
import { arrive, leaveFrom, placeOf } from "./acts";
import { driveNumber } from "./engine";
import { FOREVER, mannerOf } from "./styles";

export function Rolling({
  value,
  format,
}: {
  value: number;
  /** How the number is written, on its way too. */
  format: (value: number) => string;
}) {
  const box = useRef<HTMLSpanElement>(null);
  const face = useRef<HTMLSpanElement>(null);
  /** What's written, and the number behind it. */
  const last = useRef({ value, text: format(value) });
  const way = useRef({});
  const text = format(value);
  useLayoutEffect(() => {
    const [around, element] = [box.current, face.current];
    const before = last.current;
    last.current = { value, text };
    if (around === null || element === null || before.text === text) {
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
      // It never shows more than there is, also when it's turned around with some speed.
      const [least, most] = [Math.min(before.value, value), Math.max(before.value, value)];
      driveNumber(
        way.current,
        {
          from: before.value,
          to: value,
          spring: manner.spring("go", 1.3, FOREVER),
          near: (most - least) / 500,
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
