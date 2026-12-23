// Which control was pressed last: what opens, comes or moves in the same moment starts from it.

let pressed: { control: HTMLElement; at: number } | null = null;
const PRESSABLE = "button, select, input, [role=button]";
document.addEventListener(
  "click",
  ({ target }) => {
    const control = target instanceof Element ? target.closest<HTMLElement>(PRESSABLE) : null;
    pressed = control === null ? null : { control, at: performance.now() };
  },
  { capture: true },
);

/** What was pressed less than `within` milliseconds ago and is still there. */
export function pressedNow(within: number): HTMLElement | null {
  return pressed?.control.isConnected === true && performance.now() - pressed.at < within
    ? pressed.control
    : null;
}

/** What was pressed just now, or what has the focus. */
export function sourceNow(): HTMLElement | null {
  // A menu's entry is gone with its menu, which gave the focus back to its own control.
  const control = pressedNow(1_000);
  if (control !== null) {
    return control;
  }
  const { activeElement } = document;
  return activeElement instanceof HTMLElement && activeElement !== document.body
    ? activeElement
    : null;
}
