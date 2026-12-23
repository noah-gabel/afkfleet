// "Do it now": a click gives the task its turn, or lets it wait behind the one that has the bot. One
// click waits; the next is refused at once and says so. While its turn runs the button fills up, and
// after it the button says for a moment what came of it.
import { CheckIcon } from "lucide-react";
import { useEffect, useState } from "react";
import { useAppWindow } from "../../frame/window";
import { Button, cx } from "../../shared/ui";
import type { Bot } from "../../shared/world/types";
import { useWorld } from "../../shared/world/world";
import { notOnline, TASKS } from "./words";

/** How long a refused click and an outcome are shown, in real seconds. */
const REFUSED_MS = 1600;
const OUTCOME_S = 4;

/** How the task `key` of `bot` stands with "Do it now", and the click. */
export function useNow(bot: Bot, key: string) {
  const { world, act } = useWorld();
  const { note } = useAppWindow();
  const [refused, setRefused] = useState(0);
  useEffect(() => {
    if (refused === 0) {
      return;
    }
    const timer = window.setTimeout(() => setRefused(0), REFUSED_MS);
    return () => window.clearTimeout(timer);
  }, [refused]);
  const turns = bot.turns;
  const turn = turns?.turn?.key === key ? turns.turn : null;
  const waits = turns?.waiting.some((one) => one.key === key && one.clicked) === true;
  const outcome = turns?.outcome[key];
  const away = notOnline(bot);
  return {
    away,
    /** From 0 to 1, or null when it hasn't got the bot. */
    progress:
      turn === null
        ? null
        : Math.min(1, (world.clock - turn.startedAt) / (turn.doneAt - turn.startedAt)),
    waits,
    refused: refused > 0 && waits,
    outcome:
      outcome !== undefined && world.clock - outcome.at < OUTCOME_S * world.speed ? outcome : null,
    press: () => {
      if (away !== null) {
        note(`${away}.`);
      } else if (waits) {
        setRefused((now) => now + 1);
      } else {
        act({ type: "now", bot: bot.name, task: key });
      }
    },
  };
}

export function NowButton({
  bot,
  task,
  label,
  name,
  size = "sm",
  still = false,
}: {
  bot: Bot;
  /** The task's key. */
  task: string;
  label: string;
  /** What it does and for whom, for a screen reader; it begins with `label`. */
  name: string;
  size?: "default" | "sm";
  /** Keeps its label while the task runs: what stands beside it says so already. */
  still?: boolean;
}) {
  const now = useNow(bot, task);
  const kind = bot.turns?.plan.tasks.find((one) => one.key === task)?.kind;
  const text = now.refused
    ? "Already waiting"
    : now.waits
      ? "Waiting…"
      : now.progress !== null && kind !== undefined && !still
        ? `${TASKS[kind].doing}…`
        : now.progress === null
          ? (now.outcome?.text ?? label)
          : label;
  const done = now.progress === null && !now.waits && now.outcome !== null;
  return (
    <>
      <Button
        data-name={still ? "do-it-now" : "quick-action"}
        variant="outline"
        size={size}
        aria-label={name}
        aria-disabled={now.away !== null}
        onClick={now.press}
        className={cx(
          "relative overflow-hidden",
          now.away !== null && "opacity-60",
          now.refused && "border-warning! text-warning",
          done && now.outcome?.good === true && "border-success! text-success",
        )}
      >
        {now.progress === null ? null : (
          <span
            aria-hidden="true"
            className="absolute inset-y-0 left-0 bg-accent motion-progress"
            style={{ width: `${now.progress * 100}%` }}
          />
        )}
        <span className="relative inline-flex items-center gap-1.5">
          {done && now.outcome?.good === true ? <CheckIcon aria-hidden /> : null}
          {text}
        </span>
      </Button>
      <output className="sr-only">
        {now.refused ? "Already waiting" : (now.outcome?.text ?? "")}
      </output>
    </>
  );
}
