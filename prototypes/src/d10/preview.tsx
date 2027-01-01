// What a friend sees of a job that's being made: in the list it's picked from, while it's set up, and on the bot's
// page. It's drawn from the same parts as the real thing, so it can't look better than it will.
import { type ReactNode, useState } from "react";
import { Controls } from "../d3/a/Controls";
import { type JobDeclaration, taskInfo } from "../d3/a/declared";
import { PictureSlot } from "../d3/a/JobSlot";
import { settingsLine } from "../d3/a/jobs";
import { PLAIN_JOBS } from "../d3/a/plan";
import type { JobSetup } from "../d3/own";
import { Counters } from "../d3/shared/Doing";
import { capital } from "../shared/format";
import { Segmented, Switch } from "../shared/ui";
import { postHere } from "../shared/world/post";
import type { Bot, MadeJobId } from "../shared/world/types";
import { ActionButton } from "./MadeButtons";
import { filled, gapWords } from "./rhai/play";
import { draftId } from "./shelf";
import { isTask, type Made, type Says, type Values } from "./types";

/** What `bot` would be set to with the job that's being made. */
export function draftSetup(made: Made, bot: Bot, values: Values = {}): JobSetup {
  const id = draftId(made.id);
  const spot = made.settings.find(({ kind }) => kind === "spot");
  const here =
    spot?.kind === "spot" && bot.turns !== null ? { spot: postHere(bot.turns, spot.block) } : {};
  return {
    ...PLAIN_JOBS,
    job: isTask(made) ? "afk" : (id as MadeJobId),
    made: { [id]: { ...here, ...values } },
  };
}

const SAMPLES = { number: 64, money: 124_800, item: "minecraft:sweet_berries", down: 1_122_000 };
/** A sentence with something in its gaps. */
export const sampleOf = ({ text, gaps }: Says): string =>
  filled(
    text === "" ? "…" : text,
    Object.fromEntries(
      Object.entries(gaps).map(([gap, is]) => [gap, gapWords(is, SAMPLES[is], 0)]),
    ),
  );

/** Its row under "Change job". */
export function InTheList({ made }: { made: Made }) {
  return (
    <div className="flex w-full items-center gap-3 surface-choice p-2.5 text-left">
      <PictureSlot item={made.picture} />
      <span className="flex min-w-0 flex-1 flex-col gap-0.5">
        <span className="font-semibold">{made.name === "" ? "No name yet" : made.name}</span>
        <span className="text-muted-foreground">
          {made.line === "" ? "What it does" : made.line}
        </span>
      </span>
    </div>
  );
}

/** Its settings, as somebody fills them in. What's tried here is kept nowhere. */
export function SettingUp({ made, bot }: { made: Made; bot: Bot }) {
  const [values, setValues] = useState<Values>({});
  const id = draftId(made.id);
  return made.settings.length === 0 ? (
    <p className="text-muted-foreground">Nothing to set: it begins at once.</p>
  ) : (
    <div className="flex flex-col gap-4">
      <Controls
        bot={bot}
        setup={draftSetup(made, bot, values)}
        group={id as MadeJobId}
        next="Next"
        onChange={(next) => setValues(next.made[id] ?? {})}
      />
    </div>
  );
}

/** What stands in its card on a bot's page; `Says` and `Numbers` can be drawn by somebody else. */
export function JobCardView({
  made,
  bot,
  says,
  numbers,
}: {
  made: Made;
  bot: Bot;
  says?: ReactNode;
  numbers?: ReactNode;
}) {
  const setup = draftSetup(made, bot);
  const line = capital(settingsLine(setup, draftId(made.id) as MadeJobId));
  return (
    <div className="flex flex-col gap-3 surface-card pad-card">
      <span className="type-section">Job: {made.name === "" ? "No name yet" : made.name}</span>
      <div className="flex items-start gap-3">
        <PictureSlot item={made.picture} />
        <div className="flex min-w-0 flex-1 flex-col gap-1">
          {says ?? <span>{made.says[0] === undefined ? "Running" : sampleOf(made.says[0])}</span>}
          {line === "" ? null : (
            <span className="text-note text-muted-foreground">Set to: {line}</span>
          )}
        </div>
      </div>
      {numbers ?? (
        <Counters
          all={made.counts.map(({ label, is }) => ({
            label: label === "" ? "No name yet" : label,
            value: is === "money" ? "124,8K" : "96",
          }))}
        />
      )}
    </div>
  );
}

const nothing = () => {};
export function TasksView({ made }: { made: Made }) {
  return (
    <div className="flex flex-col gap-1 surface-card pad-card">
      <span className="type-section">Background tasks</span>
      <ul className="rule-y">
        {made.tasks.map((id) => (
          <li key={id} className="flex items-center gap-3 py-2">
            <Switch label={nameOf(id)} on={false} onChange={nothing} />
            <span className="font-semibold">{nameOf(id)}</span>
          </li>
        ))}
      </ul>
    </div>
  );
}
const nameOf = (id: string) => taskInfo(id as JobDeclaration["tasks"][number]).name;

export function ActionsView({ made }: { made: Made }) {
  return (
    <div className="flex flex-col gap-2 surface-card pad-card">
      <span className="type-section">Quick actions</span>
      <span className="flex flex-wrap gap-2">
        {made.actions.map((one) => (
          <ActionButton key={one.key} action={one} onPress={nothing} />
        ))}
      </span>
    </div>
  );
}

function OnThePage({ made, bot }: { made: Made; bot: Bot }) {
  return isTask(made) ? (
    <div className="flex items-start gap-3 surface-card pad-card">
      <Switch label={made.name} on onChange={nothing} />
      <span className="flex min-w-0 flex-1 flex-col">
        <span className="leading-7 font-semibold">
          {made.name === "" ? "No name yet" : made.name}
        </span>
        <span className="text-note text-muted-foreground">
          {made.wants === "asked" ? "when somebody presses its button" : "next in 6:40"}
        </span>
      </span>
    </div>
  ) : (
    <>
      <JobCardView made={made} bot={bot} />
      {made.tasks.length === 0 ? null : <TasksView made={made} />}
      {made.actions.length === 0 ? null : <ActionsView made={made} />}
    </>
  );
}

type View = "list" | "set" | "page";

/** The live preview beside what's being written. */
export function Preview({ made, bot }: { made: Made; bot: Bot }) {
  const [view, setView] = useState<View>(isTask(made) ? "page" : "list");
  const views: readonly { value: View; label: string }[] = [
    ...(isTask(made) ? [] : [{ value: "list" as const, label: "In the list" }]),
    { value: "set", label: "Setting it up" },
    { value: "page", label: "Bot's page" },
  ];
  return (
    <section
      data-name="preview"
      aria-label="What a friend sees"
      className="flex flex-col gap-3 surface-quiet p-3"
    >
      <div className="flex flex-wrap items-center justify-between gap-2">
        <h2 className="type-section">What a friend sees</h2>
        <Segmented label="Where" values={views} value={view} onChange={setView} />
      </div>
      {view === "list" ? (
        <InTheList made={made} />
      ) : view === "set" ? (
        <SettingUp made={made} bot={bot} />
      ) : (
        <div inert className="flex flex-col gap-3">
          <OnThePage made={made} bot={bot} />
        </div>
      )}
    </section>
  );
}
