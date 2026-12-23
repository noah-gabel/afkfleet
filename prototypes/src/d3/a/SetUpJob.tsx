// "Change job": the catalogue, then the chosen job's guided setup, one question at a time. A job that was
// set up before shows what it had and starts from there, so going back to it takes one click.
import { type ReactNode, useEffect, useRef, useState } from "react";
import { useAppWindow } from "../../frame/window";
import { capital, listed } from "../../shared/format";
import { NoPreset, PresetOff } from "../../shared/PresetOff";
import { usePreset } from "../../shared/preset";
import { Sheet } from "../../shared/Sheet";
import { Button, Segmented, Switch } from "../../shared/ui";
import type { Bot, JobId } from "../../shared/world/types";
import type { JobSetup } from "../own";
import { NumberField } from "../shared/fields";
import { ItemPicker } from "../shared/ItemPicker";
import { PriceList } from "../shared/Prices";
import { SpotPicker } from "../shared/Spot";
import { useSetup } from "../shared/useSetup";
import { JobPicture } from "./JobPicture";
import { JOBS, jobInfo, type StepId, settingsLine } from "./jobs";

/** Where the sheet is: the catalogue, a job's saved settings, or one of its steps. */
type At =
  | { view: "catalogue" }
  | { view: "saved"; job: JobId }
  | { view: "step"; job: JobId; step: number };

export function SetUpJob({
  bot,
  edit,
  onClose,
}: {
  bot: Bot;
  /** The current job's settings, without the catalogue. */
  edit: boolean;
  onClose: () => void;
}) {
  const [setup, change] = useSetup(bot, "a");
  const { note } = useAppWindow();
  const preset = usePreset()(bot);
  const [draft, setDraft] = useState<JobSetup>(setup);
  const [at, setAt] = useState<At>(
    edit ? { view: "step", job: setup.job, step: 0 } : { view: "catalogue" },
  );
  const on = bot.state === "online";

  const finish = (job: JobId) => {
    const next: JobSetup = {
      ...draft,
      job,
      known: draft.known.includes(job) ? draft.known : [...draft.known, job],
    };
    const phrase =
      job === setup.job
        ? `changed ${bot.name}'s settings for ${jobInfo(job).name}`
        : `changed ${bot.name}'s job from ${jobInfo(setup.job).name} to ${jobInfo(job).name}`;
    change(next, { phrase });
    if (!on) {
      note(`Saved. ${bot.name} begins when you start it.`);
    }
    onClose();
  };

  if (at.view === "catalogue") {
    const offered = JOBS.filter((job) => preset === "on" || !job.needsPreset);
    return (
      <Sheet title={`What is ${bot.name}'s job?`} wide onClose={onClose}>
        <ul className="flex flex-col gap-2">
          {offered.map((job) => {
            const saved = draft.known.includes(job.id);
            return (
              <li key={job.id}>
                <button
                  type="button"
                  aria-current={job.id === setup.job ? "true" : undefined}
                  onClick={() =>
                    setAt(
                      saved
                        ? { view: "saved", job: job.id }
                        : { view: "step", job: job.id, step: 0 },
                    )
                  }
                  className="flex w-full items-center gap-3 rounded-lg border bg-card p-2.5 text-left hover:bg-accent aria-[current=true]:border-primary"
                >
                  <JobPicture job={job.id} />
                  <span className="flex min-w-0 flex-1 flex-col gap-0.5">
                    <span className="font-semibold">
                      {job.name}
                      {job.id === setup.job ? (
                        <span className="font-normal text-muted-foreground"> · its job now</span>
                      ) : null}
                    </span>
                    <span className="text-muted-foreground">{job.about}</span>
                    {saved && job.id !== "afk" ? (
                      <span className="text-[0.8rem] text-muted-foreground">
                        Set up before: {settingsLine(draft, job.id)}
                      </span>
                    ) : null}
                  </span>
                </button>
              </li>
            );
          })}
        </ul>
        {preset === "off" ? <PresetOff why="to sell and to auction" /> : null}
        {preset === "none" ? <NoPreset bot={bot} what="Sell and Auction" /> : null}
      </Sheet>
    );
  }

  const { job } = at;
  const { name, steps } = jobInfo(job);
  const back = () => setAt({ view: "catalogue" });
  const start = on && !(edit && job === setup.job) ? "Start" : "Save";

  if (at.view === "saved" && steps.length > 1) {
    return (
      <Sheet
        title={name}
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
        <JobPicture job={job} />
        <StepHead title="As you left it" line={`${capital(settingsLine(draft, job))}.`} />
        <Button
          variant="outline"
          className="self-start"
          onClick={() => setAt({ view: "step", job, step: 0 })}
        >
          Change the settings
        </Button>
      </Sheet>
    );
  }

  const step = at.view === "step" ? at.step : 0;
  const id = steps[step];
  if (id === undefined) {
    return null;
  }
  const last = step === steps.length - 1;
  const missing = missingIn(id, draft);
  return (
    <Sheet
      title={name}
      {...(steps.length > 1 ? { mark: `Step ${step + 1} of ${steps.length}` } : {})}
      wide={id === "sell-items" || id === "blocks" || id === "block" || id === "holds"}
      onClose={onClose}
      footer={
        <>
          {step === 0 && edit ? null : (
            <Button
              variant="outline"
              onClick={() => (step === 0 ? back() : setAt({ view: "step", job, step: step - 1 }))}
            >
              Back
            </Button>
          )}
          <Button
            className="flex-1"
            disabled={missing !== null}
            onClick={() => (last ? finish(job) : setAt({ view: "step", job, step: step + 1 }))}
          >
            {missing ?? (last ? start : "Next")}
          </Button>
        </>
      }
    >
      <Step key={id} id={id} bot={bot} job={job} draft={draft} onChange={setDraft} />
    </Sheet>
  );
}

