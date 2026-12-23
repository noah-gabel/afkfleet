// The column's fold: one number from 0, folded, to 1, open, that goes on a spring like everything else
// and that the column's width, its names and its marks are worked out from (`--fold`, tokens.css). The
// page beside it is laid out once, for the width it ends with, and only moved: it starts where it stood
// and goes with the column's edge. So it never passes through the width where its columns switch. A second
// click turns it around where it is.
import { type RefObject, useLayoutEffect, useRef } from "react";
import { driveNumber } from "./engine";
import { FOREVER, mannerOf } from "./styles";

export function useFold(
  column: RefObject<HTMLElement | null>,
  /** What's beside the column. It stands where it will stand in the end. */
  page: RefObject<HTMLElement | null>,
  isOpen: boolean,
) {
  const way = useRef<object | null>(null);
  /** Where it stood, or goes to. */
  const last = useRef(0);
  /** Where the page stood before this change. */
  const left = useRef(0);
  /** How much further to the left the page stands beside the folded column, in pixels. */
  const shift = useRef(0);
  useLayoutEffect(() => {
    const element = column.current;
    if (element === null) {
      return;
    }
    const to = isOpen ? 1 : 0;
    const write = (fold: number) => {
      element.style.setProperty("--fold", String(Number(fold.toFixed(4))));
      // The names are there once they begin to show, and gone once they no longer do.
      element.dataset.named = String(fold > 0.5);
      if (page.current !== null) {
        const beside = shift.current * (fold - to);
        page.current.style.transform =
          Math.abs(beside) < 0.05 ? "" : `translateX(${beside.toFixed(2)}px)`;
      }
    };
    const manner = mannerOf(element);
    if (way.current === null || manner.reduced) {
      // As it is when it comes on the page, or at once.
      way.current = { name: "fold" };
      last.current = to;
      write(to);
      return;
    }
    shift.current = Math.abs((page.current?.offsetLeft ?? 0) - left.current);
    driveNumber(
      way.current,
      // The edge of the column and the page beside it go together: a swing would part them.
      { from: last.current, to, spring: manner.spring("room", 1, FOREVER), near: 0.001 },
      write,
    );
    last.current = to;
  }, [column, page, isOpen]);
  // After the effect above, which asks where the page stood before.
  useLayoutEffect(() => {
    left.current = page.current?.offsetLeft ?? 0;
  });
}
