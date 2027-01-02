// What only needs a yes is asked right under what was pressed, in one sentence that says what happens then
// (docs/design/decisions.md, D2-7). Escape and "Cancel" leave everything as it was.
import { type ReactNode, useEffect, useId, useLayoutEffect, useRef } from "react";

import { arrive } from "../motion/open";
import { Button } from "./Button";

export function Confirm({
  children,
  yes,
  isRemoving = false,
  onYes,
  onNo,
}: {
  /** What happens then. */
  children: ReactNode;
  /** The answer's own verb: "Stop it". */
  yes: string;
  /** It takes something away for good. */
  isRemoving?: boolean;
  onYes: () => void;
  onNo: () => void;
}) {
  const box = useRef<HTMLFieldSetElement>(null);
  const cancel = useRef<HTMLButtonElement>(null);
  const latest = useRef(onNo);
  const id = useId();
  useLayoutEffect(() => {
    latest.current = onNo;
  });
  useLayoutEffect(() => {
    if (box.current !== null) {
      arrive(box.current);
    }
  }, []);
  useEffect(() => {
    const [element, pressed] = [box.current, document.activeElement];
    // Not on the yes: an Enter that's still held down would give the answer.
    cancel.current?.focus({ preventScroll: true });
    element?.scrollIntoView({ block: "nearest" });
    const onKey = (event: KeyboardEvent) => {
      if (event.key === "Escape" && !event.defaultPrevented) {
        event.preventDefault();
        latest.current();
      }
    };
    element?.addEventListener("keydown", onKey);
    return () => {
      element?.removeEventListener("keydown", onKey);
      // Only if it was still in here: somebody who went on elsewhere stays there.
      const isHere =
        document.activeElement === document.body || element?.contains(document.activeElement);
      if (isHere === true && pressed instanceof HTMLElement && pressed.isConnected) {
        pressed.focus({ preventScroll: true });
      }
    };
  }, []);
  return (
    <fieldset
      ref={box}
      aria-labelledby={id}
      className="flex flex-wrap items-center gap-x-3 gap-y-2 surface-quiet p-3"
    >
      <p id={id} className="min-w-0 flex-1 basis-56">
        {children}
      </p>
      <div className="flex gap-2">
        <Button ref={cancel} variant="outline" size="sm" onClick={onNo}>
          Cancel
        </Button>
        <Button variant={isRemoving ? "destructive" : "default"} size="sm" onClick={onYes}>
          {yes}
        </Button>
      </div>
    </fieldset>
  );
}
