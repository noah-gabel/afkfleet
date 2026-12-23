// A small part that comes and goes by itself: it arrives where it's put, and is seen leaving when it's
// taken off. The answer is its `ref`; what's around it has `relative`.
import { type RefCallback, useCallback } from "react";
import { arrive, leaveBehind, type What } from "./acts";

export function useComing<T extends HTMLElement>(what: What = "line", wait = 0): RefCallback<T> {
  return useCallback(
    (element: T | null) => {
      if (element === null) {
        return;
      }
      arrive(element, { what, wait });
      return () => leaveBehind(element, { what });
    },
    [what, wait],
  );
}
