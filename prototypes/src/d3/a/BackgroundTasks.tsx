// What runs beside the job: a switch for each task the job can have, its state in a line, and its
// settings under it. A task the job can't have isn't here at all; it stays as it was set, and is back
// with the next job that can have it.
import { ChevronDownIcon } from "lucide-react";
import { useState } from "react";
import { useControls, useManages } from "../../frame/rights";
import { useActivity } from "../../shared/activity";
import { LastPayout } from "../../shared/bot/LastPayout";
import { LockedNote } from "../../shared/locked";
import { Moves } from "../../shared/motion/Moves";
import { useComing } from "../../shared/motion/useComing";
import { NoPreset, PresetOff } from "../../shared/PresetOff";
import { useBrings, usePreset } from "../../shared/preset";
import { Button, cx, Panel, Switch } from "../../shared/ui";
import { bodyOf, isRead } from "../../shared/world/facts";
import type { Bot } from "../../shared/world/types";
import { useWorld } from "../../shared/world/world";
import type { JobSetup } from "../own";
import { TaskProblem } from "../shared/Doing";
import { useSetup } from "../shared/useSetup";
import { doneToday, taskState } from "../shared/words";
import { Controls } from "./Controls";
import { jobInfo, TASKS_BESIDE, type TaskDeclaration, type TaskId } from "./declared";
import { payoutWants, settingsLine } from "./jobs";

export function BackgroundTasks({ bot }: { bot: Bot }) {
  const [setup] = useSetup(bot, "a");
  const preset = usePreset()(bot);
  const brings = useBrings()(bot);
  const all = jobInfo(setup.job).tasks.map((id) => TASKS_BESIDE[id]);
  // One that already runs stays in sight, so it can be switched off.
  const offered = all.filter(
    (one) => !one.needsPreset || brings(one.id) || (preset !== "none" && setup[one.id].on),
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
      {some && preset === "off" ? (
        <div className="mt-2 rule-t pt-2.5">
          <PresetOff bot={bot} why="to pay out and to buy spawners" />
        </div>
      ) : null}
      {some && preset === "none" ? (
        <div className="mt-2 rule-t pt-2.5">
          <NoPreset bot={bot} what="Pay out and Stars to spawners" />
        </div>
      ) : null}
    </Panel>
  );
}

/** What a task that's off is set to, as far as the person may know it. */
function offLine(setup: JobSetup, id: TaskId, manages: boolean): string {
  if (id !== "payout") {
    return settingsLine(setup, id);
  }
  const { to, by } = setup.payout;
  if (to === "" && by === null) {
    return "not set up yet";
  }
  return manages ? settingsLine(setup, id) : "set up by its owner";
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
  const { world } = useWorld();
  const [setup, change] = useSetup(bot, "a");
  const manages = useManages()(bot);
  const controls = useControls()(bot);
  const presets = useActivity()?.presets;
  const [open, setOpen] = useState(false);
  const { on } = setup[id];
  const wants = id === "payout" && on ? payoutWants(setup.payout) : null;
  const unready = wants !== null;
  const state = taskState(bot, id, world.clock, {
    balance: isRead(world, bot, "balance"),
    stars: isRead(world, bot, "stars"),
    hunger: bodyOf(world, bot).hunger !== null,
  });
  const today = doneToday(bot, id, id);
  const shown = (open || unready) && !locked && controls;
  const settings = useComing<HTMLDivElement>();
  // How much it has of what it waits for says the amount it waits for.
  const hides =
    id === "payout" && !manages && state.phase === "next" && setup.payout.by === "above";
  const says = [hides ? "when it has enough" : state.text, manages ? today : null];
  return (
    <li data-name="background-task" data-key={id} className="flex flex-col gap-2 py-2.5">
      <div className="flex items-start gap-3">
        {controls ? (
          <Switch
            label={name}
            on={on}
            onChange={(next) => {
              change({ ...setup, [id]: { ...setup[id], on: next } });
              setOpen(next && !locked);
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
                : state.phase === "running"
                  ? "font-semibold tone-info tone-word"
                  : "text-muted-foreground",
            )}
          >
            {on
              ? unready
                ? manages
                  ? wants
                  : "Its owner says who gets the money and when, then it begins."
                : says.filter(Boolean).join(" · ")
              : offLine(setup, id, manages)}
          </span>
          {id === "payout" ? <LastPayout bot={bot} task={id} /> : null}
        </div>
        {locked || unready || !controls ? null : (
          <Button
            variant="ghost"
            size="sm"
            data-name="settings-button"
            aria-expanded={open}
            aria-label={`Settings of ${name}`}
            onClick={() => setOpen(!open)}
          >
            Settings
            <ChevronDownIcon aria-hidden className={cx("motion-turn", open && "rotate-180")} />
          </Button>
        )}
      </div>
      <TaskProblem bot={bot} task={id} />
      {id === "payout" && on && presets !== undefined ? <presets.Unsure bot={bot} /> : null}
      {shown ? (
        <div
          ref={settings}
          data-name="task-settings"
          className="flex flex-wrap gap-x-5 gap-y-3 surface-quiet p-3"
        >
          <Controls bot={bot} setup={setup} group={id} next="Next payout" onChange={change} />
          {presets !== undefined && (id === "payout" || id === "stars") ? (
            <presets.Types bot={bot} kind={id} />
          ) : null}
        </div>
      ) : null}
    </li>
  );
}
