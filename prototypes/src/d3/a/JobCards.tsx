// Option A, "Jobs, background tasks and quick actions": three cards for three kinds of things. The job is
// one of six, with its own setup and its own running view; the background tasks are switches; the quick
// actions are buttons.
import { ChevronDownIcon } from "lucide-react";
import { type ReactNode, useState } from "react";
import { useAppWindow } from "../../frame/window";
import type { Activity } from "../../shared/activity";
import { LastPayout } from "../../shared/bot/LastPayout";
import { openProblem, Problem } from "../../shared/bot/Problem";
import { isHere } from "../../shared/bot/state";
import { amount, count } from "../../shared/format";
import { ItemIcon } from "../../shared/icons";
import { Moves } from "../../shared/motion/Moves";
import { useComing } from "../../shared/motion/useComing";
import { NoPreset, PresetOff } from "../../shared/PresetOff";
import { usePreset } from "../../shared/preset";
import { Sheet } from "../../shared/Sheet";
import { Button, cx, Panel, Segmented, Switch } from "../../shared/ui";
import { priceOf, SPAWNER_STARS } from "../../shared/world/items";
import type { Bot } from "../../shared/world/types";
import { useWorld } from "../../shared/world/world";
import type { JobSetup } from "../own";
import { CardActions } from "../shared/CardActions";
import { Counters, Doing, TaskProblem } from "../shared/Doing";
import { AmountField, IntervalField, NumberField, PlayerField } from "../shared/fields";
import { ItemWindow } from "../shared/ItemPicker";
import { NowButton } from "../shared/NowButton";
import { SetUpLike, SetUpLikeNote } from "../shared/SetUpLike";
import { setupOf, useSetup } from "../shared/useSetup";
import { doneToday, lower, TASKS, taskState } from "../shared/words";
import { JobExample } from "./JobExample";
import { JobPicture } from "./JobPicture";
import {
  jobCounters,
  jobInfo,
  jobStatus,
  needsPreset,
  payoutWants,
  payoutWhen,
  settingsLine,
  wholeSetup,
} from "./jobs";
import { SetUpJob } from "./SetUpJob";

function Cards({ bot }: { bot: Bot }) {
  return (
    <>
      <JobCard bot={bot} />
      <BackgroundTasks bot={bot} />
      <QuickActions bot={bot} />
    </>
  );
}

function JobCard({ bot }: { bot: Bot }) {
  const { world } = useWorld();
  const [setup, change] = useSetup(bot, "a");
  const preset = usePreset()(bot);
  const [open, setOpen] = useState<"change" | "edit" | null>(null);
  const job = jobInfo(setup.job);
  const locked = job.needsPreset && preset !== "on";
  const spot = setup.spots[setup.job];
  return (
    <Panel
      name="job-card"
      title={`Job: ${job.name}`}
      aside={
        <Button
          data-name="change-job"
          variant="outline"
          size="sm"
          onClick={() => setOpen("change")}
        >
          Change job
        </Button>
      }
    >
      <div className="flex flex-col gap-3">
        <SetUpLikeNote bot={bot} />
        <div className="flex items-start gap-3">
          <JobPicture job={job.id} />
          <div className="flex min-w-0 flex-1 flex-col gap-1.5">
            <Doing bot={bot} idle={jobStatus(bot, world.clock)} />
            <p data-name="job-settings" className="text-note text-muted-foreground">
              Set to: {settingsLine(setup, setup.job)}
              {spot === undefined ? "" : ", on its spot"}
            </p>
          </div>
        </div>
        <Counters all={jobCounters(bot, world)} />
        <TaskProblem bot={bot} task={job.id} />
        {openProblem(bot, world) === null ? <Problem bot={bot} /> : null}
        {locked ? <PresetOff why="to change how it does this" /> : null}
        <div className="-mx-1 flex flex-wrap gap-1 rule-t pt-2">
          {locked ? null : (
            <Button
              data-name="settings-button"
              variant="ghost"
              size="sm"
              onClick={() => setOpen("edit")}
            >
              Settings
            </Button>
          )}
          <SetUpLike
            bot={bot}
            summary={(other) => wholeSetup(setupOf(other, "a"))}
            needsPreset={(other) => needsPreset(setupOf(other, "a"))}
            onTake={(other) =>
              change(
                { ...setupOf(other, "a"), spots: setup.spots },
                { phrase: `set ${bot.name} up like ${other.name}`, from: other.name },
              )
            }
          />
        </div>
      </div>
      {open === null ? null : (
        <SetUpJob bot={bot} edit={open === "edit"} onClose={() => setOpen(null)} />
      )}
    </Panel>
  );
}

