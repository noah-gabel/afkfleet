// What runs beside the job: a switch for each task the job can have and its state in a line. What it's set to
// opens in a window of its own, so the list stays a list. A task the job can't have isn't here at all; it stays as
// it was set, and is back with the next job that can have it.
import { ChevronRightIcon } from "lucide-react";
import { useState } from "react";
import { madeTaskState } from "../../d10/running";
import { isMade } from "../../d10/shelf";
import { useControls, useManages } from "../../frame/rights";
import { useActivity } from "../../shared/activity";
import { LastPayout } from "../../shared/bot/LastPayout";
import { LockedNote } from "../../shared/locked";
import { Moves } from "../../shared/motion/Moves";
import { NoPreset } from "../../shared/NoPreset";
import { useBrings, usePreset } from "../../shared/preset";
import { Sheet } from "../../shared/Sheet";
import { Button, cx, Panel, Switch } from "../../shared/ui";
import { bodyOf, isRead } from "../../shared/world/facts";
import type { Bot } from "../../shared/world/types";
import { useWorld } from "../../shared/world/world";
import type { JobSetup } from "../own";
import { TaskProblem } from "../shared/Doing";
import { useSetup } from "../shared/useSetup";
import { doneToday, taskState } from "../shared/words";
import { Controls } from "./Controls";
import {
  type AnyTaskId,
  isTaskOn,
  isWholeTask,
  jobInfo,
  type TaskDeclaration,
  taskInfo,
  withTaskOn,
} from "./declared";
import { payoutWants, settingsLine } from "./jobs";

export function BackgroundTasks({ bot }: { bot: Bot }) {
  const [setup] = useSetup(bot);
  const preset = usePreset()(bot);
  const brings = useBrings()(bot);
  const all = jobInfo(setup.job).tasks.map(taskInfo);
  // One that already runs stays in sight, so it can be switched off.
  const offered = all.filter(
    (one) =>
      !one.needsPreset ||
      isMade(one.id) ||
      brings(one.id) ||
      (preset !== "none" && isTaskOn(setup, one.id)),
  );
  const some = all.some((one) => one.needsPreset);
  return (
    <Panel name="background-tasks" title="Background tasks" aside={<LockedNote bot={bot} />}>
      <Moves as="ul" className="-my-1 rule-y">
        {offered.map((task) => (
          <BackgroundTask
            key={task.id}
            bot={bot}
            task={task}
            locked={task.needsPreset && preset !== "on"}
          />
        ))}
      </Moves>
      {some && preset === "none" ? (
        <div className="mt-2 rule-t pt-2.5">
          <NoPreset bot={bot} what="Pay out and Stars to spawners" />
        </div>
      ) : null}
    </Panel>
  );
}

/** What a task that's off is set to, as far as the person may know it. */
function offLine(setup: JobSetup, id: AnyTaskId, manages: boolean): string {
  if (id !== "payout") {
    return settingsLine(setup, id);
  }
  const { to, by } = setup.payout;
  if (to === "" && by === null) {
    return "not set up yet";
  }
  return manages ? settingsLine(setup, id) : "set up by its owner";
}

/** How the task `id` stands right now. */
function useTaskState(bot: Bot, setup: JobSetup, id: AnyTaskId, manages: boolean) {
  const { world } = useWorld();
  if (isMade(id)) {
    const { text, isRunning } = madeTaskState(bot, setup, id, world.clock);
    return { text, isRunning, today: null };
  }
  const state = taskState(bot, id, world.clock, {
    balance: isRead(world, bot, "balance"),
    stars: isRead(world, bot, "stars"),
    hunger: bodyOf(world, bot).hunger !== null,
  });
  // How much it has of what it waits for says the amount it waits for.
  const hides =
    id === "payout" && !manages && state.phase === "next" && setup.payout.by === "above";
  return {
    text: hides ? "when it has enough" : state.text,
    isRunning: state.phase === "running",
    today: manages ? doneToday(bot, id, id) : null,
  };
}

function BackgroundTask({
  bot,
  task: { id, name },
  locked,
}: {
  bot: Bot;
  task: TaskDeclaration;
  locked: boolean;
}) {
  const [setup, change] = useSetup(bot);
  const manages = useManages()(bot);
  const controls = useControls()(bot);
  const { presets } = useActivity();
  const [open, setOpen] = useState(false);
  const on = isTaskOn(setup, id);
  const wants = !on
    ? null
    : id === "payout"
      ? payoutWants(setup.payout)
      : isWholeTask(setup, id)
        ? null
        : "Say what it may take, then it begins.";
  const unready = wants !== null;
  const { text, isRunning, today } = useTaskState(bot, setup, id, manages);
  const canOpen = !locked && controls;
  return (
    <li data-name="background-task" data-key={id} className="flex flex-col gap-2 py-2.5">
      <div className="flex items-start gap-3">
        {controls ? (
          <Switch
            label={name}
            on={on}
            onChange={(next) => {
              const changed = withTaskOn(setup, id, next);
              change(changed);
              // What it can't begin without is asked for at once.
              setOpen(
                next &&
                  !locked &&
                  (id === "payout"
                    ? payoutWants(changed.payout) !== null
                    : !isWholeTask(changed, id)),
              );
            }}
          />
        ) : null}
        <div className="flex min-w-0 flex-1 flex-col">
          <span className="leading-7 font-semibold">
            {name}
            {controls ? null : on ? ", on" : ", off"}
          </span>
          <span
            data-name="task-state"
            className={cx(
              "text-note",
              unready
                ? "tone-warning tone-word"
                : on && isRunning
                  ? "font-semibold tone-info tone-word"
                  : "text-muted-foreground",
            )}
          >
            {on
              ? unready
                ? manages
                  ? wants
                  : "Its owner says who gets the money and when, then it begins."
                : [text, today].filter(Boolean).join(" · ")
              : offLine(setup, id, manages)}
          </span>
          {id === "payout" ? <LastPayout bot={bot} task={id} /> : null}
        </div>
        {canOpen ? (
          <Button
            variant="ghost"
            size="sm"
            data-name="settings-button"
            aria-label={`Settings of ${name}`}
            onClick={() => setOpen(true)}
          >
            Settings
            <ChevronRightIcon aria-hidden />
          </Button>
        ) : null}
      </div>
      <TaskProblem bot={bot} task={id} />
      {id === "payout" && on ? <presets.Unsure bot={bot} /> : null}
      {open && canOpen ? (
        <Sheet
          name="task-settings"
          title={`${bot.name}: ${name}`}
          onClose={() => setOpen(false)}
          footer={
            <Button className="flex-1" onClick={() => setOpen(false)}>
              Done
            </Button>
          }
        >
          {on ? null : (
            <p className="text-muted-foreground">It's off. What you set here is kept for later.</p>
          )}
          <Controls bot={bot} setup={setup} group={id} next="Next payout" onChange={change} />
          {id === "payout" || id === "stars" ? <presets.Types bot={bot} kind={id} /> : null}
        </Sheet>
      ) : null}
    </li>
  );
}
