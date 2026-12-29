// Option C, "Chat rules": the classes the app knows, each with what it does. What a class catches is said with
// examples: the lines shown that no rule fits, to tick, and the app finds what they have in common: how they
// begin, the whole line where they're to stand out, or where the name stands. No pattern is typed, and no look
// is chosen.
import { ArrowLeftIcon, ChevronRightIcon, Trash2Icon } from "lucide-react";
import { useEffect, useMemo, useRef, useState } from "react";
import { useChatSwitches } from "../../frame/chat";
import { useAppWindow } from "../../frame/window";
import { count } from "../../shared/format";
import { Sheet } from "../../shared/Sheet";
import { Button } from "../../shared/ui";
import {
  type ChatClass,
  type ChatRule,
  classOf,
  guessedForm,
  HOW_OF,
  inWords,
  isUntold,
  likeBefore,
  playersIn,
  type Read,
  type RoomLine,
  type RuleSet,
  startOfAll,
  stoppedSince,
  wholeOfAll,
} from "../../shared/world/chatRules";
import { setOf } from "../../shared/world/room";
import type { Bot } from "../../shared/world/types";
import { useWorld } from "../../shared/world/world";
import { withDraft, wouldCatch, wrongIn } from "../draft";
import { foldsAtAll } from "../foldRows";
import { OneLine } from "../Line";
import { ALL_ALLOWED, ClassMark, lookOf } from "../looks";
import { OwnSwitches } from "../OwnSwitches";
import { PrivateNote } from "../PrivateNote";
import { Stopped } from "../RuleRow";
import { ofShown, useRawLines } from "../reads";
import { TryLine } from "../TryLine";
import { WhereName } from "../WhereName";
import { ForWhom, Problem } from "../Would";
import { doesOf, wordsOf } from "./does";

/** How many of a class's lines are shown, and how many different ones there are to tick. */
const SHOWN = 3;
const TO_TICK = 14;

export function KnownRules({
  bot,
  reads,
  onClose,
}: {
  bot: Bot;
  reads: readonly Read[];
  onClose: () => void;
}) {
  const { world } = useWorld();
  const set = setOf(world, bot.server);
  const [at, setAt] = useState<string | null>(null);
  // The lines as they were when it was opened: nothing comes between somebody and what they tick.
  const raw = useRawLines(bot);
  const [lines] = useState(raw);
  const [then] = useState(reads);
  const [ticked, setTicked] = useState<readonly string[]>([]);
  const one = at === null ? null : classOf(set, at);
  return (
    <Sheet
      name="known-rules"
      title={one === null ? "Chat rules" : one.name}
      wide
      onClose={onClose}
      footer={
        one === null || ticked.length === 0 ? undefined : (
          <Adds
            // Another line first is another name to press on.
            key={ticked[0]}
            one={one}
            set={set}
            bot={bot}
            lines={lines}
            reads={then}
            ticked={ticked}
            onDone={() => setTicked([])}
          />
        )
      }
    >
      {one === null ? (
        <List set={set} reads={reads} onOpen={setAt} />
      ) : (
        <One
          key={one.id}
          one={one}
          set={set}
          bot={bot}
          reads={reads}
          then={then}
          ticked={ticked}
          onTick={setTicked}
          onBack={() => {
            setTicked([]);
            setAt(null);
          }}
        />
      )}
    </Sheet>
  );
}

/** Whether `read` is of the class `id`; what's built in has no rule, and neither has a plain player's line. */
const isOf = ({ gives, toBot, writer }: Read, id: string): boolean =>
  id === "said"
    ? toBot !== null
    : id === "players"
      ? (writer === "named" || writer === "form") && toBot === null
      : gives?.id === id && writer !== "bot";

function List({
  set,
  reads,
  onOpen,
}: {
  set: RuleSet;
  reads: readonly Read[];
  onOpen: (id: string) => void;
}) {
  const switches = useChatSwitches();
  const none = reads.filter(isUntold).length;
  const stopped = useMemo(
    () => set.rules.filter((rule) => stoppedSince(reads, rule) !== null),
    [set, reads],
  );
  return (
    <>
      <p className="text-muted-foreground">
        What the app makes of this server's chat, in the {reads.length} lines shown. Open one to see
        what it catches, or to add to it.
      </p>
      <ul data-name="known-classes" className="overflow-hidden rule-y surface-list">
        {set.classes.map((one) => (
          <li key={one.id}>
            <button
              type="button"
              data-name={`known-${one.id}`}
              onClick={() => onOpen(one.id)}
              className="flex w-full items-center gap-3 px-3 py-2 text-left -outline-offset-2 hover:bg-accent"
            >
              <span className="flex min-w-0 flex-1 flex-col">
                <span className="font-semibold">
                  <ClassMark one={one} allowed={ALL_ALLOWED} />
                </span>
                <span className="pl-6.5 text-note text-muted-foreground">{doesOf(one.id)}</span>
                {stopped.map((rule) =>
                  rule.gives === one.id ? (
                    <span key={rule.id} className="pl-6.5">
                      <Stopped rule={rule} reads={reads} />
                    </span>
                  ) : null,
                )}
              </span>
              <span
                data-name="known-many"
                className="shrink-0 text-note text-muted-foreground tabular-nums"
              >
                {count(reads.filter((read) => isOf(read, one.id)).length)}
              </span>
              <ChevronRightIcon aria-hidden className="size-4 shrink-0 text-muted-foreground" />
            </button>
          </li>
        ))}
      </ul>
      <p data-name="unknown-lines" className="text-note text-muted-foreground">
        {none === 0
          ? "Every line shown is one of these."
          : `${ofShown(none, reads)} fit no rule and name nobody. They're plain.`}
      </p>
      <PrivateNote set={set} />
      <OwnSwitches
        folds={set.classes.flatMap(({ id, meaning }) =>
          foldsAtAll({ switches, mine: { unfolded: [] }, hasSales: true }, meaning)
            ? [{ id, them: wordsOf(id).them }]
            : [],
        )}
      />
    </>
  );
}

