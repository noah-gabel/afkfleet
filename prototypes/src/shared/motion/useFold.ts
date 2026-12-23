// The column's fold: one number from 0, folded, to 1, open, that goes on a spring like everything else
// and that the column's width, its names and its marks are worked out from (`--fold`, tokens.css). A
// second click turns it around where it is. This is the one motion that lays the page out again at each
// step: the page beside it gets the room as it comes free.
import { type RefObject, useLayoutEffect, useRef } from "react";
import { driveNumber } from "./engine";
import { FOREVER, mannerOf } from "./styles";

export function useFold(column: RefObject<HTMLElement | null>, isOpen: boolean) {
  const way = useRef<object | null>(null);
  /** Where it stood, or goes to. */
  const last = useRef(0);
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
    };
    const manner = mannerOf(element);
    if (way.current === null || manner.reduced) {
      // As it is when it comes on the page, or at once.
      way.current = { name: "fold" };
      last.current = to;
      write(to);
      return;
    }
    driveNumber(
      way.current,
      // The page is laid out at every step: a swing would wrap its lines back and forth.
      { from: last.current, to, spring: manner.spring("room", 1, FOREVER), near: 0.001 },
      write,
    );
    last.current = to;
  }, [column, isOpen]);
}
