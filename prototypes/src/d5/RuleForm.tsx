// One rule as text, in its place in the list: in option A every kind of rule, in option D those for lines that
// stand out. It says what's wrong with a pattern while it's typed, and can't be kept until nothing is.
import { PlusIcon } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { Field, INPUT } from "../d3/shared/fields";
import { useComing } from "../shared/motion/useComing";
import { Button, cx, Segmented } from "../shared/ui";
import {
  type ChatClass,
  type ChatRule,
  fits,
  HOW_OF,
  type How,
  type Read,
  type RuleSet,
  shownText,
  wrongInPattern,
} from "../shared/world/chatRules";
import type { Bot, ServerId } from "../shared/world/types";
import { useWorld } from "../shared/world/world";
import { KeepOrNot, lastOf, newClass, type Sample } from "./ClassForm";
import { ClassSheet } from "./ClassSheet";
import { wrongIn } from "./draft";
import { PatternField } from "./PatternField";
import { ForWhom } from "./Would";

const KINDS: readonly { value: How; label: string; about: string }[] = [
  {
    value: "start",
    label: "Put away",
    about: "Adverts and announcements. How they begin is enough, and they're always quiet.",
  },
  {
    value: "whole",
    label: "Stand out",
    about: "Payments, sales and the server's replies to the bot. How they begin isn't enough here.",
  },
  {
    value: "form",
    label: "Are a player's",
    about:
      "Where the player's name stands. Such lines never look like any other, whatever they say.",
  },
];

export function RuleForm({
  start,
  isNew,
  set,
  reads,
  server,
  bot,
  kinds = ["start", "whole", "form"],
  onKeep,
  onNot,
}: {
  start: ChatRule;
  isNew: boolean;
  set: RuleSet;
  /** The lines shown: one of them can be taken, and a new class shows its look on one. */
  reads: readonly Read[];
  server: ServerId;
  bot: Bot;
  /** Which kinds of rule can be made here. */
  kinds?: readonly How[];
  onKeep: (rule: ChatRule) => void;
  onNot: () => void;
}) {
  const { world, act } = useWorld();
  const [rule, setRule] = useState(start);
  const [making, setMaking] = useState<ChatClass | null>(null);
  const coming = useComing<HTMLDivElement>();
  const first = useRef<HTMLInputElement>(null);
  useEffect(() => first.current?.focus(), []);
  const { how, pattern, gives } = rule;
  const classes = set.classes.filter(({ meaning }) => HOW_OF[meaning] === how);
  const problem = wrongIn(set, rule, reads, bot.name);
  const change = (more: Partial<ChatRule>) => setRule({ ...rule, ...more });
  const isPlayers = how === "form";
  const kind = KINDS.find(({ value }) => value === how);
  const sample: Sample = {
    kind: "system",
    text: shownText(pattern),
    sender: null,
    writer: isPlayers ? "form" : "nobody",
  };
  return (
    <div
      ref={coming}
      data-name="rule-form"
      className="relative flex flex-col gap-3 surface-quiet p-3"
    >
      <div className="flex flex-col gap-1">
        {kinds.length === 1 ? null : (
          <>
            <span className="text-note font-semibold">These lines…</span>
            <Segmented
              label="These lines"
              values={KINDS.filter(({ value }) => kinds.includes(value))}
              value={how}
              onChange={(value) => change({ how: value, gives: "" })}
            />
          </>
        )}
        <p data-name="kind-about" className="text-note text-muted-foreground">
          {kind?.about}
        </p>
      </div>
      <PatternField
        key={how}
        first={first}
        how={how}
        pattern={pattern}
        problem={problem}
        reads={reads}
        bot={bot.name}
        onChange={(value) => change({ pattern: value })}
      />
      <div className="flex flex-wrap items-end gap-2">
        <Field name="rule-class-field" label="Their class">
          {({ id, describedBy }) => (
            <select
              id={id}
              data-name="rule-class"
              aria-describedby={describedBy}
              value={gives}
              onChange={(event) => change({ gives: event.target.value })}
              className={cx(
                INPUT,
                "min-w-48 px-2 [&_option]:bg-popover [&_option]:text-popover-foreground",
              )}
            >
              <option value="" disabled={!isPlayers}>
                {isPlayers ? "None: a player's line without a mark" : "Choose one"}
              </option>
              {classes.map((one) => (
                <option key={one.id} value={one.id}>
                  {one.name}
                </option>
              ))}
            </select>
          )}
        </Field>
        {how === "whole" ? null : (
          <Button
            data-name="rule-new-class"
            variant="outline"
            onClick={() =>
              setMaking(newClass(`class-${world.nextId}`, isPlayers ? "talk" : "noise"))
            }
          >
            <PlusIcon aria-hidden />
            New class
          </Button>
        )}
      </div>
      <div className="flex flex-wrap items-center gap-2">
        <KeepOrNot
          keep={isNew ? "Add the rule" : "Save"}
          disabled={problem !== null || !(isPlayers || classes.some(({ id }) => id === gives))}
          onKeep={() => onKeep(rule)}
          onNot={onNot}
        />
        <ForWhom server={server} />
      </div>
      {making === null ? null : (
        <ClassSheet
          start={making}
          set={set}
          sample={
            (wrongInPattern(how, pattern) === null
              ? reads.findLast(
                  (one) =>
                    one.rule?.id === rule.id ||
                    (how !== "form" && one.writer === "nobody" && fits(how, pattern, one.text)),
                )
              : undefined) ?? (pattern.trim() === "" ? lastOf([], making) : sample)
          }
          server={server}
          bot={bot.name}
          onClose={() => setMaking(null)}
          onKeep={(one) => {
            act({ type: "chat", step: { do: "keep-class", server, one } });
            change({ gives: one.id });
            setMaking(null);
          }}
        />
      )}
    </div>
  );
}
