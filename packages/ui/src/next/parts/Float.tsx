// A small thing that opens beside a control and floats over the page: a menu's list, the words of a "?".
// It stands where it is in the code, so Tab and a screen reader go on into it, but fixed to the window, so no
// list and no sheet cuts it off. A press or the focus elsewhere, a scroll and Escape close it.
import { type ReactNode, type RefObject, useEffect, useLayoutEffect, useRef } from "react";

import { open } from "../motion/open";
import { cx } from "./cx";

/** How far it stays from the window's edges, and from its control, in pixels. */
const EDGE = 12;
const GAP = 6;

export type Align = "left" | "middle" | "right";

/** Puts `float` under `control`, or over it where there's no room, and never past the window's edge. */
function place(float: HTMLElement, control: HTMLElement, align: Align) {
  const at = control.getBoundingClientRect();
  const { offsetWidth: width, offsetHeight: height } = float;
  const left = {
    left: at.left,
    middle: at.left + at.width / 2 - width / 2,
    right: at.right - width,
  }[align];
  const below = at.bottom + GAP;
  const top = below + height + EDGE <= window.innerHeight ? below : at.top - GAP - height;
  float.style.left = `${Math.max(EDGE, Math.min(left, window.innerWidth - width - EDGE))}px`;
  float.style.top = `${Math.max(EDGE, top)}px`;
}

export function Float({
  id,
  control,
  onClose,
  align,
  className,
  children,
}: {
  id: string;
  /** What opened it, and gets the focus back at Escape. */
  control: RefObject<HTMLElement | null>;
  onClose: () => void;
  align: Align;
  className?: string;
  children: ReactNode;
}) {
  const float = useRef<HTMLDivElement>(null);
  const latest = useRef(onClose);
  useLayoutEffect(() => {
    latest.current = onClose;
  });
  useLayoutEffect(() => {
    const [box, from] = [float.current, control.current];
    if (box === null || from === null) {
      return;
    }
    place(box, from, align);
    return open({ around: box, panel: box, shade: null, control: from });
  }, [control, align]);
  useEffect(() => {
    const close = () => latest.current();
    const holds = (box: HTMLElement | null, { target }: Event) =>
      target instanceof Node && box?.contains(target) === true;
    const onElsewhere = (event: Event) => {
      if (!holds(float.current, event) && !holds(control.current, event)) {
        close();
      }
    };
    // What scrolls by itself elsewhere, a chat, leaves it alone.
    const onScroll = ({ target }: Event) => {
      if (target instanceof Node && target.contains(control.current)) {
        close();
      }
    };
    // Before the window around it hears of it: Escape closes this alone.
    const onKey = (event: KeyboardEvent) => {
      if (event.key === "Escape" && !event.isComposing) {
        event.preventDefault();
        event.stopPropagation();
        control.current?.focus();
        close();
      }
    };
    document.addEventListener("pointerdown", onElsewhere);
    document.addEventListener("focusin", onElsewhere);
    document.addEventListener("scroll", onScroll, true);
    document.addEventListener("keydown", onKey, true);
    window.addEventListener("resize", close);
    return () => {
      document.removeEventListener("pointerdown", onElsewhere);
      document.removeEventListener("focusin", onElsewhere);
      document.removeEventListener("scroll", onScroll, true);
      document.removeEventListener("keydown", onKey, true);
      window.removeEventListener("resize", close);
    };
  }, [control]);
  return (
    <div
      ref={float}
      id={id}
      className={cx(
        "fixed z-50 max-h-[calc(100dvh-1.5rem)] overflow-y-auto surface-float text-sm font-normal",
        className,
      )}
    >
      {children}
    </div>
  );
}