type TaskId = "payout" | "eat" | "stars";

const BACKGROUND: readonly { id: TaskId; name: string; needsPreset: boolean }[] = [
  { id: "payout", name: "Pay out", needsPreset: true },
  { id: "eat", name: "Eat", needsPreset: false },
  { id: "stars", name: "Stars to spawners", needsPreset: true },
];

function BackgroundTasks({ bot }: { bot: Bot }) {
  const [setup] = useSetup(bot, "a");
  const preset = usePreset()(bot);
  // One that already runs stays in sight, so it can be switched off.
  const offered = BACKGROUND.filter(
    (one) => preset === "on" || !one.needsPreset || (preset === "off" && setup[one.id].on),
  );
  return (
    <Panel name="background-tasks" title="Background tasks">
      <Moves as="ul" className="-my-1 rule-y">
        {offered.map(({ id, name, needsPreset: needs }) => (
          <BackgroundTask
            key={id}
            bot={bot}
            id={id}
            name={name}
            locked={needs && preset !== "on"}
          />
        ))}
      </Moves>
      {preset === "off" ? (
        <div className="mt-2 rule-t pt-2.5">
          <PresetOff why="to pay out and to buy spawners" />
        </div>
      ) : null}
      {preset === "none" ? (
        <div className="mt-2 rule-t pt-2.5">
          <NoPreset bot={bot} what="Pay out and Stars to spawners" />
        </div>
      ) : null}
    </Panel>
  );
}

/** What a background task is set to. */
function taskSettings(setup: JobSetup, id: TaskId): string {
  switch (id) {
    case "payout":
      if (setup.payout.to === "" && setup.payout.by === null) {
        return "not set up yet";
      }
      return `to ${setup.payout.to === "" ? "nobody yet" : setup.payout.to}, ${payoutWhen(setup.payout)}`;
    case "eat":
      return `below ${setup.eat.below} of 20 hunger`;
    case "stars":
      return `from ${count(setup.stars.from)} stars`;
  }
}

