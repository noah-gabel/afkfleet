// Option C, "The routine": one list of what the bot does. The first line is what it does all the time;
// every other line is a sentence with blanks that takes its turn, and carries its own state, its own "Do
// it now" and its own problem.

import {
  ArrowLeftRightIcon,
  ChevronDownIcon,
  CoinsIcon,
  GavelIcon,
  type LucideIcon,
  PlusIcon,
  SparklesIcon,
  StoreIcon,
  Trash2Icon,
  TrashIcon,
  UtensilsIcon,
} from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { useAppWindow, useTip } from "../../frame/window";
import type { Activity } from "../../shared/activity";
import { LastPayout } from "../../shared/bot/LastPayout";
import { openProblem, Problem } from "../../shared/bot/Problem";
import { capital, count, countdown, listed, plural } from "../../shared/format";
import { Menu } from "../../shared/Menu";
import { Moves } from "../../shared/motion/Moves";
import { NoPreset, PresetOff } from "../../shared/PresetOff";
import { usePreset } from "../../shared/preset";
import { Button, cx, Panel, Switch } from "../../shared/ui";
import { countOf } from "../../shared/world/items";
import { mainProblem } from "../../shared/world/turns";
import type { Bot } from "../../shared/world/types";
import { useWorld } from "../../shared/world/world";
import type { FirstLine, LineKind, RoutineLine, RoutineSetup } from "../own";
import { CardActions } from "../shared/CardActions";
import { TaskProblem } from "../shared/Doing";
import { ItemWindow } from "../shared/ItemPicker";
import { NowButton } from "../shared/NowButton";
import { Popover } from "../shared/Popover";
import { SetUpLike, SetUpLikeNote } from "../shared/SetUpLike";
import { SpotPicker, spotWords } from "../shared/Spot";
import { setupOf, useSetup } from "../shared/useSetup";
import {
  doingLine,
  doneToday,
  lower,
  mainWords,
  notOnline,
  online,
  TASKS,
  tallyOf,
  taskState,
} from "../shared/words";
import { AddLine } from "./AddLine";
import {
  type BlankId,
  emptyBlank,
  FIRST_LINES,
  lineDef,
  lineWords,
  MOST_LINES,
  newLine,
  VERBS,
} from "./lines";
import { RoutineExample } from "./RoutineExample";
import { blankLook, Sentence } from "./Sentence";

const LINE_ICONS: Record<LineKind, LucideIcon> = {
  sell: StoreIcon,
  payout: CoinsIcon,
  eat: UtensilsIcon,
  stars: ArrowLeftRightIcon,
  auction: GavelIcon,
  drop: TrashIcon,
  vendor: SparklesIcon,
};

