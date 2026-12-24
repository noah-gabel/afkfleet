// What a press would change for others is said right where it was pressed, in one sentence, before it
// happens (D2-7: a sheet is for choosing, not for confirming). Escape and Cancel leave everything as it was,
// and the focus goes back to what was pressed.
import { type ReactNode, useEffect, useRef } from "react";
import { useComing } from "../shared/motion/useComing";
import { Button } from "../shared/ui";

export function Confirm({
  name,
  children,
  yes,
  onYes,
  onNo,
}: {
  /** What this question is called (`data-name`). */
  name: string;
  /** What happens then. */
  children: ReactNode;
  /** The answer's own verb. */
  yes: string;
  onYes: () => void;
  onNo: () => void;
}) {
  const coming = useComing<HTMLDivElement>();
  const box = useRef<HTMLDivElement>(null);
  useEffect(() => {
    const pressed = document.activeElement;
    box.current?.querySelector("button")?.focus({ preventScroll: true });
    box.current?.scrollIntoView({ block: "nearest" });
    return () => {
      if (pressed instanceof HTMLElement && pressed.isConnected) {
        pressed.focus({ preventScroll: true });
      }
    };
  }, []);
  return (
    <div ref={coming} className="relative w-full">
      {/* biome-ignore lint/a11y/noStaticElementInteractions: Escape is Cancel for the buttons in it */}
      <div
        ref={box}
        data-name={name}
        className="flex flex-wrap items-center gap-x-3 gap-y-2 surface-quiet p-3"
        onKeyDown={(event) => {
          if (event.key === "Escape") {
            event.preventDefault();
            event.stopPropagation();
            onNo();
          }
        }}
      >
        <p className="min-w-0 flex-1 basis-56">{children}</p>
        <div className="flex flex-wrap gap-2">
          <Button data-name="confirm-yes" size="sm" onClick={onYes}>
            {yes}
          </Button>
          <Button data-name="confirm-no" variant="outline" size="sm" onClick={onNo}>
            Cancel
          </Button>
        </div>
      </div>
    </div>
  );
}
