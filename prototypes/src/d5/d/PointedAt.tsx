// Option D, "Lines like this…": what an admin says of a line by pointing at it. There are two answers, that
// such lines are in the way, or that they're a player's, and nothing else can be made here. A line something is
// known of already is only explained.
import { type KeyboardEvent, useMemo, useState } from "react";
import { Field, INPUT } from "../../d3/shared/fields";
import { moveByArrows } from "../../d9/useArrows";
import { useChatSwitches } from "../../frame/chat";
import { useAppWindow } from "../../frame/window";
import { Sheet } from "../../shared/Sheet";
import { Button, cx } from "../../shared/ui";
import {
  type ChatClass,
  type ChatRule,
  classOf,
  guessedForm,
  inWords,
  likeBefore,
  NAME_MOST,
  playersIn,
  type Read,
  type RuleSet,
  startOf,
  wrongInName,
} from "../../shared/world/chatRules";
import { serverOf } from "../../shared/world/jobs";
import { setOf } from "../../shared/world/room";
import type { Bot } from "../../shared/world/types";
import { useWorld } from "../../shared/world/world";
import { missingIn, newClass, tidied } from "../ClassForm";
import { whoWrote, withDraft, wouldCatch, wrongIn } from "../draft";
import { OneLine } from "../Line";
import { lookOf } from "../looks";
import { useRawLines } from "../reads";
import { WhereName } from "../WhereName";
import { ForWhom, Problem, WouldCatch } from "../Would";

type Answer = "in-my-way" | "a-players";
const ANSWERS: readonly { value: Answer; label: string }[] = [
  { value: "in-my-way", label: "are in my way" },
  { value: "a-players", label: "are a player's" },
];

/** What lines that begin with `start` are called until somebody says it better: the word in their tag. */
function nameFrom(start: string, set: RuleSet, id: string): string {
  const name = inWords(start)
    .replace(/[[\]{}<>()]/g, " ")
    .replace(/\s+/g, " ")
    .trim()
    .slice(0, NAME_MOST)
    .trim();
  return wrongInName({ ...newClass(id, "noise"), name }, set.classes) === null ? name : "";
}