/** What a step still needs before it can be left, as its button says it. */
function missingIn(step: StepId, draft: JobSetup): string | null {
  switch (step) {
    case "sell-items":
      return draft.sell.items.length === 0 ? "Pick an item first" : null;
    case "auction-items":
      return Object.keys(draft.auction.prices).length === 0 ? "Pick an item first" : null;
    case "block":
      return draft.place.block === null ? "Pick a block first" : null;
    default:
      return null;
  }
}

/** A step's question. It takes the focus, so a keyboard and a screen reader go on from it. */
function StepHead({ title, line }: { title: string; line?: ReactNode }) {
  const heading = useRef<HTMLHeadingElement>(null);
  useEffect(() => heading.current?.focus({ preventScroll: true }), []);
  return (
    <div className="flex flex-col gap-1">
      <h3 ref={heading} tabIndex={-1} className="text-base font-semibold outline-none">
        {title}
      </h3>
      {line === undefined ? null : <p className="text-muted-foreground">{line}</p>}
    </div>
  );
}

function Step({
  id,
  bot,
  job,
  draft,
  onChange,
}: {
  id: StepId;
  bot: Bot;
  job: JobId;
  draft: JobSetup;
  onChange: (draft: JobSetup) => void;
}) {
  switch (id) {
    case "spot":
      return (
        <>
          <StepHead
            title="Stand the bot on its spot"
            line="Then press the button. If it already stands right, press it now."
          />
          <SpotPicker
            bot={bot}
            spot={draft.spots[job] ?? null}
            onChange={(spot) => onChange({ ...draft, spots: { ...draft.spots, [job]: spot } })}
          />
        </>
      );
    case "sell-items":
      return (
        <>
          <StepHead
            title="What should it sell?"
            line={
              draft.sell.items.length === 0
                ? "Pick one or more. It keeps everything else."
                : `It sells ${listed(draft.sell.items)} and keeps everything else.`
            }
          />
          <ItemPicker
            bot={bot}
            picked={draft.sell.items}
            onChange={(items) => onChange({ ...draft, sell: { ...draft.sell, items } })}
          />
        </>
      );
    case "sell-pace":
      return (
        <>
          <StepHead title="How often?" />
          <NumberField
            label="Sell every"
            unit="minutes"
            value={draft.sell.every}
            min={1}
            max={720}
            step={5}
            tooLow="At least 1 minute, so the bot gets on with its job."
            onChange={(every) => onChange({ ...draft, sell: { ...draft.sell, every } })}
          />
          <div className="flex flex-col gap-1.5">
            <span className="text-[0.8rem] font-semibold">While waiting</span>
            <span className="self-start">
              <Segmented
                label="While waiting"
                values={[
                  { value: "nothing", label: "Nothing" },
                  { value: "right", label: "Hold right-click" },
                ]}
                value={draft.sell.meanwhile}
                onChange={(meanwhile) => onChange({ ...draft, sell: { ...draft.sell, meanwhile } })}
              />
            </span>
            <p className="text-[0.8rem] text-muted-foreground">
              Hold right-click if it stands in a farm: it then harvests between two sales.
            </p>
          </div>
        </>
      );
    case "auction-items":
      return (
        <>
          <StepHead
            title="What goes to auction, and for how much?"
            line="A price is for up to 64 together."
          />
          <PriceList
            bot={bot}
            prices={draft.auction.prices}
            onChange={(prices) => onChange({ ...draft, auction: { ...draft.auction, prices } })}
          />
        </>
      );
    case "auction-pace":
      return (
        <>
          <StepHead title="How often?" line="Each time it lists every item it carries once." />
          <NumberField
            label="List every"
            unit="minutes"
            value={draft.auction.every}
            min={1}
            max={720}
            step={5}
            tooLow="At least 1 minute, so the bot gets on with its job."
            onChange={(every) => onChange({ ...draft, auction: { ...draft.auction, every } })}
          />
        </>
      );
    case "click":
      return <ClickStep draft={draft} onChange={onChange} />;
    case "holds":
      return (
        <>
          <StepHead
            title="What does it hold?"
            line={
              draft.click.holds === null
                ? "Pick one, or go on: then it's whatever is in its hand."
                : `${draft.click.holds}. Click it again to leave it open.`
            }
          />
          <ItemPicker
            bot={bot}
            picked={draft.click.holds === null ? [] : [draft.click.holds]}
            onChange={(_picked, name) =>
              onChange({
                ...draft,
                click: { ...draft.click, holds: draft.click.holds === name ? null : name },
              })
            }
          />
        </>
      );
    case "blocks":
      return (
        <>
          <StepHead
            title="Which blocks may it mine?"
            line={
              draft.mine.blocks.length === 0
                ? "Pick some, or go on: then it mines whatever is in front of it."
                : `Only ${listed(draft.mine.blocks, "blocks")}.`
            }
          />
          <ItemPicker
            bot={bot}
            blocks
            picked={draft.mine.blocks}
            onChange={(blocks) => onChange({ ...draft, mine: { ...draft.mine, blocks } })}
          />
        </>
      );
    case "tool":
      return (
        <>
          <StepHead title="When the tool is nearly used up" />
          <SwitchRow
            label="Stop before it breaks"
            about="It stops at 5 % and tells you."
            on={draft.mine.sparesTool}
            onChange={(sparesTool) => onChange({ ...draft, mine: { ...draft.mine, sparesTool } })}
          />
        </>
      );
    case "block":
      return (
        <>
          <StepHead title="Which block does it place?" />
          <ItemPicker
            bot={bot}
            blocks
            picked={draft.place.block === null ? [] : [draft.place.block]}
            onChange={(_picked, block) => onChange({ ...draft, place: { ...draft.place, block } })}
          />
        </>
      );
    case "place-pace":
      return (
        <>
          <StepHead title="How often?" />
          <NumberField
            label="One block every"
            unit="seconds"
            value={draft.place.everyS}
            min={1}
            max={3_600}
            onChange={(everyS) => onChange({ ...draft, place: { ...draft.place, everyS } })}
          />
        </>
      );
    case "moves":
      return (
        <>
          <StepHead title="It stays online and stands still" />
          <SwitchRow
            label="Move a little every 45 s"
            about="For servers that kick who stands still."
            on={draft.afk.moves}
            onChange={(moves) => onChange({ ...draft, afk: { moves } })}
          />
        </>
      );
  }
}

