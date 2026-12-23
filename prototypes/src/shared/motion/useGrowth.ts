// What a small floating thing needs to grow out of its control when it's put on the page and to shrink
// back into it when it's taken off: the answer is its `ref`.
import { type RefCallback, type RefObject, useCallback } from "react";
import { growIn, growOut, takeOver } from "./grow";

export function useGrowth<T extends HTMLElement>(
  name: string,
  source: RefObject<HTMLElement | null>,
): RefCallback<T> {
  return useCallback(
    (element: T | null) => {
      if (element === null) {
        return;
      }
      const control = source.current;
      growIn(element, null, control, "small", takeOver(name, element)?.seen);
      return () =>
        growOut({
          name,
          around: element,
          panel: element,
          behind: null,
          source: control,
          time: "small",
        });
    },
    [name, source],
  );
}
