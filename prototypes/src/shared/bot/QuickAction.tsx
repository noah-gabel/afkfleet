// A quick action: a click turns the button into its progress, then into its result for a few
// seconds. `target` is what it runs for, one bot or all of a server's, so a card, the bot's page and
// the board each show their own progress and never another's.
import { CheckIcon } from "lucide-react";
import { Button, cx } from "../ui";
import { ACTIONS } from "../world/jobs";
import type { ActionId } from "../world/types";
import { runningKey, useWorld } from "../world/world";

export function QuickAction({
  action,
  target,
  bots,
  size = "default",
  ofWhat,
}: {
  action: ActionId;
  target: string;
  /** The bots it runs on. */
  bots: readonly string[];
  size?: "default" | "sm";
  /** Whose action it is, for a screen reader: "BerryBot", "all bots". */
  ofWhat: string;
}) {
  const { world, act } = useWorld();
  const running = world.running[runningKey(target, action)];
  const { name, busy } = ACTIONS[action];
  const isBusy = running !== undefined && running.result === null;
  const progress = isBusy
    ? Math.min(1, (world.clock - running.startedAt) / (running.doneAt - running.startedAt))
    : 0;
  const text = running === undefined ? name : (running.result ?? busy);
  return (
    <span className="inline-flex">
      <Button
        data-name="quick-action"
        variant="outline"
        size={size}
        aria-label={`${name}, ${ofWhat}`}
        aria-disabled={running !== undefined}
        onClick={() => {
          if (running === undefined) {
            act({ type: "quick", target, bots, action });
          }
        }}
        className={cx(
          "relative min-w-28 overflow-hidden",
          running?.result != null && "border-success! text-success",
        )}
      >
        {isBusy ? (
          <span
            aria-hidden="true"
            className="absolute inset-y-0 left-0 bg-accent motion-progress"
            style={{ width: `${progress * 100}%` }}
          />
        ) : null}
        <span className="relative inline-flex items-center gap-1.5">
          {running?.result == null ? null : <CheckIcon aria-hidden />}
          {text}
        </span>
      </Button>
      <output className="sr-only">
        {running?.result == null ? "" : `${ofWhat}: ${running.result}`}
      </output>
    </span>
  );
}
