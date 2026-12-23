// How far something is, as a ground that fills its button. It goes on evenly with the world's clock; once
// the action is taken back it returns from where it is, and once it's over it fades under the result.
import { useState } from "react";
import { cx } from "../ui";

export function ProgressFill({
  progress,
  over,
}: {
  /** From 0 to 1; null while nothing runs. */
  progress: number | null;
  /** The button shows a result now. */
  over: boolean;
}) {
  // Each run that came to its end leaves its bar full: the next one gets a new bar, at nothing.
  const [runs, setRuns] = useState(0);
  const [was, setWas] = useState(over);
  if (was !== over) {
    setWas(over);
    if (!over) {
      setRuns(runs + 1);
    }
  }
  return (
    <span
      key={runs}
      aria-hidden="true"
      className={cx(
        "absolute inset-0 origin-left bg-fill",
        over
          ? "opacity-0 transition-opacity duration-(--time-fade)"
          : progress === null
            ? "motion-return"
            : "motion-progress",
      )}
      style={{ scale: `${over ? 1 : (progress ?? 0)} 1` }}
    />
  );
}
