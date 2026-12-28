// Option B, "Lines like this are…": what a pressed line's kind is, chosen by pointing at it (D9-5). The app
// proposes how such lines begin, marks what changes in them, and shows which of the last lines that catches,
// before anything is kept. The pattern itself is behind "Edit the rule".
import { ChevronDownIcon, PlusIcon, TriangleAlertIcon } from "lucide-react";
import { type KeyboardEvent, useMemo, useState } from "react";
import { Field, INPUT, NumberField } from "../../d3/shared/fields";
import { moveByArrows } from "../../d9/useArrows";
import { useChatSwitches } from "../../frame/chat";
import { useAppWindow } from "../../frame/window";
import { count } from "../../shared/format";
import { Sheet } from "../../shared/Sheet";
import { Button, cx, Switch } from "../../shared/ui";
import {
  type ChatClass,
  type ChatRule,
  classOf,
  fits,
  PATTERN_MOST,
  partsOf,
  type Read,
  type RuleSet,
  wrongInPattern,
} from "../../shared/world/chatRules";
import { ANSWERS_FOR } from "../../shared/world/hugoRules";
import { setOf } from "../../shared/world/room";
import type { Bot } from "../../shared/world/types";
import { useWorld } from "../../shared/world/world";
import { ClassForm, missingIn, newClass } from "../ClassForm";
import { classesFor, draftFor, toldAlready, type Would, withDraft, wouldCatch } from "../draft";
import { OneLine } from "../Line";
import { ClassMark, lookOf } from "../looks";
import { lastLines } from "../reads";
import { TryLine } from "../TryLine";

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
  const { who } = useChatSwitches();
  const { note } = useAppWindow();
  const set = setOf(world, bot.server);
  const isAdmin = world.persona === "admin";
  const maySay = isAdmin || who === "everyone";
  const told = toldAlready(read);
  const [start] = useState(() => draftFor(read, `rule-${world.nextId}`));
  const [rule, setRule] = useState(start);
  const [brings, setBrings] = useState<ChatClass | null>(null);
  // The last lines as they were when the sheet opened: the list of what's caught stands still.
  const [lines] = useState(() => lastLines(world, bot, reads));
  const [then] = useState(reads);
  const { name, edition } = bot;
  // A longer start than that of the rule there is makes a rule of its own, before it.
  const isOther = start.gives !== "" && rule.pattern !== start.pattern;
  const kept: ChatRule = isOther ? { ...rule, id: `${start.id}-${world.nextId}` } : rule;
  const drafted = useMemo(() => {
    const one = { ...rule, id: isOther ? `${start.id}-own` : rule.id };
    const next = isOther
      ? { ...withDraft(set, one, brings), rules: [one, ...set.rules] }
      : withDraft(set, one, brings);
    return { set: next, would: wouldCatch(lines, then, next, one, { name, edition }) };
  }, [rule, brings, set, isOther, start.id, lines, then, name, edition]);
  const wrong = wrongInPattern(rule.pattern, rule.origin);
  const isPlayers = rule.origin === "player";
  const missing = brings === null ? null : missingIn(brings, set.classes);
  const isSame =
    rule === start ||
    (rule.gives === start.gives && rule.pattern === start.pattern && rule.within === start.within);
  const canKeep =
    told === null && maySay && wrong === null && rule.gives !== "" && missing === null && !isSame;
  const keep = () => {
    if (!canKeep) {
      return;
    }
    const one = brings === null ? null : { ...brings, name: brings.name.trim() };
    const called = one?.name ?? classOf(set, rule.gives)?.name ?? "";
    if (isAdmin) {
      if (one !== null) {
        act({ type: "chat", step: { do: "keep-class", server: bot.server, one } });
      }
      act({
        type: "chat",
        step: { do: "keep-rule", server: bot.server, one: kept, first: isOther },
      });
      note(`Lines like this are “${called}” now, the old ones too.`);
    } else {
      act({
        type: "chat",
        step: { do: "suggest", server: bot.server, rule: kept, brings: one, first: isOther },
      });
      note("Suggested. The lines look like this once an admin takes it.");
    }
    onClose();
  };
  const title = told === null && maySay ? "Lines like this are…" : "What this line is";
  return (
    <Sheet
      name="lines-like-this"
      title={title}
      wide
      onClose={onClose}
      footer={
        told !== null || !maySay ? undefined : (
          <>
            <Button data-name="keep" disabled={!canKeep} onClick={keep}>
              {isAdmin ? "Save" : "Suggest it"}
            </Button>
            <Button data-name="cancel" variant="outline" onClick={onClose}>
              Cancel
            </Button>
            <span className="min-w-0 flex-1 text-right text-note text-muted-foreground">
              {isAdmin ? "For every bot on this server" : "An admin takes it or not"}
            </span>
          </>
        )
      }
    >
      {told !== null ? (
        <Told read={read} bot={bot} why={told} />
      ) : !maySay ? (
        <Told
          read={read}
          bot={bot}
          why={`${
            read.gives === null
              ? "No rule says what it is, so it's shown as “Server”."
              : `It's “${read.gives.name}”.`
          } The admins and whoever made the preset say what a line is.`}
        />
      ) : (
        <>
          <Begins rule={rule} text={read.text} isWrong={wrong !== null} />
          <Classes
            classes={classesFor(set, rule)}
            chosen={rule.gives}
            isNew={brings !== null}
            onChoose={(gives) => {
              setBrings(null);
              setRule({ ...rule, gives });
            }}
            onNew={() => {
              const one = newClass(`class-${world.nextId}`, rule.origin);
              setBrings(isPlayers ? { ...one, group: "players" } : one);
              setRule({ ...rule, gives: one.id });
            }}
          />
          {brings === null ? null : (
            <div className="surface-quiet p-3">
              <ClassForm
                one={brings}
                sample={read}
                bot={bot.name}
                fixedOrigin="As the line is."
                problem={brings.name.trim() === "" ? null : missing}
                onChange={(one) =>
                  // A quiet class is under the chip "Quiet"; the others are among all lines.
                  setBrings({
                    ...one,
                    group: isPlayers ? "players" : one.style.weight === "quiet" ? "quiet" : null,
                  })
                }
              />
            </div>
          )}
          <Catches would={drafted.would} bot={bot} isWrong={wrong !== null} of={lines.length} />
          <Exact
            rule={rule}
            wrong={wrong}
            set={drafted.set}
            bot={bot}
            onChange={(change) => setRule({ ...rule, ...change })}
          />
        </>
      )}
    </Sheet>
  );
}

function Told({ read, bot, why }: { read: Read; bot: Bot; why: string }) {
  const allowed = useChatSwitches();
  return (
    <>
      <OneLine read={read} look={lookOf(read, allowed)} bot={bot.name} />
      <p data-name="told-already">{why}</p>
    </>
  );
}

/** The line in two kinds of parts: what every such line begins with, and what changes. */
function Begins({ rule, text, isWrong }: { rule: ChatRule; text: string; isWrong: boolean }) {
  const parts = partsOf(rule.pattern) ?? [];
  const isFitting = !isWrong && fits(rule.pattern, text) !== null;
  // Where each part stands in this line: a blank goes until the next fixed text.
  const pieces: { text: string; fixed: boolean }[] = [];
  let rest = text;
  for (const [nth, part] of (isFitting ? parts : []).entries()) {
    if (typeof part === "string") {
      pieces.push({ text: rest.slice(0, part.length), fixed: true });
      rest = rest.slice(part.length);
    } else {
      const next = parts[nth + 1];
      const until = typeof next === "string" ? rest.indexOf(next, 1) : rest.length;
      pieces.push({ text: rest.slice(0, until), fixed: false });
      rest = rest.slice(until);
    }
  }
  if (rest !== "") {
    pieces.push({ text: rest, fixed: false });
  }
  return (
    <div className="flex flex-col gap-1.5">
      <p
        data-name="line-start"
        className="rounded-md bg-console-bg p-2 font-mono text-xs leading-6 break-words text-console-fg"
      >
        {pieces.map((piece, nth) => (
          <span
            // biome-ignore lint/suspicious/noArrayIndexKey: they never change their places
            key={nth}
            data-fixed={piece.fixed}
            className={
              piece.fixed
                ? "rounded-sm bg-primary/20 px-0.5 font-semibold whitespace-pre-wrap"
                : "border-b border-dashed border-console-muted text-console-muted"
            }
          >
            {piece.text}
          </span>
        ))}
      </p>
      <p className="text-note text-muted-foreground">
        {isFitting
          ? "Lines that begin with the marked part. What's dashed is different each time."
          : "This line doesn't begin like the rule any more."}
      </p>
    </div>
  );
}

function Classes({
  classes,
  chosen,
  isNew,
  onChoose,
  onNew,
}: {
  classes: readonly ChatClass[];
  chosen: string;
  isNew: boolean;
  onChoose: (id: string) => void;
  onNew: () => void;
}) {
  const allowed = useChatSwitches();
  const isAny = isNew || classes.some(({ id }) => id === chosen);
  return (
    <fieldset
      data-name="class-choice"
      aria-label="Lines like this are"
      onKeyDown={(event: KeyboardEvent<HTMLFieldSetElement>) => moveByArrows(event)}
      className="flex flex-wrap gap-1.5"
    >
      {classes.map((one, nth) => (
        <button
          key={one.id}
          type="button"
          data-name={`choose-${one.id}`}
          aria-pressed={one.id === chosen}
          tabIndex={one.id === chosen || (!isAny && nth === 0) ? 0 : -1}
          onClick={() => onChoose(one.id)}
          className="inline-flex h-8 items-center surface-choice px-2 text-note font-semibold control-size"
        >
          <ClassMark one={one} allowed={allowed} />
        </button>
      ))}
      <button
        type="button"
        data-name="choose-new"
        aria-pressed={isNew}
        tabIndex={isNew || (!isAny && classes.length === 0) ? 0 : -1}
        onClick={onNew}
        className="inline-flex h-8 items-center gap-1.5 surface-choice px-2.5 text-note font-semibold control-size"
      >
        <PlusIcon aria-hidden className="size-4" />A new class
      </button>
    </fieldset>
  );
}

/** Which of the last lines it would catch, before it's kept. */
function Catches({
  would: { lines, others, isDoubtful },
  bot,
  isWrong,
  of,
}: {
  would: Would;
  bot: Bot;
  isWrong: boolean;
  of: number;
}) {
  const allowed = useChatSwitches();
  return (
    <section
      data-name="would-catch"
      aria-label="What it would catch"
      className="flex flex-col gap-1.5"
    >
      <p>
        <span className="font-semibold">
          {isWrong ? "No line" : `${count(lines.length)} of the last ${count(of)} lines`}
        </span>
        {isWrong
          ? " while the rule isn't right."
          : lines.length === 1
            ? " begins so."
            : " begin so."}
        {others === 0
          ? ""
          : ` ${count(others)} of them ${others === 1 ? "has" : "have"} another class now.`}
      </p>
      {isWrong || lines.length === 0 ? null : (
        <ol
          aria-label="Lines it would catch"
          // biome-ignore lint/a11y/noNoninteractiveTabindex: it scrolls, and has nothing to press in it
          tabIndex={0}
          className="flex max-h-32 flex-col gap-0.5 overflow-y-auto rounded-md bg-console-bg p-1 -outline-offset-2"
        >
          {lines.toReversed().map((one) => (
            <li key={one.id} data-name="caught" className="[&>div]:p-0">
              <OneLine read={one} look={lookOf(one, allowed)} bot={bot.name} />
            </li>
          ))}
        </ol>
      )}
      {isDoubtful ? (
        <p data-name="could-be-players" className="flex items-start gap-1.5 tone-warning tone-word">
          <TriangleAlertIcon aria-hidden className="mt-0.5 size-4 shrink-0 text-warning" />
          <span>
            <span className="font-semibold">A player could write this line.</span> Nothing says yet
            how a player's line begins on this server.
          </span>
        </p>
      ) : null}
    </section>
  );
}

/** The rule as text, for whoever wants it, with "Try a line". */
function Exact({
  rule,
  wrong,
  set,
  bot,
  onChange,
}: {
  rule: ChatRule;
  wrong: string | null;
  set: RuleSet;
  bot: Bot;
  onChange: (change: Partial<ChatRule>) => void;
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
          <Field
            name="rule-pattern-field"
            label="How the line begins"
            problem={wrong === "" ? null : wrong}
            hint={
              rule.origin === "player"
                ? "{sender} is where the player's name stands, {any} is whatever changes."
                : "{any} is whatever changes."
            }
          >
            {({ id, describedBy, invalid }) => (
              <input
                id={id}
                data-name="rule-text"
                type="text"
                spellCheck={false}
                autoComplete="off"
                maxLength={PATTERN_MOST + 8}
                aria-describedby={describedBy}
                aria-invalid={invalid}
                value={rule.pattern}
                onChange={(event) => onChange({ pattern: event.target.value })}
                className={cx(INPUT, "w-full font-mono")}
              />
            )}
          </Field>
          {rule.origin === "server" ? (
            <div className="flex flex-wrap items-center gap-x-3 gap-y-1.5">
              <span className="flex items-center gap-2">
                <Switch
                  label="Only soon after a line of the bot's own"
                  on={rule.within !== null}
                  onChange={(on) => onChange({ within: on ? ANSWERS_FOR : null })}
                />
                Only soon after a line of the bot's own
              </span>
              {rule.within === null ? null : (
                <NumberField
                  label="How soon"
                  hideLabel
                  unit="seconds"
                  value={rule.within}
                  min={1}
                  max={60}
                  onChange={(value) => onChange({ within: value })}
                />
              )}
            </div>
          ) : null}
          <div className="flex flex-col gap-1.5">
            <h3 className="type-section">Try a line</h3>
            <TryLine set={set} bot={bot} headline={false} />
          </div>
        </div>
      ) : null}
    </div>
  );
}
