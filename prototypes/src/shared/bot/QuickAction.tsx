// A quick action: a click turns the button into its progress, then into its result for a few seconds. A
// second click while it runs takes it back at once, and the progress goes back from where it is; one on
// the result runs it again. `target` is what it runs for, one bot or all of a server's, so a card, the bot's page and
// the board each show their own progress and never another's.
import { CheckIcon } from "lucide-react";
import { useId } from "react";
import { Become } from "../motion/Become";
import { ProgressFill } from "../motion/ProgressFill";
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
  const aboutId = useId();
  const running = world.running[runningKey(target, action)];
  const { name, busy } = ACTIONS[action];
  const isBusy = running !== undefined && running.result === null;
  const progress = isBusy
    ? Math.min(1, (world.clock - running.startedAt) / (running.doneAt - running.startedAt))
    : 0;
  const result = running?.result ?? null;
  const text = running === undefined ? name : (result ?? busy);
  return (
    <span className="inline-flex">
      <Button
        data-name="quick-action"
        variant="outline"
        size={size}
        aria-label={`${name}, ${ofWhat}`}
        // Its name stays, so whoever listens finds it again; what a press does now is said beside it.
        aria-describedby={isBusy ? aboutId : undefined}
        onClick={() =>
          act(
            isBusy
              ? { type: "quick-back", target, action }
              : { type: "quick", target, bots, action },
          )
        }
        className={cx(
          "relative min-w-28 overflow-hidden",
          result !== null && "border-success! tone-success tone-word",
        )}
      >
        <ProgressFill progress={isBusy ? progress : null} over={result !== null} />
        <Become as={isBusy ? "busy" : (result ?? "ready")}>
          {result === null ? null : <CheckIcon aria-hidden className="text-success" />}
          {text}
        </Become>
      </Button>
      <span id={aboutId} hidden>
        Press again to take it back
      </span>
      <output className="sr-only">{result === null ? "" : `${ofWhat}: ${result}`}</output>
    </span>
  );
}
