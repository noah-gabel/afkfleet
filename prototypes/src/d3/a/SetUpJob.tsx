// "Change job": the catalogue, then the chosen job's setup, drawn from what the job declares. What needs a
// whole window of items is a step of its own, everything else is one more. A job that was set up before
// comes back as it was left, with its background tasks, in one click. "Settings" shows all of it at once.
import { useState } from "react";
import { useManages } from "../../frame/rights";
import { useAppWindow } from "../../frame/window";
import { useActivity } from "../../shared/activity";
import { isHere } from "../../shared/bot/state";
import { capital, listed } from "../../shared/format";
import { NoPreset, PresetOff } from "../../shared/PresetOff";
import { useBrings, usePreset } from "../../shared/preset";
import { Sheet } from "../../shared/Sheet";
import { StepHead } from "../../shared/StepHead";
import { Button } from "../../shared/ui";
import { serverNameOf } from "../../shared/world/jobs";
import { postHere } from "../../shared/world/post";
import type { Bot, JobId } from "../../shared/world/types";
import type { JobSetup } from "../own";
import { PriceList } from "../shared/Prices";
import { useSetup } from "../shared/useSetup";
import { Controls, ItemStep } from "./Controls";
import {
  type Control,
  isWhole,
  JOBS,
  jobInfo,
  missing,
  needsManage,
  settingOf,
  shownOf,
  withSetting,
} from "./declared";
import { JobSlot, PictureSlot } from "./JobSlot";
import { besideOf, besideWords, settingsLine } from "./jobs";

/** Where the sheet is: the catalogue, a job's saved settings, one of its steps, or all at once. */
type At =
  | { view: "catalogue" }
  | { view: "saved"; job: JobId }
  | { view: "step"; job: JobId; step: number }
  | { view: "all"; job: JobId };

/** What a job's own time comes round for, before it: "Next listing". */
const NEXT = "Lists next";

/** `setup` with a spot for `job`, where the bot is now: nobody has to set it. */
function withSpot(setup: JobSetup, job: JobId, bot: Bot): JobSetup {
  const control = jobInfo(job).settings.find((one) => one.kind === "spot");
  return control?.kind !== "spot" || bot.turns === null || settingOf(setup, job, "spot") !== null
    ? setup
    : withSetting(setup, job, "spot", postHere(bot.turns, control.block));
}

const isLarge = (control: Control) => control.kind === "item" || control.kind === "price";

/** The steps of a job's setup: one for each choice of items, and one for all that's left. */
function stepsOf(setup: JobSetup, job: JobId): readonly (Control | "others")[] {
  const shown = shownOf(setup, job);
  return [
    ...shown.filter(isLarge),
    ...(shown.some((one) => !isLarge(one)) ? ["others" as const] : []),
  ];
}

/** D6: it's a new bot's first job, one step of a few. */
export interface FirstJob {
  /** Which step this is: "Step 5 of 6". */
  mark: string;
  onBack: () => void;
  onDone: () => void;
}