function One({
  one,
  set,
  bot,
  reads,
  then,
  ticked,
  onTick,
  onBack,
}: {
  one: ChatClass;
  set: RuleSet;
  bot: Bot;
  reads: readonly Read[];
  /** The lines as they were when the sheet was opened. */
  then: readonly Read[];
  ticked: readonly string[];
  onTick: (texts: readonly string[]) => void;
  onBack: () => void;
}) {
  const { world, act } = useWorld();
  const back = useRef<HTMLButtonElement>(null);
  useEffect(() => back.current?.focus({ preventScroll: true }), []);
  const mayChange = world.persona === "admin" && one.id !== "said";
  const rules = set.rules.filter(({ gives }) => gives === one.id);
  const caught = reads.filter((read) => isOf(read, one.id));
  const toTick = useMemo(() => {
    const each = new Map<string, number>();
    for (const read of then.toReversed()) {
      const text = read.text.trim();
      // What was read when the sheet opened may have got a rule since.
      if (isUntold(read) && !reads.some((now) => now.id === read.id && now.rule !== null)) {
        each.set(text, (each.get(text) ?? 0) + 1);
      }
    }
    return (
      [...each]
        .slice(0, TO_TICK)
        .map(([text, many]) => {
          const before = likeBefore(set, then, text);
          return { text, many, before: before?.gives === one.id ? before : null };
        })
        // Those the class had until the server changed how they begin come first.
        .toSorted((a, b) => Number(b.before !== null) - Number(a.before !== null))
    );
  }, [then, reads, set, one.id]);
  return (
    <>
      <div className="flex flex-col gap-1">
        <Button
          ref={back}
          data-name="all-classes"
          variant="ghost"
          size="sm"
          onClick={onBack}
          className="-ml-2 self-start"
        >
          <ArrowLeftIcon aria-hidden />
          All classes
        </Button>
        <p>{doesOf(one.id)}</p>
      </div>
      <section data-name="catches-now" className="flex flex-col gap-1.5">
        <h3 className="type-section">What it catches now</h3>
        {rules.length === 0 ? (
          <p className="text-muted-foreground">
            {one.id === "said"
              ? "Only what the server says is private, and lines that name the bot."
              : one.id === "players"
                ? "Every line the server names a player for."
                : "Nothing yet."}
          </p>
        ) : (
          <ul className="rule-y">
            {rules.map((rule) => (
              <Caught
                key={rule.id}
                rule={rule}
                reads={reads}
                onDelete={
                  mayChange
                    ? () =>
                        act({
                          type: "chat",
                          step: { do: "delete-rule", server: bot.server, id: rule.id },
                        })
                    : null
                }
              />
            ))}
          </ul>
        )}
        {caught.length === 0 ? null : (
          <div className="flex flex-col gap-1">
            {caught
              .slice(-SHOWN)
              .toReversed()
              .map((read) => (
                <OneLine
                  key={read.id}
                  read={read}
                  look={lookOf(read, ALL_ALLOWED)}
                  bot={bot.name}
                />
              ))}
          </div>
        )}
      </section>
      {mayChange ? (
        <fieldset data-name="what-else" className="flex flex-col gap-1.5">
          <legend className="mb-1.5 type-section">What else is one of these?</legend>
          {toTick.length === 0 ? (
            <p className="text-muted-foreground">Every line shown is something already.</p>
          ) : (
            <>
              <p className="text-muted-foreground">
                Lines no rule fits, the newest first. Tick one or two of a kind, and the app finds
                the others.
              </p>
              <ul className="rule-y surface-list">
                {toTick.map(({ text, many, before }) => (
                  <li key={text}>
                    <label
                      data-name="to-tick"
                      className="flex min-h-8 cursor-pointer items-start gap-2 px-2.5 py-1.5 hover:bg-accent"
                    >
                      <input
                        type="checkbox"
                        checked={ticked.includes(text)}
                        onChange={(event) =>
                          onTick(
                            event.target.checked
                              ? [...ticked, text]
                              : ticked.filter((other) => other !== text),
                          )
                        }
                        className="mt-0.5 size-4 shrink-0 accent-primary"
                      />
                      <span className="min-w-0 flex-1 font-mono text-xs leading-5 break-words">
                        {text}
                        {before === null ? null : (
                          <span
                            data-name="like-before"
                            className="block font-sans text-note text-muted-foreground"
                          >
                            Like {inWords(before.pattern)} before.
                          </span>
                        )}
                      </span>
                      {many === 1 ? null : (
                        <span className="shrink-0 text-note text-muted-foreground">
                          {many} times
                        </span>
                      )}
                    </label>
                  </li>
                ))}
              </ul>
            </>
          )}
        </fieldset>
      ) : one.id === "said" ? null : (
        <p data-name="rules-who" className="text-muted-foreground">
          An admin says what else is one of these, for the whole fleet.
        </p>
      )}
      <section className="flex flex-col gap-1.5">
        <h3 className="type-section">Try a line</h3>
        <TryLine set={set} bot={bot} headline={false} />
      </section>
    </>
  );
}