function Cards({ bot }: { bot: Bot }) {
  const { world } = useWorld();
  const [setup, change] = useSetup(bot, "c");
  const preset = usePreset()(bot);
  const [adding, setAdding] = useState(false);
  const [added, setAdded] = useState<string | null>(null);
  const full = setup.lines.length >= MOST_LINES;
  const hidden = preset !== "on" && setup.lines.some((line) => lineDef(line.kind).needsPreset);
  const add = (kind: LineKind) => {
    const kept = setup.shelf.find((line) => line.kind === kind);
    const taken = [...setup.lines, ...setup.shelf].map((line) => line.id);
    let number = 1;
    while (taken.includes(`${kind}-${number}`)) {
      number += 1;
    }
    const line = kept ?? newLine(kind, `${kind}-${number}`);
    change(
      {
        ...setup,
        lines: [...setup.lines, line],
        shelf: setup.shelf.filter((one) => one !== kept),
      },
      { phrase: `added “${TASKS[kind].name}” to what ${bot.name} does` },
    );
    setAdding(false);
    setAdded(line.id);
  };
  return (
    <Panel
      name="routine"
      title="What this bot does"
      aside={
        <SetUpLike
          bot={bot}
          summary={(other) =>
            setupOf(other, "c")
              .lines.map((line) => `${lineWords(line)}.`)
              .join(" ")
          }
          needsPreset={(other) =>
            setupOf(other, "c").lines.some((line) => lineDef(line.kind).needsPreset)
          }
          onTake={(other) =>
            change(
              {
                ...setupOf(other, "c"),
                spot: setup.spot,
                shelf: [
                  ...setup.lines,
                  ...setup.shelf.filter(
                    (kept) => !setup.lines.some((line) => line.kind === kept.kind),
                  ),
                ],
              },
              { phrase: `set ${bot.name} up like ${other.name}`, from: other.name },
            )
          }
        />
      }
    >
      <div className="flex flex-col gap-2">
        <SetUpLikeNote bot={bot} />
        <First bot={bot} setup={setup} onChange={change} />
        {openProblem(bot, world) === null ? <Problem bot={bot} /> : null}
        {setup.lines.length === 0 ? null : (
          <>
            <p className="pt-1 text-note text-muted-foreground">In between, it takes turns to:</p>
            <Moves as="ol" className="rule-y surface-nest">
              {setup.lines.map((line) => (
                <Line
                  key={line.id}
                  bot={bot}
                  line={line}
                  locked={lineDef(line.kind).needsPreset && preset !== "on"}
                  isNew={line.id === added}
                  onChange={(next) =>
                    change({
                      ...setup,
                      lines: setup.lines.map((one) => (one.id === line.id ? next : one)),
                    })
                  }
                  onRemove={() =>
                    change(
                      {
                        ...setup,
                        lines: setup.lines.filter((one) => one.id !== line.id),
                        shelf: [line, ...setup.shelf.filter((one) => one.kind !== line.kind)],
                      },
                      { phrase: `removed “${TASKS[line.kind].name}” from what ${bot.name} does` },
                    )
                  }
                />
              ))}
            </Moves>
          </>
        )}
        {full ? (
          <p className="text-note text-muted-foreground">
            {plural(MOST_LINES, "line")} is the most, so the first one gets its time. Remove one to
            add another.
          </p>
        ) : (
          <Button
            data-name="add-line"
            variant="outline"
            className="self-start"
            onClick={() => setAdding(true)}
          >
            <PlusIcon aria-hidden />
            Add something it also does
          </Button>
        )}
        {hidden ? <PresetOff bot={bot} why="to change and press what sells and pays out" /> : null}
        {preset === "none" ? <NoPreset bot={bot} what="Selling, payouts and the auction" /> : null}
      </div>
      {adding ? (
        <AddLine bot={bot} setup={setup} onAdd={add} onClose={() => setAdding(false)} />
      ) : null}
    </Panel>
  );
}

/** The first line: what the bot does all the time. It's changed in place and can't be removed. */
function First({
  bot,
  setup,
  onChange,
}: {
  bot: Bot;
  setup: RoutineSetup;
  onChange: (setup: RoutineSetup, said?: { phrase: string }) => void;
}) {
  const { world } = useWorld();
  const [picking, setPicking] = useState(false);
  const { turns } = bot;
  const now = FIRST_LINES.find((one) => one.value === setup.first);
  if (turns === null || now === undefined) {
    return null;
  }
  const { main } = turns.plan;
  const turn = bot.state === "online" ? turns.turn : null;
  const stuck = bot.state === "online" && turn === null ? mainProblem(bot, main) : null;
  const blocks =
    setup.first === "place"
      ? (setup.block?.toLowerCase() ?? "which block?")
      : setup.blocks.length === 0
        ? "any block"
        : listed(setup.blocks, "blocks");
  return (
    <div data-name="first-line" className="surface-quiet p-3">
      <div className="text-base leading-8">
        <Menu
          name="line-blank"
          label={`What it does all the time: ${now.words}`}
          side="below"
          className="inline-block max-w-full align-baseline"
          triggerClassName={cx(
            blankLook(false),
            "inline-flex items-center gap-1 hover:bg-primary hover:text-primary-foreground",
          )}
          trigger={
            <>
              {now.words}
              <ChevronDownIcon aria-hidden className="size-4 shrink-0" />
            </>
          }
          items={FIRST_LINES.map((one) => ({
            key: one.value,
            label: one.words,
            current: one.value === setup.first,
            onChoose: () =>
              onChange(
                { ...setup, first: one.value },
                { phrase: `changed what ${bot.name} does all the time` },
              ),
          }))}
        />{" "}
        {setup.first === "mine" || setup.first === "place" ? (
          <>
            {setup.first === "place" ? "of " : setup.blocks.length > 0 ? "but only " : null}
            <button
              type="button"
              data-name="line-blank"
              aria-haspopup="dialog"
              aria-label={`${setup.first === "mine" ? "What it may mine" : "Which block it places"}: ${blocks}`}
              onClick={() => setPicking(true)}
              className={cx(
                blankLook(setup.first === "place" && setup.block === null),
                "hover:bg-primary hover:text-primary-foreground",
              )}
            >
              {blocks}
            </button>{" "}
          </>
        ) : null}
        <Popover
          label={`Where: ${setup.spot === null ? "wherever it stands" : spotWords(setup.spot)}`}
          title="Where does it stand?"
          trigger={setup.spot === null ? "wherever it stands" : "at its spot"}
          triggerClassName={cx(blankLook(false), "hover:bg-primary hover:text-primary-foreground")}
        >
          {(close) => (
            <>
              <span>Stand the bot on its spot, then press the button.</span>
              <SpotPicker
                bot={bot}
                spot={setup.spot}
                onChange={(spot) => onChange({ ...setup, spot })}
              />
              <Button size="sm" variant="outline" className="self-end" onClick={close}>
                Done
              </Button>
            </>
          )}
        </Popover>
      </div>
      <p
        data-name="line-status"
        className={cx(
          "text-note",
          stuck === null ? "text-muted-foreground" : "font-semibold tone-warning tone-word",
        )}
      >
        {turn === null
          ? (stuck ??
            [lower(notOnline(bot) ?? "all the time"), firstToday(bot, setup.first, world.clock)]
              .filter(Boolean)
              .join(" · "))
          : `paused while it's ${lower(TASKS[turn.kind].doing)}`}
      </p>
      {picking ? (
        <ItemWindow
          bot={bot}
          blocks
          single={setup.first === "place"}
          title={
            setup.first === "place"
              ? `Which block does ${bot.name} place?`
              : `What may ${bot.name} mine?`
          }
          picked={
            setup.first === "place" ? (setup.block === null ? [] : [setup.block]) : setup.blocks
          }
          onDone={(picked) => {
            onChange(
              setup.first === "place"
                ? { ...setup, block: picked[0] ?? null }
                : { ...setup, blocks: picked },
            );
            setPicking(false);
          }}
        />
      ) : null}
    </div>
  );
}