export function PointedAt({
  bot,
  read,
  reads,
  onRules,
  onClose,
}: {
  bot: Bot;
  /** The line that was pressed, as it was then. */
  read: Read;
  reads: readonly Read[];
  onRules: () => void;
  onClose: () => void;
}) {
  const { world, act } = useWorld();
  const { note } = useAppWindow();
  const allowed = useChatSwitches();
  const set = setOf(world, bot.server);
  const { name, edition, server } = bot;
  // The lines as they were when the sheet opened: the list of what's caught stands still.
  const raw = useRawLines(bot);
  const [lines] = useState(raw);
  const [then] = useState(reads);
  const [names] = useState(() => playersIn(reads, name));
  const [ids] = useState({ rule: `rule-${world.nextId}`, class: `class-${world.nextId}` });
  const [answer, setAnswer] = useState<Answer | null>(null);
  const [form, setForm] = useState(() => guessedForm(read.text, names) ?? "");
  const [before] = useState(() => likeBefore(set, reads, read.text));
  const start = startOf(read.text);
  const [made, setMade] = useState<ChatClass>(() => ({
    ...newClass(ids.class, "noise"),
    name: nameFrom(start, set, ids.class),
  }));
  const isAway = answer === "in-my-way";
  const brings = isAway && before === null ? made : null;
  const rule = useMemo<ChatRule>(
    () =>
      isAway
        ? { id: ids.rule, how: "start", pattern: start, gives: before?.gives ?? made.id }
        : { id: ids.rule, how: "form", pattern: form, gives: "" },
    [isAway, ids, start, before, made.id, form],
  );
  const drafted = useMemo(
    () =>
      rule.pattern === ""
        ? null
        : wouldCatch(lines, then, withDraft(set, rule, brings), rule, { name, edition }),
    [rule, brings, set, lines, then, name, edition],
  );

  if (read.writer !== "nobody" || read.rule !== null) {
    return (
      <Sheet name="pointed-at" title="What this line is" wide onClose={onClose}>
        <OneLine read={read} look={lookOf(read, allowed)} bot={name} />
        <p data-name="told-already">{whoWrote(read) ?? knownOf(read)}</p>
        {read.rule === null ? null : (
          <p>
            <Button data-name="open-chat-rules" variant="outline" size="sm" onClick={onRules}>
              Chat rules of {serverOf(server).name}
            </Button>
          </p>
        )}
      </Sheet>
    );
  }

  const problem =
    rule.pattern === ""
      ? ""
      : wrongIn(set, rule, then, name, "So lines that begin so can't be put away.");
  const missing = brings === null ? null : missingIn(brings, set.classes);
  const canKeep = answer !== null && problem === null && missing === null;
  const keep = () => {
    const one = brings === null ? null : tidied(brings);
    act({
      type: "chat",
      step: { do: "keep-rule", server, one: rule, ...(one === null ? {} : { brings: one }) },
    });
    onClose();
    note(
      isAway
        ? `Put away: they're one quiet line, “${one?.name ?? classOf(set, rule.gives)?.name ?? ""}”.`
        : "Such lines are told as a player's now, the old ones too.",
      "stream",
    );
  };
  return (
    <Sheet
      name="pointed-at"
      title="Lines like this…"
      wide
      onClose={onClose}
      footer={
        <>
          <Button data-name="keep" disabled={!canKeep} onClick={keep}>
            Save
          </Button>
          <Button data-name="cancel" variant="outline" onClick={onClose}>
            Cancel
          </Button>
          <ForWhom server={server} />
        </>
      }
    >
      <OneLine read={read} look={lookOf(read, allowed)} bot={name} />
      <fieldset
        data-name="pointed-answers"
        aria-label="Lines like this"
        onKeyDown={(event: KeyboardEvent<HTMLFieldSetElement>) => moveByArrows(event)}
        className="flex gap-1.5"
      >
        {ANSWERS.map(({ value, label }, nth) => (
          <button
            key={value}
            type="button"
            data-name={value}
            aria-pressed={answer === value}
            tabIndex={answer === value || (answer === null && nth === 0) ? 0 : -1}
            onClick={() => setAnswer(value)}
            className="inline-flex h-8 items-center surface-choice px-3 font-semibold control-size"
          >
            {label}
          </button>
        ))}
      </fieldset>
      {answer === null ? null : (
        <>
          {isAway ? (
            <InTheWay
              start={start}
              before={before}
              name={made.name}
              problem={missing}
              onName={(value) => setMade({ ...made, name: value })}
            />
          ) : (
            <WhereName text={read.text} pattern={form} onChoose={setForm} />
          )}
          <Problem>{problem}</Problem>
          {drafted === null ? null : (
            <WouldCatch
              would={drafted}
              how={rule.how}
              of={then}
              bot={name}
              isWrong={problem !== null}
            />
          )}
        </>
      )}
    </Sheet>
  );
}

const knownOf = ({ gives, rule }: Read): string =>
  gives === null || rule === null
    ? ""
    : rule.how === "whole"
      ? `It's “${gives.name}”: the whole line fits “${inWords(rule.pattern)}”. The server didn't say who wrote it. Lines that stand out come with the server's preset.`
      : `It's “${gives.name}”: it begins with “${inWords(rule.pattern)}”.${
          rule.stays === true ? " It's never folded." : ""
        }`;

/** What happens with them, and what they're called: that's what their one line says. */
function InTheWay({
  start,
  before,
  name,
  problem,
  onName,
}: {
  start: string;
  /** The rule such lines fitted until the server changed how they begin: they go where they were. */
  before: ChatRule | null;
  name: string;
  problem: string | null;
  onName: (name: string) => void;
}) {
  return (
    <>
      <p>
        Lines that begin with{" "}
        <code className="font-mono font-semibold whitespace-pre-wrap">{inWords(start)}</code> become
        one quiet line, which opens on a press. Nothing is deleted.
      </p>
      {before !== null ? (
        <p data-name="like-before" className="text-muted-foreground">
          Like {inWords(before.pattern)} before.
        </p>
      ) : (
        <Field name="kind-name" label="Called" problem={problem === "" ? null : problem}>
          {({ id, describedBy, invalid }) => (
            <input
              id={id}
              data-name="class-name"
              type="text"
              autoComplete="off"
              maxLength={NAME_MOST + 8}
              placeholder="What such lines are"
              aria-describedby={describedBy}
              aria-invalid={invalid}
              value={name}
              onChange={(event) => onName(event.target.value)}
              className={cx(INPUT, "w-56")}
            />
          )}
        </Field>
      )}
    </>
  );
}
