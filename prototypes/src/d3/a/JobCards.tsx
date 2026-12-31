// Option A, "Jobs, background tasks and quick actions": up to three cards for three kinds of things. The
// job is one of six, with its own settings and its own running view; the background tasks are switches;
// the quick actions are buttons. Each card shows what the job declares, so one without background tasks
// or quick actions has no such card (D3-4).
import { MapPinIcon, TriangleAlertIcon } from "lucide-react";
import { useState } from "react";
import { usePlaceShown } from "../../frame/page";
import { useControls, useManages } from "../../frame/rights";
import { useViewSwitches } from "../../frame/view";
import { type Activity, useActivity } from "../../shared/activity";
import { openProblem, Problem } from "../../shared/bot/Problem";
import { isOnline } from "../../shared/bot/state";
import { NoPreset, PresetOff } from "../../shared/PresetOff";
import { usePreset } from "../../shared/preset";
import { Button, Panel } from "../../shared/ui";
import { isLost, isPlaceKnown } from "../../shared/world/facts";
import { isOnSpot, postHere } from "../../shared/world/post";
import type { Bot, JobId } from "../../shared/world/types";
import { isNotYet, NOT_PLAYED } from "../../shared/world/viewing";
import { useWorld } from "../../shared/world/world";
import type { JobSetup } from "../own";
import { CardActions } from "../shared/CardActions";
import { Counters, Doing, TaskProblem } from "../shared/Doing";
import { SetUpLike, SetUpLikeNote } from "../shared/SetUpLike";
import { setupOf, useSetup } from "../shared/useSetup";
import { turnWords } from "../shared/words";
import { BackgroundTasks } from "./BackgroundTasks";
import { JOBS, jobInfo } from "./declared";
import { ExchangesLink } from "./Exchanges";
import { FaultLookup, JobFault } from "./Fault";
import { JobExample } from "./JobExample";
import { JobSlot } from "./JobSlot";
import { jobCounters, jobStatus, needsPreset, restLine, settingsLine, wholeSetup } from "./jobs";
import { QuickActions } from "./QuickActions";
import { SetUpJob } from "./SetUpJob";
import { NO_WAY_BACK, placeWords } from "./SpotField";
import { SpotHere, useHasSpotHere } from "./SpotHere";
import { useSpotHere } from "./useSpotHere";

function Cards({ bot }: { bot: Bot }) {
  const controls = useControls()(bot);
  const { tasks, actions } = jobInfo(setupOf(bot, "a").job);
  return (
    <>
      <JobCard bot={bot} />
      {tasks.length === 0 ? null : <BackgroundTasks bot={bot} />}
      {actions.length === 0 || !controls ? null : <QuickActions bot={bot} />}
    </>
  );
}

