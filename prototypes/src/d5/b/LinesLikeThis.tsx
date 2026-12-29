// Option B, "Lines like this are…": what a pressed line's kind is, chosen by pointing at it (D9-5). Where nobody
// is named for a line, the first question is whether a player wrote it: that leads to where the name stands, and
// the other answer to the kinds of line. The app shows which of the lines shown it catches before anything is
// kept. The rule as text is behind "Edit the rule".
import { ChevronDownIcon, PlusIcon } from "lucide-react";
import { type KeyboardEvent, useMemo, useState } from "react";
import { Confirm } from "../../d9/Confirm";
import { moveByArrows } from "../../d9/useArrows";
import { useChatSwitches } from "../../frame/chat";
import { useAppWindow } from "../../frame/window";
import { Sheet } from "../../shared/Sheet";
import { Button, cx } from "../../shared/ui";
import {
  type ChatClass,
  type ChatRule,
  classOf,
  fixedStart,
  guessedForm,
  HOW_OF,
  inWords,
  likeBefore,
  playersIn,
  type Read,
  type RuleSet,
  standsOut,
  startOf,
} from "../../shared/world/chatRules";
import { serverOf } from "../../shared/world/jobs";
import { setOf } from "../../shared/world/room";
import type { Bot } from "../../shared/world/types";
import { useWorld } from "../../shared/world/world";
import { ClassForm, missingIn, newClass, tidied } from "../ClassForm";
import { ruleFor, whoWrote, withDraft, wouldCatch, wrongIn } from "../draft";
import { OneLine } from "../Line";
import { ClassMark, lookOf } from "../looks";
import { PatternField } from "../PatternField";
import { useRawLines } from "../reads";
import { TryLine } from "../TryLine";
import { WhereName } from "../WhereName";
import { ForWhom, Problem, WouldCatch } from "../Would";

type Who = "player" | "server";

export function LinesLikeThis({
  bot,
  read,
  reads,
  onClose,
}: {
  bot: Bot;
  /** The line that was pressed, as it was then. */
  read: Read;
  reads: readonly Read[];
  onClose: () => void;
}) {
  const { world, act } = useWorld();
  const { who: whoMay } = useChatSwitches();
  const { note } = useAppWindow();
  const set = setOf(world, bot.server);
  const isAdmin = world.persona === "admin";
  const told = whoWrote(read);
  // The lines as they were when the sheet opened: the list of what's caught stands still.
  const raw = useRawLines(bot);
  const [lines] = useState(raw);
  const [then] = useState(reads);
  const [names] = useState(() => playersIn(reads, bot.name));
  const [before] = useState(() => (read.rule === null ? likeBefore(set, reads, read.text) : null));
  const [id] = useState(() => `rule-${world.nextId}`);
  const [who, setWho] = useState<Who | null>(read.rule === null ? null : "server");
  const [rule, setRule] = useState<ChatRule>(
    () => read.rule ?? { id, how: "start", pattern: startOf(read.text), gives: "" },
  );
  const [brings, setBrings] = useState<ChatClass | null>(null);
  const { name, edition } = bot;
  // A longer start than that of the rule there is makes a rule of its own, which comes before it.
  const isOther =
    read.rule !== null &&
    rule.id === read.rule.id &&
    rule.pattern !== read.rule.pattern &&
    fixedStart(rule.pattern).startsWith(fixedStart(read.rule.pattern));
  const kept: ChatRule = useMemo(() => (isOther ? { ...rule, id } : rule), [isOther, rule, id]);
  const drafted = useMemo(() => {
    const next = withDraft(set, kept, brings);
    return { set: next, would: wouldCatch(lines, then, next, kept, { name, edition }) };
  }, [kept, brings, set, lines, then, name, edition]);

  if (told !== null || (!isAdmin && whoMay === "admins")) {
    return (
      <Sheet name="lines-like-this" title="What this line is" wide onClose={onClose}>
        <Told read={read} bot={bot} why={told ?? knownOf(read)} />
        {isAdmin && read.rule !== null ? (
          <NoPlayers rule={read.rule} bot={bot} onDone={onClose} />
        ) : null}
      </Sheet>
    );
  }

  const problem = wrongIn(set, kept, then, name);
  const missing = brings === null ? null : missingIn(brings, set.classes);
  const isSame =
    read.rule !== null && rule.gives === read.rule.gives && rule.pattern === read.rule.pattern;
  const isReady = rule.how === "form" ? rule.pattern !== "" : rule.gives !== "";
  const canKeep = who !== null && problem === null && missing === null && isReady && !isSame;
  const answer = (next: Who) => {
    setWho(next);
    setBrings(null);
    setRule(
      next === "player"
        ? {
            id,
            how: "form",
            pattern: guessedForm(read.text, names) ?? "",
            gives: set.classes.find(({ meaning }) => meaning === "talk")?.id ?? "",
          }
        : { id, how: "start", pattern: startOf(read.text), gives: "" },
    );
  };
  const choose = (one: ChatClass) => {
    setBrings(null);
    setRule(
      HOW_OF[one.meaning] === rule.how
        ? { ...rule, gives: one.id }
        : read.rule !== null && HOW_OF[one.meaning] === read.rule.how
          ? { ...read.rule, gives: one.id }
          : ruleFor(one, read.text, id, names),
    );
  };
  const chooseNew = () => {
    const one = newClass(`class-${world.nextId}`, "noise");
    setBrings(one);
    setRule(rule.how === "start" ? { ...rule, gives: one.id } : ruleFor(one, read.text, id, names));
  };
  const keep = () => {
    const one = brings === null ? null : tidied(brings);
    const called = one?.name ?? classOf(set, rule.gives)?.name ?? "a player's";
    const { server } = bot;
    act({
      type: "chat",
      step: isAdmin
        ? { do: "keep-rule", server, one: kept, ...(one === null ? {} : { brings: one }) }
        : { do: "suggest", server, rule: kept },
    });
    onClose();
    note(
      isAdmin
        ? `Lines like this are “${called}” now, the old ones too.`
        : "Suggested. The lines look like this once an admin takes it.",
      "stream",
    );
  };
  const isPlayers = who === "player";
  return (
    <Sheet
      name="lines-like-this"
      title="Lines like this are…"
      wide
      onClose={onClose}
      footer={
        <>
          <Button data-name="keep" disabled={!canKeep} onClick={keep}>
            {isAdmin ? "Save" : "Suggest it"}
          </Button>
          <Button data-name="cancel" variant="outline" onClick={onClose}>
            Cancel
          </Button>
          <ForWhom server={bot.server} />
        </>
      }
    >
      <OneLine read={read} look={lookOf(read, { palette: "8", highlight: "on" })} bot={name} />
      {read.rule === null ? <WhoWroteIt who={who} onAnswer={answer} /> : null}
      {who === null ? null : isPlayers && !isAdmin ? (
        <p data-name="only-admins">
          Only an admin can say how a player's line looks on {serverOf(bot.server).name}.
        </p>
      ) : (
        <>
          {isPlayers ? (
            <WhereName
              text={read.text}
              pattern={rule.pattern}
              onChoose={(pattern) => setRule({ ...rule, pattern })}
            />
          ) : (
            <Classes
              classes={set.classes.filter(
                ({ meaning }) => HOW_OF[meaning] !== "form" && (isAdmin || !standsOut(meaning)),
              )}
              before={before}
              chosen={rule.gives}
              isNew={brings !== null}
              onChoose={choose}
              onNew={isAdmin ? chooseNew : null}
            />
          )}
          {brings === null ? null : (
            <div className="surface-quiet p-3">
              <ClassForm
                one={brings}
                sample={read}
                bot={name}
                problem={missing}
                onChange={setBrings}
              />
            </div>
          )}
          <Problem>{problem}</Problem>
          {rule.pattern === "" ? null : (
            <WouldCatch
              would={drafted.would}
              how={rule.how}
              of={then}
              bot={name}
              isWrong={problem !== null}
            />
          )}
          <Exact
            rule={rule}
            problem={problem}
            set={drafted.set}
            reads={then}
            bot={bot}
            onChange={(pattern) => setRule({ ...rule, pattern })}
          />
        </>
      )}
    </Sheet>
  );
}

