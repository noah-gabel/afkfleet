// A bot's state as a dot on its tile. Each state has a shape of its own beside its colour: full when
// it's online, hollow when it isn't, a diamond when it waits.
import { cx } from "../ui";
import type { BotState } from "../world/types";

const LOOK: Record<BotState, string> = {
  online: "rounded-full bg-success",
  reconnecting: "rounded-full border-2 border-warning bg-background",
  starting: "rounded-full border-2 border-info bg-background",
  stopping: "rounded-full border-2 border-info bg-background",
  stopped: "rounded-full border-2 border-muted-foreground bg-background",
  waiting: "rotate-45 rounded-[2px] bg-warning",
  approval: "rotate-45 rounded-[2px] border-2 border-info bg-background",
  refused: "rounded-[2px] border-2 border-warning bg-background",
  unset: "rounded-[2px] border-2 border-muted-foreground bg-background",
  taken: "rounded-[2px] bg-info",
};

export function StateDot({
  state,
  isLast = false,
}: {
  state: BotState;
  /** Only what it was is known: there's no connection to the fleet. */
  isLast?: boolean;
}) {
  return (
    <span
      data-name="state-dot"
      aria-hidden="true"
      className="absolute -right-1 -bottom-1 inline-flex size-3.5 items-center justify-center rounded-full bg-background"
    >
      <span className={cx("size-2.5 motion-fade", LOOK[isLast ? "stopped" : state])} />
    </span>
  );
}
