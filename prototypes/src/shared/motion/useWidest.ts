// A control whose words change keeps the widest it was while the person is on what's around it: its
// neighbours don't move back under the pointer when its words get shorter by themselves (D2-8). Once
// nobody is there it takes the width its words need.
import { type RefObject, useLayoutEffect } from "react";

export function useWidest(control: RefObject<HTMLElement | null>, around: string) {
  // After every change: only its words change its width, and they come with one.
  useLayoutEffect(() => {
    const element = control.current;
    const group = element?.closest(around);
    if (element == null || group == null) {
      return;
    }
    const isThere = group.matches(":hover, :has(:focus-visible)");
    const least = isThere ? `${element.offsetWidth}px` : "";
    if (element.style.minWidth !== least) {
      element.style.minWidth = least;
    }
  });
}
