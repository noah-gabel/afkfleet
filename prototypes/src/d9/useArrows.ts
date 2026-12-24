// Things to choose from that stand in rows or in a grid are one stop of the Tab key: the arrow keys go
// from one to the next, as in the inventory.
import type { KeyboardEvent } from "react";

/** Moves the focus between the buttons inside the element it's put on. */
export function moveByArrows(event: KeyboardEvent<HTMLElement>) {
  const step =
    event.key === "ArrowRight" || event.key === "ArrowDown"
      ? 1
      : event.key === "ArrowLeft" || event.key === "ArrowUp"
        ? -1
        : 0;
  if (step === 0) {
    return;
  }
  event.preventDefault();
  const all = [...event.currentTarget.querySelectorAll<HTMLButtonElement>("button")];
  const next = all[all.findIndex((one) => one.matches(":focus")) + step];
  if (next !== undefined) {
    for (const one of all) {
      one.tabIndex = one === next ? 0 : -1;
    }
    next.focus();
  }
}