/** What the first line did today. */
function firstToday(bot: Bot, first: FirstLine, clock: number): string {
  if (bot.state !== "online" || bot.turns === null) {
    return "";
  }
  const { count: many, times } = tallyOf(bot, `first:${first}`);
  switch (first) {
    case "stand":
      return `online for ${online(bot, clock)}`;
    case "hold":
      return bot.turns.front.use === null
        ? ""
        : `${count(many)} ${bot.turns.front.use.toLowerCase()} today`;
    case "hit":
      return `${count(times)} hits today`;
    case "mine":
      return `${count(many)} mined today, its pickaxe is at ${Math.round(bot.turns.tool)} %`;
    case "place": {
      const { main } = bot.turns.plan;
      const left = main.kind === "place" ? countOf(bot.slots, main.block) : 0;
      return `${count(many)} placed today, ${count(left)} left`;
    }
  }
}

const FILL: Record<BlankId, string> = {
  items: "Pick the items first, then it begins.",
  prices: "Pick the items first, then it begins.",
  to: "Say who gets the money, then it begins.",
  when: "Say when it pays out, then it begins.",
};

/** One line beside the first. */
function Line({
  bot,
  line,
  locked,
  isNew,
  onChange,
  onRemove,
}: {
  bot: Bot;
  line: RoutineLine;
  /** Its preset is off for this person: it goes on, and can be paused and removed. */
  locked: boolean;
  isNew: boolean;
  onChange: (line: RoutineLine) => void;
  onRemove: () => void;
}) {
  const { world } = useWorld();
  const { note } = useAppWindow();
  const tip = useTip();
  const row = useRef<HTMLLIElement>(null);
  const Icon = LINE_ICONS[line.kind];
  const empty = emptyBlank(line);
  const state = taskState(bot, line.id, world.clock);
  const today = doneToday(bot, line.id, line.kind);
  const name = TASKS[line.kind].name;
  const says =
    empty !== null
      ? FILL[empty]
      : !line.on && state.phase !== "running" && state.phase !== "waiting"
        ? "paused"
        : state.text;
  // A new line is where the person goes on: its first empty blank, or the line's first control. The
  // catalogue gives the focus back to "Add" first, so this waits for that.
  useEffect(() => {
    if (!isNew) {
      return;
    }
    const timer = window.setTimeout(() => {
      const next =
        row.current?.querySelector<HTMLElement>("[data-blank=empty] button") ??
        row.current?.querySelector<HTMLElement>("[data-blank] button");
      next?.focus({ preventScroll: true });
      row.current?.scrollIntoView({ block: "nearest" });
    }, 60);
    return () => window.clearTimeout(timer);
  }, [isNew]);
  return (
    <li
      data-name="routine-line"
      data-key={line.id}
      ref={row}
      className="flex flex-col gap-1.5 p-2.5"
    >
      <div className="flex items-start gap-2.5">
        <Icon aria-hidden className="mt-1.5 size-4 shrink-0 text-muted-foreground" />
        <div className={cx("min-w-0 flex-1", !line.on && "text-muted-foreground")}>
          {locked ? (
            <p className="leading-7">{lineWords(line)}</p>
          ) : (
            <Sentence bot={bot} line={line} onChange={onChange} />
          )}
          <p
            data-name="line-status"
            className={cx(
              "text-note",
              empty !== null
                ? "tone-warning tone-word"
                : state.phase === "running"
                  ? "font-semibold tone-info tone-word"
                  : "text-muted-foreground",
            )}
          >
            {[says, today].filter(Boolean).join(" · ")}
          </p>
          {line.kind === "payout" ? <LastPayout bot={bot} task={line.id} /> : null}
        </div>
        <Switch
          data-name="line-switch"
          label={`${name}: ${line.on ? "on" : "paused"}`}
          on={line.on}
          onChange={(on) => onChange({ ...line, on })}
          {...tip(line.on ? "Pause it" : "Let it go on", "top")}
        />
      </div>
      <TaskProblem bot={bot} task={line.id} />
      <div className="flex items-center gap-1 pl-6.5">
        {locked ? null : empty === null ? (
          <NowButton bot={bot} task={line.id} label="Do it now" name={`Do it now: ${name}`} still />
        ) : (
          <Button
            variant="outline"
            size="sm"
            data-name="do-it-now"
            aria-label={`Do it now: ${name}`}
            aria-disabled
            className="opacity-60"
            onClick={() => note(FILL[empty])}
          >
            Do it now
          </Button>
        )}
        <Button
          variant="ghost"
          size="icon-sm"
          data-name="remove-line"
          aria-label={`Remove: ${name}`}
          className="ml-auto"
          onClick={() => {
            onRemove();
            note("Removed. Add it again, and it's as you left it.");
          }}
          {...tip("Remove it", "top")}
        >
          <Trash2Icon aria-hidden />
        </Button>
      </div>
    </li>
  );
}