function ClickStep({ draft, onChange }: { draft: JobSetup; onChange: (draft: JobSetup) => void }) {
  const { button, everyMs } = draft.click;
  const set = (click: Partial<JobSetup["click"]>) =>
    onChange({ ...draft, click: { ...draft.click, ...click } });
  return (
    <>
      <StepHead title="How does it click?" line="Right uses what's in front of it, left hits it." />
      <span className="self-start">
        <Segmented
          label="Button"
          values={[
            { value: "right", label: "Right-click" },
            { value: "left", label: "Left-click" },
          ]}
          value={button}
          onChange={(next) => set({ button: next })}
        />
      </span>
      <span className="self-start">
        <Segmented
          label="How it clicks"
          values={[
            { value: "held", label: "Held down" },
            { value: "again", label: "Again and again" },
          ]}
          value={everyMs === null ? "held" : "again"}
          onChange={(next) => set({ everyMs: next === "held" ? null : 1_500 })}
        />
      </span>
      {everyMs === null ? null : (
        <NumberField
          label="One click every"
          unit="ms"
          value={everyMs}
          min={50}
          max={60_000}
          step={100}
          onChange={(ms) => set({ everyMs: ms })}
        />
      )}
    </>
  );
}

/** A switch with its name and what it does. */
export function SwitchRow({
  label,
  about,
  on,
  onChange,
}: {
  label: string;
  about: string;
  on: boolean;
  onChange: (on: boolean) => void;
}) {
  return (
    <div className="flex items-center gap-3 rounded-lg border bg-card p-3">
      <span className="flex min-w-0 flex-1 flex-col gap-0.5">
        <span className="font-semibold">{label}</span>
        <span className="text-[0.8rem] text-muted-foreground">{about}</span>
      </span>
      <Switch label={label} on={on} onChange={onChange} />
    </div>
  );
}
