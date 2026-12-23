// A quick action: a click turns the button into its progress, then into its result for a few seconds. A
// second click while it runs takes it back at once, and the progress goes back from where it is; one on
// the result runs it again. `target` is what it runs for, one bot or all of a server's, so a card, the bot's page and
// the board each show their own progress and never another's.
import { CheckIcon } from "lucide-react";
import { useId, useRef } from "react";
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
  const running = world.running[runningKey(target, action)];
  const { name, busy } = ACTIONS[action];
  const isBusy = running !== undefined && running.result === null;
  const progress = isBusy
    ? Math.min(1, (world.clock - running.startedAt) / (running.doneAt - running.startedAt))
    : 0;
  const result = running?.result ?? null;
  return (
    <ActionButton
      name={name}
      busy={busy}
      progress={isBusy ? progress : null}
      result={result}
      size={size}
      ofWhat={ofWhat}
      onPress={() =>
        act(
          isBusy ? { type: "quick-back", target, action } : { type: "quick", target, bots, action },
        )
      }
    />
  );
}

/** The button by itself: what it does, how far it is, and what came of it. */
export function ActionButton({
  name,
  busy,
  progress,
  result,
  size = "default",
  ofWhat,
  onPress,
}: {
  name: string;
  /** What it says while it runs. */
  busy: string;
  /** From 0 to 1 while it runs. */
  progress: number | null;
  result: string | null;
  size?: "default" | "sm";
  ofWhat: string;
  onPress: () => void;
}) {
  const aboutId = useId();
  const isBusy = progress !== null;
  const was = useRef({ isBusy, back: false });
  if (was.current.isBusy !== isBusy) {
    // Taken back: its words come back from where they went.
    was.current = { isBusy, back: !isBusy && result === null };
  }
  return (
    // Beside others in a row, these make room when it gets wider for its result.
    <span data-key={name} className="relative inline-flex">
      <Button
        data-name="quick-action"
        variant="outline"
        size={size}
        aria-label={`${name}, ${ofWhat}`}
        // Its name stays, so whoever listens finds it again; what a press does now is said beside it.
        aria-describedby={isBusy ? aboutId : undefined}
        onClick={onPress}
        className={cx(
          "relative min-w-28 overflow-hidden",
          result !== null && "border-success! tone-success tone-word",
        )}
      >
        <ProgressFill progress={progress} over={result !== null} />
        <Become as={isBusy ? "busy" : (result ?? "ready")} back={was.current.back}>
          {result === null ? null : <CheckIcon aria-hidden className="text-success" />}
          {isBusy ? busy : (result ?? name)}
        </Become>
      </Button>
      <span id={aboutId} hidden>
        Press again to take it back
      </span>
      <output className="sr-only">{result === null ? "" : `${ofWhat}: ${result}`}</output>
    </span>
  );
}