/** What's known of a line nobody is named for, for somebody who can't change it. */
const knownOf = ({ gives, rule }: Read): string =>
  `${
    gives === null || rule === null
      ? "The server didn't say who wrote it, and no rule says what it is."
      : `It's “${gives.name}”: ${
          rule.how === "whole" ? "the whole line fits" : "it begins with"
        } “${inWords(rule.pattern)}”.`
  } The admins and whoever made the preset say what a line is.`;

function Told({ read, bot, why }: { read: Read; bot: Bot; why: string }) {
  const allowed = useChatSwitches();
  return (
    <>
      <OneLine read={read} look={lookOf(read, allowed)} bot={bot.name} />
      <p data-name="told-already">{why}</p>
    </>
  );
}

/** Takes a player's form away again: nothing else says it's wrong. */
function NoPlayers({ rule, bot, onDone }: { rule: ChatRule; bot: Bot; onDone: () => void }) {
  const { act } = useWorld();
  const [asks, setAsks] = useState(false);
  return asks ? (
    <Confirm
      name="form-asks"
      yes="It isn't a player's"
      onNo={() => setAsks(false)}
      onYes={() => {
        act({ type: "chat", step: { do: "delete-rule", server: bot.server, id: rule.id } });
        onDone();
      }}
    >
      Then no line with “{inWords(rule.pattern)}” is told as a player's any more, for everyone in
      the fleet.
    </Confirm>
  ) : (
    <Button
      data-name="no-players"
      variant="outline"
      size="sm"
      onClick={() => setAsks(true)}
      className="self-start"
    >
      This isn't how a player's line looks
    </Button>
  );
}

const ANSWERS: readonly { value: Who; label: string }[] = [
  { value: "player", label: "A player" },
  { value: "server", label: "The server" },
];

