// Option C, "Chat rules": the classes the app knows, each with what it does. What a class catches is said with
// examples: the recent lines no rule fits, to tick, and the app finds how they begin. No pattern is typed, and
// no look is chosen.
import { ArrowLeftIcon, ChevronRightIcon, Trash2Icon, TriangleAlertIcon } from "lucide-react";
import { useEffect, useMemo, useRef, useState } from "react";
import { useChatSwitches } from "../../frame/chat";
import { useAppWindow } from "../../frame/window";
import { count, plural } from "../../shared/format";
import { Sheet } from "../../shared/Sheet";
import { Button, Switch } from "../../shared/ui";
import {
  type ChatClass,
  type ChatRule,
  classOf,
  mayHave,
  type Read,
  type RoomLine,
  type RuleSet,
  readAll,
  startOfAll,
} from "../../shared/world/chatRules";
import type { KnownClass } from "../../shared/world/hugoRules";
import { setOf } from "../../shared/world/room";
import type { Bot } from "../../shared/world/types";
import { useWorld } from "../../shared/world/world";
import { withDraft, wouldCatch } from "../draft";
import { OneLine } from "../Line";
import { ALL_ALLOWED, ClassMark, lookOf } from "../looks";
import { lastLines, useMine } from "../reads";
import { TryLine } from "../TryLine";
import { DOES, FOLD_WORDS, foldsAtAll } from "./folds";

const doesOf = (id: string): string => DOES[id as KnownClass] ?? "";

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
  const [lines] = useState(() => lastLines(world, bot, reads));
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
            one={one}
            set={set}
            bot={bot}
            lines={lines}
            reads={reads}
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
          lines={lines}
          reads={reads}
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
const isOf = ({ gives, toBot, origin }: Read, id: string): boolean =>
  id === "said"
    ? toBot !== null
    : id === "players"
      ? origin === "player" && toBot === null
      : gives?.id === id;

function List({
  set,
  reads,
  onOpen,
}: {
  set: RuleSet;
  reads: readonly Read[];
  onOpen: (id: string) => void;
}) {
  const none = reads.filter((read) => isUnknown(read)).length;
  return (
    <>
      <p className="text-muted-foreground">
        What the app makes of this server's chat. Open one to see what it catches, or to add to it.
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
              </span>
              <span className="shrink-0 text-note text-muted-foreground">
                {count(reads.filter((read) => isOf(read, one.id)).length)}
              </span>
              <ChevronRightIcon aria-hidden className="size-4 shrink-0 text-muted-foreground" />
            </button>
          </li>
        ))}
      </ul>
      <p data-name="unknown-lines" className="text-note text-muted-foreground">
        {none === 0
          ? "Every line so far is one of these."
          : `${plural(none, "line")} no rule fits. They're shown as “Server”.`}
      </p>
    </>
  );
}

/** A line the app can't tell anything about: the server's, or a player's it can't know for one. */
const isUnknown = ({ rule, origin, toBot }: Read): boolean =>
  rule === null && toBot === null && origin === "server";

