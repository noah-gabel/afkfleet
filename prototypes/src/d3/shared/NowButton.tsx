// "Do it now": a click gives the task its turn, or lets it wait behind the one that has the bot. One
// click waits; the next is refused at once and says so. While its turn runs the button fills up, and
// after one that was asked for here it says for a moment what came of it. A turn that comes by itself
// changes no button's width: there's room for "Selling…" from the start.
import { CheckIcon, type LucideIcon } from "lucide-react";
import { useRef } from "react";
import { useAppWindow } from "../../frame/window";
import { useRefusal, useShows } from "../../shared/bot/QuickAction";
import { Become } from "../../shared/motion/Become";
import { ProgressFill } from "../../shared/motion/ProgressFill";
import { useWidest } from "../../shared/motion/useWidest";
import { Button, cx } from "../../shared/ui";
import { isLost } from "../../shared/world/facts";
import { rests } from "../../shared/world/turns";
import type { Bot } from "../../shared/world/types";
import { useWorld } from "../../shared/world/world";
import { notOnline, TASKS } from "./words";

/** How the task `key` of `bot` stands with "Do it now", and the click. */
export function useNow(bot: Bot, key: string) {
  const { world, act } = useWorld();
  const { note } = useAppWindow();
  const [refused, refuse] = useRefusal();
  const shows = useShows(world);
  const turns = bot.turns;
  const turn = turns?.turn?.key === key && turns.turn.quiet !== true ? turns.turn : null;
  const waits = turns?.waiting.some((one) => one.key === key && one.clicked) === true;
  const outcome = turns?.outcome[key];
  const kind = turns?.plan.tasks.find((one) => one.key === key)?.kind;
  const off =
    turns === null || kind === undefined || !rests(turns, kind)
      ? null
      : turns.fault !== null
        ? "Its job has a fault"
        : turns.offAt === null
          ? "Its job waits: the server isn't as its preset says"
          : "It isn't on its spot. Nothing is sold or sent until it's back";
  const unsure =
    turns?.unsure?.key === key
      ? "Nobody knows yet whether its last payout arrived. Say so first"
      : null;
  const lost = isLost(world) ? "There's no connection to the fleet" : null;
  const away = lost ?? notOnline(bot) ?? unsure ?? off;
  return {
    away,
    /** From 0 to 1, or null when it hasn't got the bot. */
    progress:
      turn === null
        ? null
        : Math.min(1, (world.clock - turn.startedAt) / (turn.doneAt - turn.startedAt)),
    waits,
    refused: refused && waits,
    outcome: outcome?.clicked === true && shows(outcome.at) ? outcome : null,
    press: () => {
      if (away !== null) {
        note(`${away}.`);
      } else if (waits) {
        refuse();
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
  icon: Icon,
  size = "sm",
  still = false,
}: {
  bot: Bot;
  /** The task's key. */
  task: string;
  label: string;
  /** What it does and for whom, for a screen reader; it begins with `label`. */
  name: string;
  /** What stands before its label while it says just that. */
  icon?: LucideIcon;
  size?: "default" | "sm";
  /** Keeps its label while the task runs: what stands beside it says so already. */
  still?: boolean;
}) {
  const now = useNow(bot, task);
  const box = useRef<HTMLSpanElement>(null);
  useWidest(box, '[data-name="bot-card"], [data-name="quick-actions"]');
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
    // Beside others in a row, these make room when it gets wider for what it says.
    <span ref={box} data-key={task} className="relative inline-grid">
      {kind === undefined || still ? null : (
        <span
          aria-hidden
          className={cx(
            "invisible col-start-1 row-start-1 h-0 border px-2.5 font-semibold whitespace-nowrap control-size",
            size === "sm" ? "text-note" : "text-sm",
          )}
        >
          {TASKS[kind].doing}…
        </span>
      )}
      <Button
        data-name={still ? "do-it-now" : "quick-action"}
        variant="outline"
        size={size}
        aria-label={name}
        aria-disabled={now.away !== null}
        onClick={now.press}
        className={cx(
          "relative col-start-1 row-start-1 overflow-hidden",
          now.away !== null && "opacity-60",
          now.refused && "border-warning! tone-warning tone-word",
          done && now.outcome?.good === true && "border-success! tone-success tone-word",
        )}
      >
        <ProgressFill progress={now.progress} over={done} />
        <Become as={text}>
          {done && now.outcome?.good === true ? (
            <CheckIcon aria-hidden className="text-success" />
          ) : Icon !== undefined && text === label ? (
            <Icon aria-hidden />
          ) : null}
          {text}
        </Become>
      </Button>
      <output className="sr-only">
        {now.refused ? "Already waiting" : (now.outcome?.text ?? "")}
      </output>
    </span>
  );
}