function WhoWroteIt({ who, onAnswer }: { who: Who | null; onAnswer: (who: Who) => void }) {
  return (
    <div className="flex flex-col gap-1.5">
      <p id="who-wrote" className="font-semibold">
        Did a player write this, or the server?
      </p>
      <p className="text-note text-muted-foreground">
        The server didn't say. A player's line has their name in it, with their words behind it.
      </p>
      <fieldset
        data-name="who-wrote"
        aria-labelledby="who-wrote"
        onKeyDown={(event: KeyboardEvent<HTMLFieldSetElement>) => moveByArrows(event)}
        className="flex gap-1.5"
      >
        {ANSWERS.map(({ value, label }, nth) => (
          <button
            key={value}
            type="button"
            data-name={`by-${value}`}
            aria-pressed={who === value}
            tabIndex={who === value || (who === null && nth === 0) ? 0 : -1}
            onClick={() => onAnswer(value)}
            className="inline-flex h-8 items-center surface-choice px-3 font-semibold control-size"
          >
            {label}
          </button>
        ))}
      </fieldset>
    </div>
  );
}

/** The kinds of line there are: what's put away, and what stands out. */
function Classes({
  classes,
  before,
  chosen,
  isNew,
  onChoose,
  onNew,
}: {
  classes: readonly ChatClass[];
  /** The rule such lines fitted until the server changed how they begin: its class comes first. */
  before: ChatRule | null;
  chosen: string;
  isNew: boolean;
  onChoose: (one: ChatClass) => void;
  onNew: (() => void) | null;
}) {
  const allowed = useChatSwitches();
  const isFirst = (one: ChatClass) => one.id === before?.gives;
  const loose = classes
    .filter(({ meaning }) => !standsOut(meaning))
    .toSorted((one, other) => Number(isFirst(other)) - Number(isFirst(one)));
  const loud = classes.filter(({ meaning }) => standsOut(meaning));
  const isAny = isNew || classes.some(({ id }) => id === chosen);
  const button = (one: ChatClass, isStop: boolean) => (
    <button
      key={one.id}
      type="button"
      data-name={`choose-${one.id}`}
      aria-pressed={one.id === chosen}
      tabIndex={one.id === chosen || (!isAny && isStop) ? 0 : -1}
      onClick={() => onChoose(one)}
      className="inline-flex h-8 items-center surface-choice px-2 text-note font-semibold control-size"
    >
      <ClassMark one={one} allowed={allowed} />
    </button>
  );
  return (
    <fieldset
      data-name="class-choice"
      aria-label="Lines like this are"
      onKeyDown={(event: KeyboardEvent<HTMLFieldSetElement>) => moveByArrows(event)}
      className="flex flex-col gap-2"
    >
      <div className="flex flex-wrap items-center gap-1.5">
        <span className="w-full text-note font-semibold">
          Put them away: quiet, by how they begin
        </span>
        {loose.map((one, nth) => (
          <span key={one.id} className="inline-flex items-center gap-1.5">
            {button(one, nth === 0)}
            {isFirst(one) && before !== null ? (
              <span data-name="like-before" className="text-note text-muted-foreground">
                Like {inWords(before.pattern)} before.
              </span>
            ) : null}
          </span>
        ))}
        {onNew === null ? null : (
          <button
            type="button"
            data-name="choose-new"
            aria-pressed={isNew}
            tabIndex={isNew || (!isAny && loose.length === 0) ? 0 : -1}
            onClick={onNew}
            className="inline-flex h-8 items-center gap-1.5 surface-choice px-2.5 text-note font-semibold control-size"
          >
            <PlusIcon aria-hidden className="size-4" />A new kind of line
          </button>
        )}
      </div>
      {loud.length === 0 ? null : (
        <div className="flex flex-wrap items-center gap-1.5">
          <span className="w-full text-note font-semibold">
            Make them stand out: only where the whole line fits
          </span>
          {loud.map((one) => button(one, false))}
        </div>
      )}
    </fieldset>
  );
}

/** The rule as text, for whoever wants it, with "Try a line". */
function Exact({
  rule,
  problem,
  set,
  reads,
  bot,
  onChange,
}: {
  rule: ChatRule;
  problem: string | null;
  set: RuleSet;
  reads: readonly Read[];
  bot: Bot;
  onChange: (pattern: string) => void;
}) {
  const [isOpen, setOpen] = useState(false);
  return (
    <div className="flex flex-col gap-3">
      <Button
        data-name="edit-the-rule"
        variant="ghost"
        size="sm"
        aria-expanded={isOpen}
        onClick={() => setOpen(!isOpen)}
        className="-ml-2 self-start"
      >
        Edit the rule
        <ChevronDownIcon aria-hidden className={cx("motion-turn", isOpen && "rotate-180")} />
      </Button>
      {isOpen ? (
        <div data-name="exact-rule" className="flex flex-col gap-3 surface-quiet p-3">
          <PatternField
            how={rule.how}
            pattern={rule.pattern}
            problem={problem}
            reads={reads}
            bot={bot.name}
            onChange={onChange}
          />
          <div className="flex flex-col gap-1.5">
            <h3 className="type-section">Try a line</h3>
            <TryLine set={set} bot={bot} headline={false} />
          </div>
        </div>
      ) : null}
    </div>
  );
}
