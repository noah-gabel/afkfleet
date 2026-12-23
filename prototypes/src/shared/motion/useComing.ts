// A small part that comes and goes by itself: it fades in and rises where it's put, and is seen leaving
// when it's taken off. The answer is its `ref`; what's around it has `relative`.
import { type RefCallback, useCallback } from "react";
import { arrive, leaveBehind } from "./play";

export function useComing<T extends HTMLElement>(): RefCallback<T> {
  return useCallback((element: T | null) => {
    if (element === null) {
      return;
    }
    arrive(element);
    return () => leaveBehind(element);
  }, []);
}