function BackgroundTask({
  bot,
  id,
  name,
  locked,
}: {
  bot: Bot;
  id: TaskId;
  name: string;
  locked: boolean;
}) {
  const { world } = useWorld();
  const [setup, change] = useSetup(bot, "a");
  const [open, setOpen] = useState(false);
  const { on } = setup[id];
  const wants = id === "payout" && on ? payoutWants(setup.payout) : null;
  const unready = wants !== null;
  const state = taskState(bot, id, world.clock);
  const today = doneToday(bot, id, id);
  const shown = open || unready;
  const settings = useComing<HTMLDivElement>();
  return (
    <li data-name="background-task" data-key={id} className="flex flex-col gap-2 py-2.5">
      <div className="flex items-start gap-3">
        <Switch
          label={name}
          on={on}
          onChange={(next) => {
            change({ ...setup, [id]: { ...setup[id], on: next } });
            setOpen(next && !locked);
          }}
        />
        <div className="flex min-w-0 flex-1 flex-col">
          <span className="leading-7 font-semibold">{name}</span>
          <span
            className={cx(
              "text-note",
              unready
                ? "tone-warning tone-word"
                : state.phase === "running"
                  ? "font-semibold tone-info tone-word"
                  : "text-muted-foreground",
            )}
          >
            {!on
              ? taskSettings(setup, id)
              : (wants ?? [state.text, today].filter(Boolean).join(" · "))}
          </span>
          {id === "payout" ? <LastPayout bot={bot} task={id} /> : null}
        </div>
        {locked || unready ? null : (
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
      {shown && !locked ? (
        <div
          ref={settings}
          data-name="task-settings"
          className="flex flex-wrap gap-x-5 gap-y-3 surface-quiet p-3"
        >
          <TaskFields id={id} setup={setup} onChange={(next) => change(next)} />
        </div>
      ) : null}
    </li>
  );
}

function TaskFields({
  id,
  setup,
  onChange,
}: {
  id: TaskId;
  setup: JobSetup;
  onChange: (setup: JobSetup) => void;
}) {
  switch (id) {
    case "payout": {
      const { payout } = setup;
      const set = (more: Partial<JobSetup["payout"]>) =>
        onChange({ ...setup, payout: { ...payout, ...more } });
      return (
        <>
          <PlayerField label="To" value={payout.to} onChange={(to) => set({ to })} />
          <div className="flex flex-col gap-1">
            <span className="text-note font-semibold">When</span>
            <span className="self-start">
              <Segmented
                label="When it pays out"
                values={[
                  { value: "above", label: "Above an amount" },
                  { value: "every", label: "By time" },
                ]}
                value={payout.by}
                onChange={(by) => set({ by })}
              />
            </span>
          </div>
          {payout.by === null ? null : payout.by === "above" ? (
            <AmountField
              label="When it has more than"
              hint="It then sends everything it has."
              value={payout.above}
              onChange={(above) => set({ above })}
            />
          ) : (
            <IntervalField
              label="Every"
              hint="It sends everything it has."
              minutes={payout.every}
              onChange={(every) => set({ every })}
            />
          )}
        </>
      );
    }
    case "eat":
      return (
        <NumberField
          label="When hunger is below"
          unit="of 20"
          value={setup.eat.below}
          min={2}
          max={20}
          onChange={(below) => onChange({ ...setup, eat: { ...setup.eat, below } })}
        />
      );
    case "stars":
      return (
        <NumberField
          label="When it has"
          unit="stars"
          hint={`One spawner costs ${SPAWNER_STARS} stars.`}
          value={setup.stars.from}
          min={SPAWNER_STARS}
          max={100_000}
          step={SPAWNER_STARS}
          tooLow={`At least ${SPAWNER_STARS}: that's one spawner.`}
          onChange={(from) => onChange({ ...setup, stars: { ...setup.stars, from } })}
        />
      );
  }
}

type Asking = "sell" | "payout" | "held";

function QuickActions({ bot }: { bot: Bot }) {
  const { world, act } = useWorld();
  const { note } = useAppWindow();
  const [setup, change] = useSetup(bot, "a");
  const preset = usePreset()(bot);
  const [asking, setAsking] = useState<Asking | null>(null);
  if (preset === "none") {
    return (
      <Panel name="quick-actions" title="Quick actions">
        <NoPreset bot={bot} what="They" />
      </Panel>
    );
  }
  if (preset === "off") {
    return (
      <Panel name="quick-actions" title="Quick actions">
        <PresetOff why="to sell and pay out" />
      </Panel>
    );
  }
  if (!isHere(bot)) {
    return (
      <Panel name="quick-actions" title="Quick actions">
        <p className="text-muted-foreground">Sell, pay out and check while the bot is online.</p>
      </Panel>
    );
  }
  const now = (task: string) => act({ type: "now", bot: bot.name, task });
  const { turns } = bot;
  const held = bot.slots[bot.held] ?? null;
  const has = (key: string) => turns?.plan.tasks.some((task) => task.key === key) === true;
  // The held item asks for its price every time; in between the button shows how the last one goes.
  const heldRuns =
    turns?.turn?.key === "held" ||
    turns?.waiting.some((one) => one.key === "held") === true ||
    world.clock - (turns?.outcome.held?.at ?? Number.NEGATIVE_INFINITY) < 4 * world.speed;
  const waits = turns?.waiting.find((one) => one.clicked);
  const waiting = turns?.plan.tasks.find((task) => task.key === waits?.key);
  const button = (key: Asking, needsAnswer: boolean, label: string): ReactNode =>
    needsAnswer ? (
      <Button
        data-name="quick-action"
        variant="outline"
        size="sm"
        aria-label={`${label}, ${bot.name}`}
        onClick={() => {
          if (key === "held" && held === null) {
            note(`${bot.name} has nothing in its hand.`);
          } else {
            setAsking(key);
          }
        }}
      >
        {label}
      </Button>
    ) : (
      <NowButton bot={bot} task={key} label={label} name={`${label}, ${bot.name}`} />
    );
  return (
    <Panel name="quick-actions" title="Quick actions">
      <div className="flex flex-wrap gap-2">
        {button("sell", !has("sell"), "Sell now")}
        {button("payout", !has("payout"), "Pay out now")}
        <NowButton
          bot={bot}
          task="balance"
          label="Check balance"
          name={`Check balance, ${bot.name}`}
        />
        {button("held", !heldRuns, "Sell the held item at auction")}
      </div>
      {waiting === undefined || turns?.turn == null ? null : (
        <p className="mt-2 text-note text-muted-foreground">
          {TASKS[waiting.kind].now}: waiting, the bot is {lower(TASKS[turns.turn.kind].doing)}.
        </p>
      )}
      <TaskProblemUnlessShown bot={bot} setup={setup} />
      {asking === "sell" ? (
        <ItemWindow
          bot={bot}
          title="What should it sell?"
          picked={[]}
          onDone={(items) => {
            setAsking(null);
            if (items.length > 0) {
              change({ ...setup, sell: { ...setup.sell, items } });
              now("sell");
            }
          }}
        />
      ) : null}
      {asking === "payout" ? (
        <PayoutSheet
          onClose={() => setAsking(null)}
          onPay={(to) => {
            setAsking(null);
            change({ ...setup, payout: { ...setup.payout, to } });
            now("payout");
          }}
        />
      ) : null}
      {asking === "held" && held !== null ? (
        <HeldSheet
          bot={bot}
          price={setup.heldPrices[held.name] ?? priceOf(held.name) * held.count}
          onClose={() => setAsking(null)}
          onList={(price) => {
            setAsking(null);
            change({ ...setup, heldPrices: { ...setup.heldPrices, [held.name]: price } });
            now("held");
          }}
        />
      ) : null}
    </Panel>
  );
}

/** A quick payout's problem has no switch to stand on while the background task is off. */
function TaskProblemUnlessShown({ bot, setup }: { bot: Bot; setup: JobSetup }) {
  return setup.payout.on ? null : (
    <div className="mt-2 empty:hidden">
      <TaskProblem bot={bot} task="payout" />
    </div>
  );
}

function PayoutSheet({ onClose, onPay }: { onClose: () => void; onPay: (to: string) => void }) {
  const [to, setTo] = useState("");
  return (
    <Sheet
      name="payout-window"
      title="Pay out now"
      onClose={onClose}
      footer={
        <Button className="flex-1" disabled={to === ""} onClick={() => onPay(to)}>
          {to === "" ? "Say who gets it first" : `Send everything to ${to}`}
        </Button>
      }
    >
      <p className="text-muted-foreground">It sends everything it has to one player.</p>
      <PlayerField label="To" value={to} onChange={setTo} />
    </Sheet>
  );
}

function HeldSheet({
  bot,
  price,
  onClose,
  onList,
}: {
  bot: Bot;
  price: number;
  onClose: () => void;
  onList: (price: number) => void;
}) {
  const [wanted, setWanted] = useState(price);
  const held = bot.slots[bot.held] ?? null;
  if (held === null) {
    return null;
  }
  return (
    <Sheet
      name="auction-window"
      title="Sell the held item at auction"
      onClose={onClose}
      footer={
        <Button className="flex-1" onClick={() => onList(wanted)}>
          List it for {amount(wanted)}
        </Button>
      }
    >
      <div className="flex items-center gap-3 surface-card pad-card">
        <ItemIcon name={held.icon} className="size-8" />
        <span className="font-semibold">
          {held.name} × {held.count}
        </span>
      </div>
      <AmountField label="For all of it" value={wanted} onChange={setWanted} />
    </Sheet>
  );
}

export const JOBS_ACTIVITY: Activity = {
  name: (bot) => jobInfo(setupOf(bot, "a").job).name,
  line: jobStatus,
  Cards,
  CardActions,
  workshop: {
    intro:
      "Scripts and custom jobs. A custom job stands beside the six when somebody changes a job.",
    row: "How a script becomes a custom job",
    about:
      "A script says its name, one line about itself, and its settings. The app makes a custom job of it.",
    Example: JobExample,
  },
};
