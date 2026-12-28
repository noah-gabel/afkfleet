// Option A: one rule as text, in its place in the list. It says what's wrong with a pattern while it's typed,
// and can't be kept until nothing is.
import { PlusIcon } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { Field, INPUT, NumberField } from "../../d3/shared/fields";
import { useComing } from "../../shared/motion/useComing";
import { Button, cx, Segmented, Switch } from "../../shared/ui";
import {
  type ChatClass,
  type ChatRule,
  fits,
  mayHave,
  type Origin,
  PATTERN_MOST,
  type Read,
  type RuleSet,
  wrongInPattern,
} from "../../shared/world/chatRules";
import { ANSWERS_FOR } from "../../shared/world/hugoRules";
import type { Bot, ServerId } from "../../shared/world/types";
import { useWorld } from "../../shared/world/world";
import { KeepOrNot, newClass, ORIGIN_NAMES } from "../ClassForm";
import { ClassSheet } from "./ClassSheet";

const EXAMPLES: Readonly<Record<Origin, string>> = {
  server: "[Shop] {any}",
  player: "[Clan] {sender} : ",
  bot: "/sell",
};

export function RuleForm({
  start,
  isNew,
  set,
  reads,
  server,
  bot,
  onKeep,
  onNot,
}: {
  start: ChatRule;
  isNew: boolean;
  set: RuleSet;
  /** The chat so far: a new class shows its look on a line this rule is about. */
  reads: readonly Read[];
  server: ServerId;
  bot: Bot;
  onKeep: (rule: ChatRule) => void;
  onNot: () => void;
}) {
  const { world, act } = useWorld();
  const [rule, setRule] = useState(start);
  const [making, setMaking] = useState<ChatClass | null>(null);
  const coming = useComing<HTMLDivElement>();
  const first = useRef<HTMLInputElement>(null);
  useEffect(() => first.current?.focus(), []);
  const { pattern, origin, gives, within } = rule;
  const classes = set.classes.filter((one) => mayHave(origin, one.origin));
  const wrong = wrongInPattern(pattern, origin);
  const isAgain = set.rules.some(
    (one) =>
      one.id !== rule.id &&
      one.pattern === pattern &&
      one.origin === origin &&
      one.within === within,
  );
  const problem = isAgain ? "There's a rule for this start already." : wrong === "" ? null : wrong;
  const change = (more: Partial<ChatRule>) => setRule({ ...rule, ...more });
  return (
    <div
      ref={coming}
      data-name="rule-form"
      className="relative flex flex-col gap-3 surface-quiet p-3"
    >
      <div className="flex flex-col gap-1">
        <span className="text-note font-semibold">Who writes these lines</span>
        <Segmented
          label="Who writes these lines"
          values={(["server", "player", "bot"] as const).map((value) => ({
            value,
            label: ORIGIN_NAMES[value],
          }))}
          value={origin}
          onChange={(value) =>
            change({
              origin: value,
              gives: set.classes.some((one) => one.id === gives && mayHave(value, one.origin))
                ? gives
                : "",
              within: value === "server" ? within : null,
            })
          }
        />
      </div>
      <Field
        name="rule-pattern-field"
        label="How the line begins"
        problem={problem}
        hint={
          origin === "player"
            ? "{sender} is where the player's name stands, {any} is whatever changes."
            : "{any} is whatever changes. A line has to begin like this, from its first letter on."
        }
      >
        {({ id, describedBy, invalid }) => (
          <input
            ref={first}
            id={id}
            data-name="rule-text"
            type="text"
            spellCheck={false}
            autoComplete="off"
            maxLength={PATTERN_MOST + 8}
            placeholder={EXAMPLES[origin]}
            aria-describedby={describedBy}
            aria-invalid={invalid}
            value={pattern}
            onChange={(event) => change({ pattern: event.target.value })}
            className={cx(INPUT, "w-full font-mono")}
          />
        )}
      </Field>
      <div className="flex flex-wrap items-end gap-2">
        <Field name="rule-class-field" label="Its class">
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
              <option value="" disabled>
                Choose one
              </option>
              {classes.map((one) => (
                <option key={one.id} value={one.id}>
                  {one.name}
                </option>
              ))}
            </select>
          )}
        </Field>
        <Button
          data-name="rule-new-class"
          variant="outline"
          onClick={() => setMaking(newClass(`class-${world.nextId}`, origin))}
        >
          <PlusIcon aria-hidden />
          New class
        </Button>
      </div>
      {origin === "server" ? (
        <div data-name="rule-within" className="flex flex-wrap items-center gap-x-3 gap-y-1.5">
          <span className="flex items-center gap-2">
            <Switch
              label="Only soon after a line of the bot's own"
              on={within !== null}
              onChange={(on) => change({ within: on ? ANSWERS_FOR : null })}
            />
            Only soon after a line of the bot's own
          </span>
          {within === null ? null : (
            <NumberField
              label="How soon"
              hideLabel
              unit="seconds"
              value={within}
              min={1}
              max={60}
              onChange={(value) => change({ within: value })}
            />
          )}
        </div>
      ) : null}
      <div className="flex gap-2">
        <KeepOrNot
          keep={isNew ? "Add the rule" : "Save"}
          disabled={wrong !== null || isAgain || !classes.some(({ id }) => id === gives)}
          onKeep={() => onKeep(rule)}
          onNot={onNot}
        />
      </div>
      {making === null ? null : (
        <ClassSheet
          start={making}
          set={set}
          sample={
            reads.findLast((one) => wrong === null && fits(pattern, one.text) !== null) ?? {
              kind: "system",
              text: pattern.trim() === "" ? EXAMPLES[origin] : pattern,
              sender: null,
              origin,
            }
          }
          bot={bot.name}
          fixedOrigin="As the rule says."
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
