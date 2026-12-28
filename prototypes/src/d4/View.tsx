// The live view's place: what it shows is another topic (D7). Off, it's a still, quiet ground; on, soft
// shapes of ours drift by, dark, bright or both, so what lies over them can be judged. Nothing here looks
// like the game, and nothing is loaded.
import { EyeIcon } from "lucide-react";
import { type ReactNode, useState } from "react";
import type { Ground } from "../frame/page";
import { useManages } from "../frame/rights";
import { isOnline } from "../shared/bot/state";
import { cx, Switch } from "../shared/ui";
import { isLost } from "../shared/world/facts";
import type { Bot } from "../shared/world/types";
import { useWorld } from "../shared/world/world";
import { useSwitches, whoGives } from "./told";

interface View {
  on: boolean;
  /** Why it can't be switched on now; null if it can. */
  cannot: string | null;
  /** Whose right is missing, in whole sentences: then there's no switch at all. */
  needs: string | null;
  set: (on: boolean) => void;
}

/** Whether the person has the view on: off when the page opens, or as the tuning panel says. */
export function useView(bot: Bot): View {
  const { view, viewers } = useSwitches();
  const { world } = useWorld();
  const manages = useManages()(bot);
  const [on, setOn] = useState<{ on: boolean; start: string }>({ on: view === "on", start: view });
  // Another start in the panel is seen at once.
  if (on.start !== view) {
    setOn({ on: view === "on", start: view });
  }
  // It shows what's around the bot, and where it stands is for who manages it.
  const needs =
    viewers === "manage" && !manages
      ? `To see its live view you need Manage. ${whoGives(bot, "Manage")}`
      : null;
  const cannot = isLost(world)
    ? "Only with a connection to the fleet"
    : isOnline(bot)
      ? null
      : "Only while the bot is online";
  return {
    on: on.on && cannot === null && needs === null,
    cannot,
    needs,
    set: (next) => setOn({ on: next, start: view }),
  };
}

/** The switch that turns it on, with its name; or who can give the right to. */
export function ViewSwitch({ view, onStage = false }: { view: View; onStage?: boolean }) {
  if (view.needs !== null) {
    return (
      <p
        data-name="view-needs"
        className={cx(
          "text-note",
          onStage ? "rounded-md bg-stage-panel px-2 py-1 text-game-fg" : "text-muted-foreground",
        )}
      >
        {view.needs}
      </p>
    );
  }
  return (
    <span
      data-name="view-switch"
      className={cx(
        "inline-flex items-center gap-2 text-note",
        onStage && "h-7 rounded-md bg-stage-panel px-2 text-game-fg [--ring:var(--game-fg)]",
      )}
    >
      Live view
      <Switch label="Live view" on={view.on} disabled={view.cannot !== null} onChange={view.set} />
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
