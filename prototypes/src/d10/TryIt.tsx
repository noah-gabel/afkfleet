// "Try it": the job as it's written now, on one of the person's own bots, before anybody else gets it. What it does
// comes line by line, its page's line and numbers as a friend will see them stand beside, and the bot's own job goes
// on afterwards.
import {
  ArrowRightIcon,
  CheckIcon,
  FlaskConicalIcon,
  HourglassIcon,
  type LucideIcon,
  MessageSquareIcon,
  MousePointerClickIcon,
  OctagonXIcon,
  PlayIcon,
  ReplyIcon,
  SquareIcon,
  TriangleAlertIcon,
} from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { Controls } from "../d3/a/Controls";
import { isWhole, isWholeTask } from "../d3/a/declared";
import { PictureSlot } from "../d3/a/JobSlot";
import type { JobSetup } from "../d3/own";
import { Counters } from "../d3/shared/Doing";
import { useAppWindow } from "../frame/window";
import { isHere } from "../shared/bot/state";
import { countdown, span } from "../shared/format";
import { Help } from "../shared/Help";
import { useShell } from "../shared/shell";
import { Button, cx, Empty, Panel, Select, StatusLine } from "../shared/ui";
import type { Bot, MadeJobId, MadeTaskId } from "../shared/world/types";
import { useWorld } from "../shared/world/world";
import { fitOfMade } from "./fit";
import { ActionButton } from "./MadeButtons";
import { draftSetup } from "./preview";
import type { Mistake } from "./rhai/parse";
import { type Moment, type MomentKind, sentence } from "./rhai/play";
import { countersOf } from "./running";
import {
  draftId,
  endTrial,
  forgetTrial,
  madeValues,
  pressTrial,
  startTrial,
  type Trial,
  trialPlay,
  useShelf,
} from "./shelf";
import { isTask, type Made } from "./types";

const KINDS: Readonly<Record<MomentKind, { Icon: LucideIcon; tone: string }>> = {
  sent: { Icon: ArrowRightIcon, tone: "text-info" },
  "not-sent": { Icon: TriangleAlertIcon, tone: "text-warning" },
  waits: { Icon: HourglassIcon, tone: "text-muted-foreground" },
  "no-reply": { Icon: TriangleAlertIcon, tone: "text-warning" },
  read: { Icon: ReplyIcon, tone: "text-success" },
  log: { Icon: MessageSquareIcon, tone: "text-foreground" },
  click: { Icon: MousePointerClickIcon, tone: "text-muted-foreground" },
  did: { Icon: PlayIcon, tone: "text-muted-foreground" },
  refused: { Icon: TriangleAlertIcon, tone: "text-warning" },
  broke: { Icon: OctagonXIcon, tone: "text-destructive" },
  done: { Icon: CheckIcon, tone: "text-success" },
};

export function TryIt({
  made,
  mistakes,
  onShow,
}: {
  made: Made;
  mistakes: readonly Mistake[];
  /** Goes to a line of the script. */
  onShow: (line: number, column: number) => void;
}) {
  const { trial } = useShelf();
  return trial !== null && trial.id === made.id ? (
    <Running trial={trial} now={made} onShow={onShow} />
  ) : (
    <Before made={made} mistakes={mistakes} other={trial?.endedAt === null ? trial : null} />
  );
}