export function SetUpJob({
  bot,
  edit,
  first,
  onClose,
}: {
  bot: Bot;
  /** The current job's settings, without the catalogue. */
  edit: boolean;
  first?: FirstJob;
  onClose: () => void;
}) {
  const [setup, change] = useSetup(bot, "a");
  const { note } = useAppWindow();
  const preset = usePreset()(bot);
  const brings = useBrings()(bot);
  const activity = useActivity();
  const presets = activity?.presets;
  // D8: what a Bedrock bot can't do is said where the job is chosen.
  const unfit = activity?.bedrock?.unfit;
  const alsoHas = activity?.bedrock?.alsoHas(bot) ?? [];
  const manages = useManages()(bot);
  // A new bot has never had a job, whatever its setup begins with.
  const [draft, setDraft] = useState<JobSetup>(() =>
    withSpot(first === undefined ? setup : { ...setup, known: [] }, setup.job, bot),
  );
  const [at, setAt] = useState<At>(edit ? { view: "all", job: setup.job } : { view: "catalogue" });
  const on = isHere(bot);

  const finish = (job: JobId) => {
    const next: JobSetup = {
      ...draft,
      job,
      known: draft.known.includes(job) ? draft.known : [...draft.known, job],
    };
    if (first !== undefined) {
      change(next, { phrase: `gave ${bot.name} the job ${jobInfo(job).name}` });
      first.onDone();
      return;
    }
    const phrase =
      job === setup.job
        ? `changed ${bot.name}'s settings for ${jobInfo(job).name}`
        : `changed ${bot.name}'s job from ${jobInfo(setup.job).name} to ${jobInfo(job).name}`;
    // Pressed without a change, there's nothing to restart and nothing to write down.
    if (JSON.stringify(next) !== JSON.stringify(setup)) {
      change(next, { phrase });
      if (!on) {
        note(
          bot.state === "approval"
            ? `Saved. ${bot.name} begins with it once it's approved.`
            : `Saved. ${bot.name} begins when you start it.`,
        );
      }
    }
    onClose();
  };

  if (at.view === "catalogue") {
    const canDo = (job: JobId) => (job !== "sell" && job !== "auction") || brings(job);
    const offered = JOBS.filter((job) => canDo(job.id));
    const missed = preset === "on" ? JOBS.filter((job) => !canDo(job.id)) : [];
    const server = serverNameOf(bot);
    const choose = (job: JobId) => {
      setDraft(withSpot(draft, job, bot));
      if (jobInfo(job).settings.length === 0) {
        finish(job);
      } else if (draft.known.includes(job)) {
        setAt({ view: "saved", job });
      } else {
        setAt({ view: "step", job, step: 0 });
      }
    };
    return (
      <Sheet
        name="job-choices"
        title={`What is ${bot.name}'s job?`}
        wide
        onClose={onClose}
        {...(first === undefined
          ? {}
          : {
              mark: first.mark,
              footer: (
                <Button variant="outline" onClick={first.onBack}>
                  Back
                </Button>
              ),
            })}
      >
        {first === undefined ? null : (
          <p className="text-muted-foreground">
            You can change it at any time. AFK is the simplest to begin with.
          </p>
        )}
        <ul className="flex flex-col gap-2">
          {offered.map((job) => {
            const isNow = first === undefined && job.id === setup.job;
            const saved = !isNow && draft.known.includes(job.id) && job.settings.length > 0;
            // Only its owner can give it what it needs, a price for example.
            const waits =
              !manages &&
              job.settings.some((one) => needsManage(one) && missing(draft, job.id, one) !== null);
            const fit = unfit?.(bot, job.id) ?? null;
            const cannot = fit?.is === "not";
            return (
              <li key={job.id}>
                <button
                  type="button"
                  data-name="job-choice"
                  aria-current={isNow ? "true" : undefined}
                  data-fit={fit?.is}
                  disabled={waits || cannot}
                  onClick={() => choose(job.id)}
                  className="flex w-full items-center gap-3 surface-choice p-2.5 text-left disabled:opacity-60"
                >
                  <JobSlot bot={bot} setup={draft} job={job.id} />
                  <span className="flex min-w-0 flex-1 flex-col gap-0.5">
                    <span className="font-semibold">
                      {job.name}
                      {isNow ? (
                        <span className="font-normal text-muted-foreground"> · its job now</span>
                      ) : null}
                    </span>
                    <span className="text-muted-foreground">{job.about ?? job.line}</span>
                    {fit === null ? null : (
                      <span data-name="job-fit" className="text-note">
                        <span className="font-semibold">
                          {cannot
                            ? "Not for a Bedrock bot here. "
                            : "Not known for a Bedrock bot. "}
                        </span>
                        {fit.words}
                      </span>
                    )}
                    {waits ? (
                      <span className="text-note text-muted-foreground">
                        Its owner sets the prices first.
                      </span>
                    ) : saved ? (
                      <span className="text-note text-muted-foreground">
                        Set up before: {settingsLine(draft, job.id)}
                      </span>
                    ) : null}
                  </span>
                </button>
              </li>
            );
          })}
          {alsoHas.map((job) => (
            <li key={job.name}>
              <button
                type="button"
                data-name="job-choice"
                data-fit="not"
                disabled
                className="flex w-full items-center gap-3 surface-choice p-2.5 text-left disabled:opacity-60"
              >
                <PictureSlot item={job.item} />
                <span className="flex min-w-0 flex-1 flex-col gap-0.5">
                  <span className="font-semibold">{job.name}</span>
                  <span className="text-muted-foreground">{job.line}</span>
                  <span data-name="job-fit" className="text-note">
                    <span className="font-semibold">Not for a Bedrock bot here. </span>
                    {job.needs}
                  </span>
                </span>
              </button>
            </li>
          ))}
        </ul>
        {preset === "off" ? <PresetOff bot={bot} why="to sell and to auction" /> : null}
        {preset === "none" ? <NoPreset bot={bot} what="Sell and Auction" /> : null}
        {missed.length === 0 ? null : (
          <p data-name="not-known" className="text-muted-foreground">
            {missed.map((job) => job.name).join(" and ")}: not on {server}, as far as its preset
            knows.
          </p>
        )}
        {presets === undefined || preset !== "on" ? null : <presets.Types bot={bot} kind={null} />}
      </Sheet>
    );
  }

  const { job } = at;
  const { name, settings } = jobInfo(job);
  const title = `${bot.name}'s job: ${name}`;
  const back = () => setAt({ view: "catalogue" });
  const start =
    first !== undefined ? "Next" : on && !(edit && job === setup.job) ? "Start" : "Save";
  // D9: what the job types on the account, and the note on the server's rules, where it's set.
  const types =
    presets !== undefined && (job === "sell" || job === "auction") ? (
      <presets.Types bot={bot} kind={job} />
    ) : null;

  if (at.view === "saved") {
    const beside = besideWords({ ...draft, job }, manages);
    return (
      <Sheet
        name="job-setup"
        title={title}
        onClose={onClose}
        footer={
          <>
            <Button variant="outline" onClick={back}>
              Back
            </Button>
            <Button className="flex-1" onClick={() => finish(job)}>
              {start}
            </Button>
          </>
        }
      >
        <div className="flex items-start gap-3">
          <JobSlot bot={bot} setup={draft} job={job} />
          <StepHead title="As you left it" line={`${capital(settingsLine(draft, job))}.`} />
        </div>
        {beside === "" ? null : (
          <p data-name="comes-back" className="text-muted-foreground">
            {besideOf({ ...draft, job }).length === 1
              ? "Its background task comes back too: "
              : "Its background tasks come back too: "}
            {beside}.
          </p>
        )}
        <Button
          variant="outline"
          className="self-start"
          onClick={() => setAt({ view: "all", job })}
        >
          Change the settings
        </Button>
        {types}
      </Sheet>
    );
  }

  if (at.view === "all") {
    const wants = settings.map((one) => missing(draft, job, one)).find((one) => one !== null);
    return (
      <Sheet
        name="job-setup"
        title={edit ? `${bot.name}'s settings for ${name}` : title}
        onClose={onClose}
        footer={
          <>
            {edit ? null : (
              <Button variant="outline" onClick={() => setAt({ view: "saved", job })}>
                Back
              </Button>
            )}
            <Button className="flex-1" disabled={!isWhole(draft, job)} onClick={() => finish(job)}>
              {wants ?? start}
            </Button>
          </>
        }
      >
        <Controls bot={bot} setup={draft} group={job} next={NEXT} onChange={setDraft} />
        {types}
      </Sheet>
    );
  }

  const steps = stepsOf(draft, job);
  const step = steps[at.step];
  if (step === undefined) {
    return null;
  }
  const last = at.step === steps.length - 1;
  const wants = step === "others" ? null : missing(draft, job, step);
  return (
    <Sheet
      name="job-setup"
      title={title}
      {...(first !== undefined
        ? { mark: first.mark }
        : steps.length > 1
          ? { mark: `Step ${at.step + 1} of ${steps.length}` }
          : {})}
      wide={step !== "others"}
      onClose={onClose}
      footer={
        <>
          <Button
            variant="outline"
            onClick={() =>
              at.step === 0 ? back() : setAt({ view: "step", job, step: at.step - 1 })
            }
          >
            Back
          </Button>
          <Button
            className="flex-1"
            disabled={wants !== null}
            onClick={() => (last ? finish(job) : setAt({ view: "step", job, step: at.step + 1 }))}
          >
            {wants ?? (last ? start : "Next")}
          </Button>
        </>
      }
    >
      <Step
        key={step === "others" ? step : step.key}
        step={step}
        bot={bot}
        job={job}
        draft={draft}
        onChange={setDraft}
      />
      {last ? types : null}
    </Sheet>
  );
}

