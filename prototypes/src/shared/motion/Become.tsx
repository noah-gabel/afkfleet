// A control's words that turn into others in the same place: what it does, then that it's doing it, then
// what came of it. The old words fade out over the new ones, and the control grows or shrinks to them.
import { type ReactNode, useLayoutEffect, useRef } from "react";
import { cx } from "../ui";
import { arrive, isPlaying, leaveBehind, mannerOf, play, stop } from "./play";

const widthOf = (element: Element) => Number.parseFloat(getComputedStyle(element).width);

export function Become({
  as,
  className,
  children,
}: {
  /** Which of its faces it shows. Another one is another state; the same one only changes its text. */
  as: string;
  className?: string;
  children: ReactNode;
}) {
  const box = useRef<HTMLSpanElement>(null);
  /** How wide its words were, once they stood still. */
  const width = useRef<number | null>(null);
  const face = useRef(as);
  useLayoutEffect(() => {
    const element = box.current;
    if (element === null) {
      return;
    }
    const seen = widthOf(element);
    if (face.current === as) {
      // Only its text changed, or nothing did.
      if (!isPlaying(element, "become")) {
        width.current = seen;
      }
      return;
    }
    face.current = as;
    // On its way it's as wide as it's seen; otherwise what's measured now are the new words already.
    const from = stop(element, "become") ? seen : (width.current ?? seen);
    const to = widthOf(element);
    width.current = to;
    const manner = mannerOf(element, "move");
    if (!manner.reduced && from !== to) {
      play(element, "become", [{ width: `${from}px` }, { width: `${to}px` }], manner);
    }
  });
  return (
    <span ref={box} className="relative inline-flex justify-center">
      <Face key={as} className={className}>
        {children}
      </Face>
    </span>
  );
}

function Face({ className, children }: { className?: string | undefined; children: ReactNode }) {
  const face = useRef<HTMLSpanElement>(null);
  useLayoutEffect(() => {
    const element = face.current;
    const parent = element?.parentElement;
    if (element === null || parent == null) {
      return;
    }
    // The first face is simply there; one that takes another's place arrives.
    if (parent.dataset.shown !== undefined) {
      arrive(element, mannerOf(element, "arrive"));
    }
    parent.dataset.shown = "";
    return () => leaveBehind(element);
  }, []);
  return (
    <span
      ref={face}
      className={cx("inline-flex items-center gap-1.5 whitespace-nowrap", className)}
    >
      {children}
    </span>
  );
}