/** Which bot, and what it's set to for the try. */
function Before({
  made,
  mistakes,
  other,
}: {
  made: Made;
  mistakes: readonly Mistake[];
  other: Trial | null;
}) {
  const { world } = useWorld();
  const { openLink } = useShell();
  const mine = world.bots.filter((bot) => bot.sharedBy === null && bot.turns !== null);
  const fits = (bot: Bot) => bot.edition !== "bedrock" || fitOfMade(made).is !== "not";
  const [chosen, setChosen] = useState<string | null>(null);
  const bot =
    mine.find(({ name }) => name === chosen) ??
    mine.find((one) => isHere(one) && (one.turns?.own as JobSetup | undefined)?.job === made.id) ??
    mine.find((one) => isHere(one) && fits(one)) ??
    mine[0];
  const [setup, setSetup] = useState<JobSetup | null>(null);
  if (bot === undefined) {
    return (
      <Empty
        title="You need a bot to try it on"
        action={<Button onClick={openLink}>Add a bot</Button>}
      >
        A job is tried on one of your own bots, never on somebody else's.
      </Empty>
    );
  }
  const id = draftId(made.id) as MadeJobId | MadeTaskId;
  const now = setup ?? draftSetup(made, bot);
  const isReady = isTask(made) ? isWholeTask(now, id as MadeTaskId) : isWhole(now, id as MadeJobId);
  const wants =
    mistakes.length > 0 && made.does === "script"
      ? "Mend the script first"
      : !isHere(bot)
        ? `${bot.name} isn't online`
        : !fits(bot)
          ? "Not for a Bedrock bot"
          : !isReady
            ? "Pick what it needs first"
            : null;
  return (
    <div className="max-w-[36rem]">
      <Panel
        name="try-setup"
        title="Try it on one of your bots"
        aside={
          <Help about="Trying a job">
            The bot really does it, on its real server: what it sells is sold. Its own job waits and
            goes on afterwards. You see every step it takes, and nobody else gets the job from it.
          </Help>
        }
      >
        <div className="flex flex-col gap-4">
          <Select
            label="Which bot"
            value={bot.name}
            onChange={({ target }) => {
              setChosen(target.value);
              setSetup(null);
            }}
          >
            {mine.map(({ name, state }) => (
              <option key={name} value={name}>
                {name}
                {state === "online" ? "" : ", not online"}
              </option>
            ))}
          </Select>
          {made.settings.length === 0 ? null : (
            <Controls bot={bot} setup={now} group={id} next="Next" onChange={setSetup} />
          )}
          <Button
            data-name="start-try"
            disabled={wants !== null || other !== null}
            onClick={() =>
              startTrial({
                id: made.id,
                made,
                bot: bot.name,
                edition: bot.edition,
                values: madeValues(now, id),
                startedAt: world.clock,
              })
            }
          >
            <FlaskConicalIcon aria-hidden />
            {other !== null
              ? `“${other.made.name}” is being tried`
              : (wants ?? `Try it on ${bot.name}`)}
          </Button>
        </div>
      </Panel>
    </div>
  );
}

function Running({
  trial,
  now: latest,
  onShow,
}: {
  trial: Trial;
  now: Made;
  onShow: (line: number, column: number) => void;
}) {
  const { world } = useWorld();
  const { note } = useAppWindow();
  const { made, bot, startedAt, endedAt } = trial;
  const run = trialPlay(trial);
  const at = (endedAt ?? world.clock) - startedAt;
  const moments = run.moments.filter((one) => one.at <= at);
  const broke = run.broke !== null && run.broke.at <= at ? run.broke : null;
  const isDone = moments.some(({ kind }) => kind === "done" || kind === "refused") && isTask(made);
  const isOver = endedAt !== null || broke !== null || isDone;
  const isOld = JSON.stringify(latest) !== JSON.stringify(made);
  // A try that ended by itself is over for the shelf too.
  useEffect(() => {
    if (endedAt === null && (broke !== null || isDone)) {
      endTrial(startedAt + at);
    }
  }, [endedAt, broke, isDone, startedAt, at]);
  return (
    <div className="grid items-start gap-cards @min-[44rem]/maker:grid-cols-[minmax(0,1fr)_minmax(17rem,22rem)]">
      <Panel
        name="try-log"
        title={isOver ? `Tried on ${bot}` : `Trying it on ${bot}`}
        aside={
          isOver ? (
            <span className="flex gap-2">
              <Button variant="outline" size="sm" onClick={forgetTrial}>
                Try it again
              </Button>
            </span>
          ) : (
            <Button
              data-name="stop-try"
              variant="outline"
              size="sm"
              onClick={() => endTrial(world.clock)}
            >
              <SquareIcon aria-hidden />
              Stop
            </Button>
          )
        }
      >
        <div className="flex flex-col gap-2.5">
          {broke === null ? null : (
            <div
              data-name="try-broke"
              role="status"
              className="flex items-start gap-2 surface-alert"
            >
              <OctagonXIcon aria-hidden className="mt-0.5 size-4 shrink-0 text-destructive" />
              <div className="flex min-w-0 flex-1 flex-col items-start gap-2">
                <p>
                  It stopped at line {broke.line}: {broke.message}
                </p>
                <Button
                  size="sm"
                  variant="outline"
                  onClick={() => onShow(broke.line, broke.column)}
                >
                  Show it in the script
                </Button>
              </div>
            </div>
          )}
          {isOld ? (
            <p className="text-note text-muted-foreground">
              You've changed the job since. This is how it was before.
            </p>
          ) : null}
          <Log moments={moments} />
          <p className="text-note text-muted-foreground">
            {isOver
              ? `It ran for ${span(Math.max(1, Math.round(at)))}. ${bot}'s own job goes on.`
              : `For ${countdown(at)}. ${bot}'s own job goes on when you stop.`}
          </p>
        </div>
      </Panel>
      <section
        data-name="try-page"
        aria-label="What a friend sees"
        className="sticky top-0 flex flex-col gap-3 surface-quiet p-3"
      >
        <h2 className="type-section">What a friend sees</h2>
        <div className="flex flex-col gap-3 surface-card pad-card">
          <span className="type-section">
            {isTask(made) ? made.name : `Job: ${made.name === "" ? "No name yet" : made.name}`}
          </span>
          <div className="flex items-start gap-3">
            <PictureSlot item={made.picture} />
            <span className="min-w-0 flex-1">
              {broke !== null ? (
                <StatusLine tone="warning">Stopped</StatusLine>
              ) : isDone ? (
                <StatusLine tone="success">Done</StatusLine>
              ) : (
                (sentence(made, run.shown, at) ?? "Running")
              )}
            </span>
          </div>
          <Counters all={countersOf(made, run, at)} />
        </div>
        {made.actions.length === 0 || isTask(made) ? null : (
          <div className="flex flex-col gap-2 surface-card pad-card">
            <span className="type-section">Quick actions</span>
            <span className="flex flex-wrap gap-2">
              {made.actions.map((one) => (
                <ActionButton
                  key={one.key}
                  action={one}
                  why={isOver ? "The try is over" : null}
                  onPress={(why) =>
                    why === null ? pressTrial(one.key, world.clock) : note(`${why}.`)
                  }
                />
              ))}
            </span>
          </div>
        )}
      </section>
    </div>
  );
}