/** What `bot` does as a few verbs: "Holds right-click, sells +2". */
function verbs(bot: Bot): string {
  const { first, lines } = setupOf(bot, "c");
  const does = lines.filter((line) => line.on && emptyBlank(line) === null).map((one) => one.kind);
  const main = first === "hold" && bot.turns?.front.use != null ? "farms" : verbOf(first);
  const [next, ...more] = does;
  const words = next === undefined ? main : `${main}, ${VERBS[next]}`;
  return `${capital(words)}${more.length > 0 ? ` +${more.length}` : ""}`;
}

/** The same in the column's nine letters: "Farms +3", and "Sells" for a bot that only stands there. */
function shortly(bot: Bot): string {
  const { first, lines } = setupOf(bot, "c");
  const does = lines.filter((line) => line.on && emptyBlank(line) === null);
  const alone = first === "stand" ? does[0] : undefined;
  const more = does.length - (alone === undefined ? 0 : 1);
  const main =
    alone !== undefined
      ? capital(VERBS[alone.kind])
      : first === "hold" && bot.turns?.front.use != null
        ? "Farms"
        : (FIRST_LINES.find((one) => one.value === first)?.short ?? "");
  return more > 0 ? `${main} +${more}` : main;
}

const verbOf = (first: FirstLine) => FIRST_LINES.find((one) => one.value === first)?.verb ?? "";

/** The main activity, and which line comes next. */
function routineLine(bot: Bot, clock: number): string {
  const { turns } = bot;
  if (turns === null || notOnline(bot) !== null || turns.turn !== null) {
    return doingLine(bot);
  }
  const next = turns.plan.tasks
    .filter((task) => task.when.at === "every" && turns.due[task.key] !== undefined)
    .toSorted((one, other) => (turns.due[one.key] ?? 0) - (turns.due[other.key] ?? 0))[0];
  const line = setupOf(bot, "c").lines.find((one) => one.id === next?.key);
  const main = mainProblem(bot, turns.plan.main) ?? mainWords(turns.plan.main, turns);
  return next === undefined || line === undefined
    ? main
    : `${main}, ${VERBS[line.kind]} in ${countdown((turns.due[next.key] ?? 0) - clock)}`;
}

export const ROUTINE_ACTIVITY: Activity = {
  name: verbs,
  short: shortly,
  line: routineLine,
  Cards,
  CardActions,
  workshop: {
    intro: "Scripts and custom jobs. One that declares its sentence can be added as a line.",
    row: "How a script becomes a line",
    about:
      "A script says its sentence, with a blank for each setting. The app puts it into the catalogue.",
    Example: RoutineExample,
  },
};