function Caught({
  rule,
  reads,
  onDelete,
}: {
  rule: ChatRule;
  reads: readonly Read[];
  onDelete: (() => void) | null;
}) {
  const said = inWords(rule.pattern);
  return (
    <li data-name="known-start" className="flex items-center gap-2 py-1">
      <span className="min-w-0 flex-1">
        {rule.how === "start"
          ? "Begins with"
          : rule.how === "whole"
            ? "The whole line fits"
            : "A player's form:"}{" "}
        <code className="font-mono break-words whitespace-pre-wrap">{said}</code>
        <span className="text-note text-muted-foreground">
          , {ofShown(reads.filter((read) => read.rule?.id === rule.id).length, reads)}
        </span>
        <Stopped rule={rule} reads={reads} />
      </span>
      {onDelete === null ? null : (
        <Button
          data-name="start-delete"
          variant="ghost"
          size="icon-sm"
          aria-label={`Not any more: ${said}`}
          onClick={onDelete}
        >
          <Trash2Icon aria-hidden />
        </Button>
      )}
    </li>
  );
}

/** What the ticked lines have in common, as the rule that gives `one`; null if they have nothing. */
function ruleOf(
  one: ChatClass,
  ticked: readonly string[],
  id: string,
  names: ReadonlySet<string>,
): ChatRule | null {
  const how = HOW_OF[one.meaning];
  const pattern =
    how === "start"
      ? startOfAll(ticked)
      : how === "whole"
        ? wholeOfAll(ticked, names)
        : guessedForm(ticked[0] ?? "", names);
  return pattern === null ? null : { id, how, pattern, gives: one.id };
}

/** At the sheet's foot, once something is ticked: what those have in common, what that catches, and the press. */
function Adds({
  one,
  set,
  bot,
  lines,
  reads,
  ticked,
  onDone,
}: {
  one: ChatClass;
  set: RuleSet;
  bot: Bot;
  lines: readonly RoomLine[];
  reads: readonly Read[];
  ticked: readonly string[];
  onDone: () => void;
}) {
  const { world, act } = useWorld();
  const { note } = useAppWindow();
  /** The player's form, where somebody pressed on the name. */
  const [form, setForm] = useState<string | null>(null);
  const names = useMemo(() => playersIn(reads, bot.name), [reads, bot.name]);
  const isPlayers = HOW_OF[one.meaning] === "form";
  const id = `rule-${world.nextId}`;
  const rule: ChatRule | null =
    isPlayers && form !== null
      ? { id, how: "form", pattern: form, gives: one.id }
      : ruleOf(one, ticked, id, names);
  const problem = rule === null ? null : wrongIn(set, rule, reads, bot.name);
  const would =
    rule === null ? null : wouldCatch(lines, reads, withDraft(set, rule, null), rule, bot);
  return (
    <div data-name="ticked" className="flex min-w-0 flex-1 flex-col gap-2">
      {isPlayers ? (
        <WhereName text={ticked[0] ?? ""} pattern={rule?.pattern ?? ""} onChoose={setForm} />
      ) : (
        <p aria-live="polite">
          {rule === null || would === null ? (
            "These have too little in common. Tick lines of one kind at a time."
          ) : (
            <>
              {rule.how === "whole" ? "The whole line fits" : "They begin with"}{" "}
              <code className="font-mono font-semibold">{inWords(rule.pattern)}</code>.{" "}
            </>
          )}
        </p>
      )}
      {rule === null || would === null || problem !== null ? null : (
        <p data-name="would-catch" data-many={would.lines.length} data-of={reads.length}>
          {ofShown(would.lines.length, reads)} {would.lines.length === 1 ? "does" : "do"}.
        </p>
      )}
      <Problem>{problem}</Problem>
      <div className="flex flex-wrap items-center gap-2">
        <Button
          data-name="keep"
          disabled={rule === null || problem !== null}
          onClick={() => {
            if (rule !== null) {
              act({ type: "chat", step: { do: "keep-rule", server: bot.server, one: rule } });
              note(
                `Lines like “${inWords(rule.pattern)}” are in “${one.name}” now, the old ones too.`,
                "stream",
              );
              onDone();
            }
          }}
        >
          Add to {one.name}
        </Button>
        <ForWhom server={bot.server} />
      </div>
    </div>
  );
}