function JobCard({ bot }: { bot: Bot }) {
  const { world } = useWorld();
  const [setup, change] = useSetup(bot, "a");
  const preset = usePreset()(bot);
  const manages = useManages()(bot);
  const controls = useControls()(bot);
  const presets = useActivity()?.presets;
  const [open, setOpen] = useState<"change" | "edit" | null>(null);
  const job = jobInfo(setup.job);
  const locked = job.needsPreset && preset !== "on";
  const { turns } = bot;
  const rests =
    bot.state === "online" && turns?.turn == null && turns?.fault == null
      ? restLine(bot, world.clock, world.speed)
      : null;
  const settings = settingsLine(setup, setup.job);
  const needs = bot.state === "online" && turns?.fault == null ? turns?.needs : null;
  return (
    <Panel
      name="job-card"
      title={`Job: ${job.name}`}
      aside={
        controls ? (
          <Button
            data-name="change-job"
            variant="outline"
            size="sm"
            onClick={() => setOpen("change")}
          >
            Change job
          </Button>
        ) : null
      }
    >
      <div className="flex flex-col gap-3">
        <SetUpLikeNote bot={bot} />
        <div className="flex items-start gap-3">
          <JobSlot bot={bot} setup={setup} job={job.id} />
          <div className="flex min-w-0 flex-1 flex-col gap-1.5">
            <Doing
              bot={bot}
              line={jobStatus(bot, world.clock, world.speed)}
              tone={rests === null ? null : turns?.goesOnAt === null ? "warning" : "info"}
            />
            {settings === "" ? null : (
              <p data-name="job-settings" className="text-note text-muted-foreground">
                Set to: {settings}
              </p>
            )}
            <SpotLine bot={bot} />
          </div>
        </div>
        <OffItsSpot bot={bot} />
        <JobFault bot={bot} />
        {presets === undefined ? null : <presets.Held bot={bot} />}
        {needs == null ? null : (
          <div
            data-name="job-needs-you"
            role="status"
            className="flex items-start gap-2 surface-alert"
          >
            <TriangleAlertIcon aria-hidden className="mt-0.5 size-4 shrink-0 text-warning" />
            <p className="min-w-0 flex-1">{needs.text}</p>
          </div>
        )}
        <Counters all={jobCounters(bot, world)} />
        <TaskProblem bot={bot} task={job.id} />
        {openProblem(bot, world) === null ? <Problem bot={bot} /> : null}
        {!locked ? null : preset === "none" ? (
          <NoPreset bot={bot} what={`The settings of ${job.name}`} />
        ) : (
          <PresetOff bot={bot} why="to change how it does this" />
        )}
        {!controls || ((locked || job.settings.length === 0) && bot.sharedBy !== null) ? null : (
          <div className="-mx-1 flex flex-wrap gap-1 rule-t pt-2 empty:hidden">
            {locked || job.settings.length === 0 ? null : (
              <Button
                data-name="settings-button"
                variant="ghost"
                size="sm"
                onClick={() => setOpen("edit")}
              >
                Settings
              </Button>
            )}
            {/* Another bot's setup brings a receiver and prices with it. */}
            {manages ? (
              <SetUpLike
                bot={bot}
                summary={(other) => wholeSetup(setupOf(other, "a"))}
                needsPreset={(other) => needsPreset(setupOf(other, "a"))}
                onTake={(other) =>
                  change(withOwnSpots(setupOf(other, "a"), setup, bot), {
                    phrase: `set ${bot.name} up like ${other.name}`,
                    from: other.name,
                  })
                }
              />
            ) : null}
          </div>
        )}
      </div>
      {open === null ? null : (
        <SetUpJob bot={bot} edit={open === "edit"} onClose={() => setOpen(null)} />
      )}
    </Panel>
  );
}

/** `other` with the spots `bot` had: two bots can't stand on one. A job it never had gets where it is. */
function withOwnSpots(other: JobSetup, own: JobSetup, bot: Bot): JobSetup {
  let next = other;
  for (const { id, settings } of JOBS) {
    const control = settings.find((one) => one.kind === "spot");
    if (control?.kind === "spot" && id !== "afk") {
      const here = bot.turns === null ? null : postHere(bot.turns, control.block);
      const spot = own[id].spot ?? (id === other.job ? here : null);
      next = { ...next, [id]: { ...next[id], spot } };
    }
  }
  return next;
}

/**
 * Whether the bot is on its spot, and for who manages it where that is, unless they keep that behind a button
 * on its page (D4). What isn't known now isn't said as if it were.
 */
function SpotLine({ bot }: { bot: Bot }) {
  const { world } = useWorld();
  const manages = useManages()(bot);
  const { place } = useViewSwitches();
  const isShown = usePlaceShown();
  const { turns } = bot;
  const post = turns?.plan.post;
  if (turns === null || post === undefined) {
    return null;
  }
  const isHidden = !manages || (place === "goes" && bot.playedBy !== undefined);
  if (world.view !== null && bot.state === "taken" && isHidden) {
    // D7: whoever plays goes wherever they want, and that's theirs.
    return (
      <p data-name="spot-line" className="flex items-start gap-1.5 text-note text-muted-foreground">
        <MapPinIcon aria-hidden className="mt-0.5 size-3.5 shrink-0" />
        Where it is isn't said while somebody plays
      </p>
    );
  }
  // Somebody without Manage is told whether, never where.
  const where = manages && isShown ? placeWords(post) : null;
  const isOn = isOnSpot(turns);
  const isKnown = isPlaceKnown(world, bot);
  if (!isKnown && !isLost(world) && isOnline(bot)) {
    return (
      <p data-name="spot-line" className="flex items-start gap-1.5 text-note text-muted-foreground">
        <MapPinIcon aria-hidden className="mt-0.5 size-3.5 shrink-0" />
        Whether it's on its spot isn't known right now
      </p>
    );
  }
  if (!isKnown && where === null) {
    return null;
  }
  const says = !isKnown
    ? "Its spot"
    : isLost(world)
      ? isOn
        ? "Was on its spot"
        : "Wasn't on its spot"
      : isOn
        ? "On its spot"
        : "Not on its spot";
  return (
    <p data-name="spot-line" className="flex items-start gap-1.5 text-note text-muted-foreground">
      <MapPinIcon aria-hidden className="mt-0.5 size-3.5 shrink-0" />
      <span className="min-w-0">
        {says}
        {where === null ? null : (
          <>
            {isOn || !isKnown ? ": " : ", which is "}
            <span className="font-mono text-xs">{where}</span>
          </>
        )}
      </span>
    </p>
  );
}