/** The same done again and again is one line that counts. */
function gathered(moments: readonly Moment[]): readonly (Moment & { id: number; times: number })[] {
  const all: (Moment & { id: number; times: number })[] = [];
  for (const [id, one] of moments.entries()) {
    const last = all.at(-1);
    if (last !== undefined && last.kind === one.kind && last.text === one.text) {
      last.times += 1;
    } else {
      all.push({ ...one, id, times: 1 });
    }
  }
  return all;
}

/** What it did, the newest at the foot, which it keeps to unless somebody scrolls up. */
export function Log({
  moments,
  tall = false,
}: {
  moments: readonly Moment[];
  /** As high as the window lets it. */
  tall?: boolean;
}) {
  const box = useRef<HTMLOListElement>(null);
  const [follows, setFollows] = useState(true);
  const many = moments.length;
  // biome-ignore lint/correctness/useExhaustiveDependencies: each new line
  useEffect(() => {
    const list = box.current;
    if (list !== null && follows) {
      list.scrollTop = list.scrollHeight;
    }
  }, [many, follows]);
  return (
    <ol
      ref={box}
      data-name="log"
      onScroll={({ currentTarget: list }) =>
        setFollows(list.scrollHeight - list.scrollTop - list.clientHeight < 24)
      }
      className={cx(
        tall ? "min-h-40 flex-1" : "h-72",
        "flex flex-col gap-0.5 overflow-y-auto rounded-lg border bg-field p-2",
      )}
    >
      {many === 0 ? (
        <li className="text-muted-foreground">It does nothing yet. That may be right.</li>
      ) : null}
      {gathered(moments)
        .slice(-200)
        .map((one) => {
          const { Icon, tone } = KINDS[one.kind];
          return (
            <li key={one.id} data-kind={one.kind} className="flex items-start gap-2 text-note">
              <span className="w-10 shrink-0 pt-px text-right font-mono text-xs text-muted-foreground">
                {countdown(one.at)}
              </span>
              <Icon aria-hidden className={cx("mt-0.5 size-3.5 shrink-0", tone)} />
              <span
                className={cx(
                  "min-w-0 flex-1 break-words",
                  (one.kind === "sent" || one.kind === "read") && "font-mono text-xs leading-5",
                  one.kind === "broke" && "tone-destructive tone-word",
                  (one.kind === "did" || one.kind === "click" || one.kind === "waits") &&
                    "text-muted-foreground",
                )}
              >
                {one.text}
                {one.times === 1 ? null : (
                  <span className="text-muted-foreground"> × {one.times}</span>
                )}
              </span>
            </li>
          );
        })}
    </ol>
  );
}
