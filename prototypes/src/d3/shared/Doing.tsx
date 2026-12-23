// What every option's card says while a bot runs: one status line, who has the bot while a task does,
// a few counters, and a problem on the thing it belongs to.
import { TriangleAlertIcon } from "lucide-react";
import { useShell } from "../../shared/shell";
import { Button, cx } from "../../shared/ui";
import { mainProblem } from "../../shared/world/turns";
import type { Bot } from "../../shared/world/types";
import { useWorld } from "../../shared/world/world";
import { doingLine, turnWords } from "./words";

/**
 * The status line. `idle` is what it says while nobody else has the bot, if not the usual. `line` is the
 * whole of it, whatever goes on; its bar then shows only while something else has the bot.
 */
export function Doing({
  bot,
  idle,
  line,
  tone,
}: {
  bot: Bot;
  idle?: string;
  line?: string;
  /** How `line` stands out, where the bot waits for something. */
  tone?: "warning" | "info" | null;
}) {
  const { world } = useWorld();
  const { turns } = bot;
  if (turns === null) {
    return null;
  }
  const { turn } = turns;
  const words = bot.state === "online" ? turnWords(turns) : null;
  const stuck = mainProblem(bot, turns.plan.main) !== null;
  return (
    <div className="flex flex-col gap-1.5">
      <p
        data-name="status-line"
        className={
          words !== null || tone === "info"
            ? "font-semibold tone-info tone-word"
            : tone === "warning"
              ? "font-semibold tone-warning tone-word"
              : undefined
        }
      >
        {line ??
          words ??
          (bot.state !== "online" || stuck || idle === undefined ? doingLine(bot) : idle)}
      </p>
      {/* Its height stays, so nothing jumps when a turn begins. */}
      <span
        data-name="progress"
        aria-hidden="true"
        className={cx(
          "block h-1 overflow-hidden rounded-full",
          line === undefined || words !== null ? "bg-muted" : null,
        )}
      >
        {turn === null || words === null ? null : (
          <span
            // Each turn has a bar of its own, so none runs back from the last one's end.
            key={turn.startedAt}
            className="block h-full origin-left bg-info motion-progress"
            style={{
              scale: `${Math.min(1, (world.clock - turn.startedAt) / (turn.doneAt - turn.startedAt))} 1`,
            }}
          />
        )}
      </span>
      <output className="sr-only">{words ?? ""}</output>
    </div>
  );
}

/** Two or three numbers of today. */
export function Counters({ all }: { all: readonly { label: string; value: string }[] }) {
  return all.length === 0 ? null : (
    <dl className="flex flex-wrap gap-x-6 gap-y-2">
      {all.map((one) => (
        <div key={one.label} data-name="counter">
          <dt className="text-note text-muted-foreground">{one.label}</dt>
          <dd className="type-value">{one.value}</dd>
        </div>
      ))}
    </dl>
  );
}

/** What went wrong with the task `task`, on the thing it belongs to; the admin gets a way further. */
export function TaskProblem({ bot, task }: { bot: Bot; task: string }) {
  const { world } = useWorld();
  const { openPlace } = useShell();
  const problem = bot.turns?.problem[task];
  if (problem === undefined) {
    return null;
  }
  return (
    <div data-name="problem" role="status" className="flex flex-wrap items-start gap-x-2 gap-y-1">
      <TriangleAlertIcon aria-hidden className="mt-0.5 size-4 shrink-0 text-warning" />
      <p className="min-w-0 flex-1 basis-48">{problem}</p>
      {world.persona === "admin" ? (
        <Button
          variant="link"
          size="sm"
          className="h-auto px-0!"
          onClick={() => openPlace("workshop")}
        >
          Open in the Workshop
        </Button>
      ) : null}
    </div>
  );
}