/** What to do about a bot that isn't where its job belongs. */
function OffItsSpot({ bot }: { bot: Bot }) {
  const { view } = useWorld().world;
  const controls = useControls()(bot);
  const hasHere = useHasSpotHere(bot);
  const setSpot = useSpotHere(bot);
  const { turns } = bot;
  const post = turns?.plan.post;
  if (turns === null || post === undefined || setSpot === null || bot.state !== "online") {
    return null;
  }
  const inWorld = turns.world === post.world;
  if (view !== null) {
    // D7: who has just played left it there, and nobody but them knows whether it comes back. The place that
    // became its spot can still be taken back, though the bot is on its spot by then.
    const isOn = isOnSpot(turns);
    const comes = view.walk?.isHome === true || turns.away?.backAt != null;
    return isOn && !hasHere ? null : (
      <div data-name="off-its-spot" role="status" className="flex flex-col gap-2 surface-alert">
        <p>
          {isOn
            ? `This is ${bot.name}'s spot now.`
            : `${bot.name} isn't ${inWorld ? "on its spot" : "in the world its job belongs to"}, so its job waits. ${
                comes
                  ? "It comes back by itself."
                  : isNotYet(bot, view)
                    ? `${NOT_PLAYED}, so nobody can walk it back.`
                    : `Somebody has to bring it back: whoever has Manage can play as it.`
              }`}
        </p>
        {hasHere ? (
          <div className="flex flex-wrap items-center gap-2">
            <SpotHere bot={bot} />
          </div>
        ) : null}
      </div>
    );
  }
  if (isOnSpot(turns)) {
    return null;
  }
  return (
    <div data-name="off-its-spot" role="status" className="flex flex-col gap-2 surface-alert">
      <p>
        {inWorld
          ? `${bot.name} isn't where its job belongs, so it clicks and sells nothing. ${NO_WAY_BACK}`
          : "The server has put it into another world, so it waits. If it doesn't get back by itself, bring it back, or take it over."}
      </p>
      {inWorld && controls ? (
        <Button
          data-name="use-position"
          variant="outline"
          size="sm"
          className="self-start"
          onClick={setSpot}
        >
          {post.block ? "Use the block it's looking at" : "Use current position"}
        </Button>
      ) : null}
    </div>
  );
}

/** The line of a list or a tile: what's wrong first, then how the job goes. */
const line = (bot: Bot, clock: number, speed: number) =>
  (bot.state === "online" && bot.turns !== null ? turnWords(bot.turns) : null) ??
  jobStatus(bot, clock, speed);

const nameOf = (job: JobId) => jobInfo(job).name;

export const JOBS_ACTIVITY: Activity = {
  name: (bot) => nameOf(setupOf(bot, "a").job),
  line,
  Cards,
  CardActions,
  More: ExchangesLink,
  workshop: {
    intro:
      "Scripts and custom jobs. A custom job stands beside the six when somebody changes a job.",
    row: "How a script becomes a job",
    about:
      "A script says its name, one line about itself, its picture, its settings, and which background tasks and quick actions go with it. The app draws exactly that.",
    Example: JobExample,
    Faults: FaultLookup,
  },
};
