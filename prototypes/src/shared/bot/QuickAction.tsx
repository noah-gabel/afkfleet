// A quick action: a click turns the button into its progress, then into its result for a few seconds. A
// second click while it runs waits its turn and runs once more after it; a third is refused and says so.
// That's the one rule for it everywhere, D3's buttons included: nothing that has begun is taken back.
// `target` is what it runs for, one bot or all of a server's, so a card, the bot's page and the board
// each show their own progress and never another's.
import { CheckIcon } from "lucide-react";
import { useEffect, useId, useRef, useState } from "react";
import { Become } from "../motion/Become";
import { ProgressFill } from "../motion/ProgressFill";
import { useWidest } from "../motion/useWidest";
import { Button, cx } from "../ui";
import { ACTIONS } from "../world/jobs";
import type { ActionId, World } from "../world/types";
import { runningKey, useWorld } from "../world/world";

/** How long a refused press says so, in real milliseconds. */
const REFUSED_MS = 1_600;

/** Whether a press was refused a moment ago, and how to refuse one. */
export function useRefusal(): [boolean, () => void] {
  const [refused, setRefused] = useState(0);
  useEffect(() => {
    if (refused === 0) {
      return;
    }
    const timer = window.setTimeout(() => setRefused(0), REFUSED_MS);
    return () => window.clearTimeout(timer);
  }, [refused]);
  return [refused > 0, () => setRefused((now) => now + 1)];
}

/** How long a button shows what came of a press, in real seconds: the user's version, and the alternative. */
const RESULT_S = 4;
const RESULT_LONG_S = 8;

/**
 * Whether a button still shows a result from `at` on the world's clock. With the alternative it stays for
 * longer, but not on a screen that was opened after it.
 */
export function useShows({
  clock,
  speed,
}: Pick<World, "clock" | "speed">): (at: number) => boolean {
  // Decided (D2-9): a result stays for the longer time, for everyone. It was an alternative before.
  const long = true;
  const [opened] = useState(clock);
  return (at) => clock - at < (long ? RESULT_LONG_S : RESULT_S) * speed && !(long && at < opened);
}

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
  const waits = running !== undefined && running.again !== null;
  const [refused, refuse] = useRefusal();
  const shows = useShows(world);
  const progress = isBusy
    ? Math.min(1, (world.clock - running.startedAt) / (running.doneAt - running.startedAt))
    : 0;
  const result = running !== undefined && shows(running.doneAt) ? running.result : null;
  return (
    <ActionButton
      name={name}
      busy={busy}
      progress={isBusy ? progress : null}
      result={result}
      size={size}
      ofWhat={ofWhat}
      waits={waits}
      refused={refused && waits}
      says={waits ? "One more waits its turn" : "Press again: it runs once more after this"}
      onPress={() => {
        if (waits) {
          refuse();
        } else {
          act({ type: "quick", target, bots, action });
        }
      }}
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
  waits = false,
  refused = false,
  says,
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
  /** One more press waits its turn. */
  waits?: boolean;
  /** Another press on top of that was refused just now. */
  refused?: boolean;
  /** What a press does while it runs, for a screen reader. */
  says: string;
  onPress: () => void;
}) {
  const aboutId = useId();
  const box = useRef<HTMLSpanElement>(null);
  useWidest(box, '[data-name="bot-card"], [data-name="quick-actions"]');
  const isBusy = progress !== null;
  const text = refused ? "Already waiting" : waits ? "Waiting…" : isBusy ? busy : (result ?? name);
  const was = useRef({ isBusy, back: false });
  if (was.current.isBusy !== isBusy) {
    // Taken back: its words come back from where they went.
    was.current = { isBusy, back: !isBusy && result === null };
  }
  return (
    // Beside others in a row, these make room when it gets wider for its result.
    <span ref={box} data-key={name} className="relative inline-grid">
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
          refused && "border-warning! tone-warning tone-word",
          result !== null && !waits && "border-success! tone-success tone-word",
        )}
      >
        <ProgressFill progress={progress} over={result !== null} />
        <Become as={text} back={was.current.back}>
          {result === null || waits ? null : <CheckIcon aria-hidden className="text-success" />}
          {text}
        </Become>
      </Button>
      <span id={aboutId} hidden>
        {says}
      </span>
      <output className="sr-only">
        {refused ? "Already waiting" : result === null ? "" : `${ofWhat}: ${result}`}
      </output>
    </span>
  );
}