function One({
  one,
  set,
  bot,
  lines,
  reads,
  ticked,
  onTick,
  onBack,
}: {
  one: ChatClass;
  set: RuleSet;
  bot: Bot;
  lines: readonly RoomLine[];
  reads: readonly Read[];
  ticked: readonly string[];
  onTick: (texts: readonly string[]) => void;
  onBack: () => void;
}) {
  const { world, act } = useWorld();
  const switches = useChatSwitches();
  const [mine, setMine] = useMine();
  const back = useRef<HTMLButtonElement>(null);
  useEffect(() => back.current?.focus({ preventScroll: true }), []);
  const mayChange = world.persona === "admin" && one.id !== "said";
  const rules = set.rules.filter(({ gives }) => gives === one.id);
  const caught = reads.filter((read) => isOf(read, one.id));
  const toTick = useMemo(() => {
    const each = new Map<string, number>();
    for (const read of readAll(lines, { set, edition: bot.edition, bot: bot.name }).toReversed()) {
      const isBots = one.id === "sale" && read.origin === "bot" && read.rule === null;
      if ((isUnknown(read) || isBots) && read.by === null) {
        each.set(read.text, (each.get(read.text) ?? 0) + 1);
      }
    }
    return [...each].slice(0, TO_TICK);
  }, [lines, set, bot.edition, bot.name, one.id]);
  const isFolded = !mine.unfolded.includes(one.id);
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
        {foldsAtAll(switches, one.id) ? (
          <span className="flex items-center gap-2">
            <Switch
              data-name="fold-for-me"
              label={`Fold ${FOLD_WORDS[one.id].them} for me`}
              on={isFolded}
              onChange={(on) =>
                setMine({
                  unfolded: on
                    ? mine.unfolded.filter((id) => id !== one.id)
                    : [...mine.unfolded, one.id],
                })
              }
            />
            Fold {FOLD_WORDS[one.id].them} for me
          </span>
        ) : null}
      </div>
      <section data-name="catches-now" className="flex flex-col gap-1.5">
        <h3 className="type-section">What it catches now</h3>
        {rules.length === 0 ? (
          <p className="text-muted-foreground">
            {one.id === "said"
              ? "The app knows these by itself, on every server."
              : one.id === "players"
                ? "Every line Minecraft marks as a player's."
                : "Nothing yet."}
          </p>
        ) : (
          <ul className="rule-y">
            {rules.map((rule) => (
              <Caught
                key={rule.id}
                rule={rule}
                many={reads.filter((read) => read.rule?.id === rule.id).length}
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
            <p className="text-muted-foreground">
              Every one of the last {count(lines.length)} lines has a class already.
            </p>
          ) : (
            <>
              <p className="text-muted-foreground">
                Recent lines no rule fits. Tick one or two of a kind, and the app finds the others.
              </p>
              <ul className="rule-y surface-list">
                {toTick.map(([text, many]) => (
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
  many,
  onDelete,
}: {
  rule: ChatRule;
  many: number;
  onDelete: (() => void) | null;
}) {
  return (
    <li data-name="known-start" className="flex items-center gap-2 py-1">
      <span className="min-w-0 flex-1">
        Begins with{" "}
        <code className="font-mono break-words whitespace-pre-wrap">{asStart(rule.pattern)}</code>
        <span className="text-note text-muted-foreground">
          {rule.within === null ? "" : `, within ${rule.within} seconds after the bot's line`},{" "}
          {plural(many, "line")}
        </span>
      </span>
      {onDelete === null ? null : (
        <Button
          data-name="start-delete"
          variant="ghost"
          size="icon-sm"
          aria-label={`Not any more: ${asStart(rule.pattern)}`}
          onClick={onDelete}
        >
          <Trash2Icon aria-hidden />
        </Button>
      )}
    </li>
  );
}

/** A start as somebody reads it who never saw a pattern. */
const asStart = (pattern: string): string =>
  pattern
    .replace(/\s*\{any\}$/, "")
    .replaceAll("{any}", "…")
    .replaceAll("{sender}", "a player's name")
    .replaceAll("{{", "{")
    .replaceAll("}}", "}")
    .trim();

/** At the sheet's foot, once something is ticked: how those begin, what that catches, and the press for it. */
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
  const start = startOfAll(ticked);
  const isBots = lines.some((line) => line.kind === "own" && line.text === ticked[0]);
  const rule: ChatRule | null =
    start === null
      ? null
      : {
          id: `rule-${world.nextId}`,
          pattern: start.pattern,
          origin: isBots ? "bot" : start.origin,
          gives: one.id,
          within: null,
        };
  const fits = rule !== null && mayHave(rule.origin, one.origin);
  const would =
    rule === null ? null : wouldCatch(lines, reads, withDraft(set, rule, null), rule, bot);
  return (
    <div
      data-name="ticked"
      className="flex min-w-0 flex-1 flex-wrap items-center gap-x-3 gap-y-1.5"
    >
      <p aria-live="polite" className="min-w-0 flex-1 basis-60">
        {rule === null || would === null ? (
          "These begin differently. Tick lines of one kind at a time."
        ) : !fits ? (
          rule.origin === "player" ? (
            <>
              These look like a player's lines:{" "}
              <code className="font-mono">{asStart(rule.pattern)}</code>. They can only be players'
              talk.
            </>
          ) : (
            "No player's name stands at their start, so they can't be players' talk."
          )
        ) : (
          <>
            They begin with <code className="font-mono font-semibold">{asStart(rule.pattern)}</code>
            .{" "}
            <span data-name="would-catch">
              {count(would.lines.length)} of the last {count(lines.length)} lines do.
            </span>
            {would.isDoubtful ? (
              <span
                data-name="could-be-players"
                className="mt-1 flex items-start gap-1.5 tone-warning tone-word"
              >
                <TriangleAlertIcon aria-hidden className="mt-0.5 size-4 shrink-0 text-warning" />A
                player could write this line.
              </span>
            ) : null}
          </>
        )}
      </p>
      <Button
        data-name="keep"
        disabled={!fits}
        onClick={() => {
          if (rule !== null) {
            act({ type: "chat", step: { do: "keep-rule", server: bot.server, one: rule } });
            note(
              `Lines that begin with ${asStart(rule.pattern)} are in “${one.name}” now, the old ones too.`,
            );
            onDone();
          }
        }}
      >
        Add to {one.name}
      </Button>
    </div>
  );
}