/** What's picked in an item step, or what may be. */
function pickedLine(control: Control, value: unknown): string {
  const names = Array.isArray(value) ? (value as string[]) : value === null ? [] : [`${value}`];
  if (control.kind !== "item" || names.length > 0) {
    return `${capital(listed(names, control.kind === "item" && control.blocks ? "blocks" : "items"))}, and nothing else.`;
  }
  return control.needed
    ? control.many
      ? "Pick one or more. It keeps everything else."
      : "Pick one."
    : "Pick some, or go on: then it takes whatever is in front of it.";
}

function Step({
  step,
  bot,
  job,
  draft,
  onChange,
}: {
  step: Control | "others";
  bot: Bot;
  job: JobId;
  draft: JobSetup;
  onChange: (draft: JobSetup) => void;
}) {
  if (step === "others") {
    return (
      <>
        <StepHead title="How it goes about it" line="All of it can be changed later." />
        <Controls
          bot={bot}
          setup={draft}
          group={job}
          next={NEXT}
          only={(control) => !isLarge(control)}
          onChange={onChange}
        />
      </>
    );
  }
  const value = settingOf(draft, job, step.key);
  const set = (next: unknown) => onChange(withSetting(draft, job, step.key, next));
  if (step.kind === "item") {
    return (
      <>
        <StepHead title={step.asks} line={pickedLine(step, value)} />
        <ItemStep bot={bot} control={step} value={value} onChange={set} />
      </>
    );
  }
  return step.kind === "price" ? (
    <>
      <StepHead title={step.asks} line={step.hint ?? ""} />
      <PriceList bot={bot} prices={value as Readonly<Record<string, number>>} onChange={set} />
    </>
  ) : null;
}
