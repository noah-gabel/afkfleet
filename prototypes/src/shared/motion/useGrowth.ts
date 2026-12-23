// What a small floating thing needs to grow out of its control when it's put on the page and to go back
// into it when it's taken off: the answer is its `ref`.
import { type RefCallback, type RefObject, useCallback } from "react";
import { grow } from "./grow";

export function useGrowth<T extends HTMLElement>(
  name: string,
  source: RefObject<HTMLElement | null>,
): RefCallback<T> {
  return useCallback(
    (element: T | null) => {
      if (element === null) {
        return;
      }
      return grow({
        name,
        around: element,
        panel: element,
        inner: null,
        shade: null,
        page: null,
        source: source.current,
      });
    },
    [name, source],
  );
}
