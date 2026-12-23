// A control's words that turn into others in the same place: what it does, then that it's doing it, then
// what came of it. The old words go, the control changes its width for the new ones, and these come a
// moment later. The width is a stretch of the whole control in which its words keep their form, so
// nothing is laid out again on the way.
import { type ReactNode, type RefObject, useLayoutEffect, useRef } from "react";
import { cx } from "../ui";
import { arrive, leaveBehind } from "./acts";
import { displace, drive, isMoving, keepForm } from "./engine";
import { mannerOf } from "./styles";

/** The new words come this long after the old ones began to go. */
const WORDS_AFTER = 55;

export function Become({
  as,
  back = false,
  className,
  children,
}: {
  /** Which of its faces it shows. Another one is another state; the same one only changes its text. */
  as: string;
  /** This face is one it had before, and was sent back to: it comes from the other side. */
  back?: boolean;
  className?: string;
  children: ReactNode;
}) {
  const box = useRef<HTMLSpanElement>(null);
  /** Read by the words that go: they leave on the way the new ones come. */
  const isBack = useRef(back);
  isBack.current = back;
  /** Where its control stood, and how wide it was. */
  const stood = useRef<{ left: number; width: number } | null>(null);
  useLayoutEffect(() => {
    const words = box.current;
    const control = words?.closest<HTMLElement>("button");
    if (words === null || control == null) {
      return;
    }
    const before = stood.current;
    const now = { left: control.offsetLeft, width: control.offsetWidth };
    stood.current = now;
    if (before === null || before.width === now.width || now.width === 0) {
      return;
    }
    const manner = mannerOf(control);
    if (manner.reduced) {
      return;
    }
    control.style.transformOrigin = "left center";
    displace(control, { x: before.left - now.left, wide: before.width / now.width });
    keepForm(control, words, "own");
    const room = { spring: manner.spring("room") };
    drive(control, { x: room, scaleX: room });
  });
  return (
    <span ref={box} className="relative inline-flex justify-center">
      <Face key={as} face={as} back={isBack} className={className}>
        {children}
      </Face>
    </span>
  );
}

function Face({
  face,
  back,
  className,
  children,
}: {
  face: string;
  back: RefObject<boolean>;
  className?: string | undefined;
  children: ReactNode;
}) {
  const words = useRef<HTMLSpanElement>(null);
  useLayoutEffect(() => {
    const element = words.current;
    const parent = element?.parentElement;
    if (element === null || parent == null) {
      return;
    }
    // The first face is simply there; one that takes another's place arrives.
    if (parent.dataset.shown !== undefined) {
      const wait = isMoving(element) ? 0 : WORDS_AFTER;
      arrive(element, { what: "word", key: face, wait, way: { x: 0, y: back.current ? -14 : 14 } });
    }
    parent.dataset.shown = "";
    return () =>
      leaveBehind(element, { what: "word", key: face, way: { x: 0, y: back.current ? 14 : -14 } });
  }, [face, back]);
  return (
    <span
      ref={words}
      className={cx("inline-flex items-center gap-1.5 whitespace-nowrap", className)}
    >
      {children}
    </span>
  );
}
