// The live view's place: what it shows is another topic (D7). Off, it's a still, quiet ground; on, soft
// shapes of ours drift by, dark, bright or both, so what lies over them can be judged. Nothing here looks
// like the game, and nothing is loaded.
import { EyeIcon } from "lucide-react";
import { type ReactNode, useState } from "react";
import type { Ground } from "../frame/page";
import { isOnline } from "../shared/bot/state";
import { cx, Switch } from "../shared/ui";
import type { Bot } from "../shared/world/types";
import { useSwitches } from "./told";

/** Whether the person has the view on: off when the page opens, or as the tuning panel says. */
export function useView(bot: Bot): { on: boolean; can: boolean; set: (on: boolean) => void } {
  const { view } = useSwitches();
  const [on, setOn] = useState<{ on: boolean; start: string }>({ on: view === "on", start: view });
  // Another start in the panel is seen at once.
  if (on.start !== view) {
    setOn({ on: view === "on", start: view });
  }
  const can = isOnline(bot);
  return { on: on.on && can, can, set: (next) => setOn({ on: next, start: view }) };
}

/** The switch that turns it on, with its name. */
export function ViewSwitch({
  view,
  onStage = false,
}: {
  view: ReturnType<typeof useView>;
  onStage?: boolean;
}) {
  return (
    <span
      data-name="view-switch"
      className={cx(
        "inline-flex items-center gap-2 text-note",
        onStage && "h-7 rounded-md bg-stage-panel px-2 text-game-fg [--ring:var(--game-fg)]",
      )}
    >
      Live view
      <Switch label="Live view" on={view.on} disabled={!view.can} onChange={view.set} />
    </span>
  );
}

/** The soft shapes: where each lies, how large it is, and which of the ground's colours it has. */
const SHAPES = [
  { place: "-top-1/4 -left-1/6 h-4/5 w-3/5", soft: true },
  { place: "top-1/3 left-1/3 h-full w-3/4", soft: false },
  { place: "-bottom-1/3 -left-1/4 h-3/4 w-2/3", soft: true },
  { place: "-top-1/3 right-0 h-3/5 w-2/5", soft: false },
] as const;

const GROUNDS: Readonly<Record<Ground, { base: string; soft: string; other: string }>> = {
  dark: { base: "bg-view-dark", soft: "bg-view-dark-soft", other: "bg-view-dark-soft" },
  bright: { base: "bg-view-bright", soft: "bg-view-bright-soft", other: "bg-view-bright-soft" },
  moving: { base: "bg-view-middle", soft: "bg-view-bright", other: "bg-view-dark" },
};

/** What the view shows, behind whatever lies over it. */
export function ViewGround({ on }: { on: boolean }) {
  const { ground } = useSwitches();
  const { base, soft, other } = GROUNDS[ground];
  return (
    <div
      data-name="view-ground"
      data-on={on}
      aria-hidden="true"
      className={cx("absolute inset-0 overflow-hidden", on ? base : "bg-view-off")}
    >
      {on
        ? SHAPES.map(({ place, soft: isSoft }) => (
            <span
              key={place}
              className={cx(
                "absolute rounded-full blur-2xl",
                place,
                isSoft ? soft : other,
                ground === "moving" && "ground-drifts",
              )}
            />
          ))
        : null}
    </div>
  );
}

/** The frame where nothing else lies over the view. */
export function ViewFrame({
  on,
  className,
  children,
}: {
  on: boolean;
  className: string;
  children?: ReactNode;
}) {
  return (
    <div
      data-name="view-frame"
      className={cx(
        "relative isolate flex items-center justify-center overflow-hidden rounded-lg",
        className,
      )}
    >
      <ViewGround on={on} />
      <p className="relative flex items-center gap-1.5 rounded-md bg-stage-panel px-2.5 py-1 text-center text-note text-game-fg">
        <EyeIcon aria-hidden className="size-3.5 shrink-0" />
        Live view, designed later (D7)
      </p>
      {children}
    </div>
  );
}
