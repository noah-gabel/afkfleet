// A part of a screen that's read as a table: compact in any window, unless the person set the whole app
// roomy.
import { type ReactNode, useContext } from "react";
import { DensityContext } from "../frame/density";
import { cx } from "./ui";

export function Dense({ className, children }: { className?: string; children: ReactNode }) {
  const roomy = useContext(DensityContext) === "roomy";
  return (
    // The text's size is inherited as it was worked out, so it's set again here.
    <div data-density={roomy ? "roomy" : "compact"} className={cx("text-sm", className)}>
      {children}
    </div>
  );
}
