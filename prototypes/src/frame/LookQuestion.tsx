// Asked under the bar when another look is chosen while the person's own values are on: a look brings
// values of its own, and nobody's tuning goes without a word.
import { useEffect, useRef } from "react";
import { plural } from "../shared/format";
import { BarButton } from "./BarButton";
import { LOOK_NAMES, type LookId } from "./looks";

export function LookQuestion({
  look,
  changed,
  onKeep,
  onTake,
  onCancel,
}: {
  look: LookId;
  /** How many values the person changed. */
  changed: number;
  onKeep: () => void;
  onTake: () => void;
  onCancel: () => void;
}) {
  const box = useRef<HTMLDivElement>(null);
  useEffect(() => {
    box.current?.querySelector("button")?.focus();
  }, []);
  const name = LOOK_NAMES.find((one) => one.value === look)?.label ?? look;
  return (
    <div
      ref={box}
      role="alertdialog"
      aria-label="Another look"
      data-slot="look-question"
      onKeyDown={(event) => {
        if (event.key === "Escape") {
          onCancel();
        }
      }}
      className="z-10 flex shrink-0 flex-wrap items-center gap-x-3 gap-y-1.5 border-t border-frame-accent bg-frame px-3 py-2 text-xs text-frame-foreground"
    >
      <p>
        {name} has values of its own, and you changed {plural(changed, "value")}.
      </p>
      <span className="flex gap-1.5">
        <BarButton onClick={onKeep}>Keep your changes</BarButton>
        <BarButton onClick={onTake}>Take the look's</BarButton>
        <BarButton onClick={onCancel}>Stay here</BarButton>
      </span>
    </div>
  );
}
