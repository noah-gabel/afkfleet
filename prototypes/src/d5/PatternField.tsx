// A rule as text, for whoever wants it. What changes in such lines is put in with a button, where the cursor
// is, so nobody types a brace; and a line picked from the chat comes with its parts proposed (as in D9-5).
import { type RefObject, useMemo, useRef, useState } from "react";
import { Field, INPUT } from "../d3/shared/fields";
import { Button, cx } from "../shared/ui";
import {
  BLANKS_OF,
  guessedForm,
  type How,
  PATTERN_MOST,
  playersIn,
  type Read,
  startOf,
  wholeOf,
} from "../shared/world/chatRules";

const LABELS: Readonly<Record<How, string>> = {
  start: "How these lines begin",
  whole: "The whole line",
  form: "How a player's line begins",
};
const HINTS: Readonly<Record<How, string>> = {
  start: "From the first letter on. The buttons put in what changes.",
  whole: "Every letter of it counts. The buttons put in what changes.",
  form: "Up to where the player's own words begin. The buttons put in what changes.",
};
const EXAMPLES: Readonly<Record<How, string>> = {
  start: "[Vote] {any}",
  whole: "[Bank] {player} paid you {amount}",
  form: "[{any}] {sender} : ",
};

/** How many of the chat's last different lines can be picked. */
const TO_PICK = 40;

export function PatternField({
  how,
  pattern,
  problem,
  reads,
  bot,
  first,
  onChange,
}: {
  how: How;
  pattern: string;
  problem: string | null;
  /** The lines shown: one can be picked where nobody is named for it. */
  reads: readonly Read[];
  bot: string;
  /** Gets the field, for the focus. */
  first?: RefObject<HTMLInputElement | null>;
  onChange: (pattern: string) => void;
}) {
  const own = useRef<HTMLInputElement>(null);
  const field = first ?? own;
  /** The line that was taken last: with the keys, the list goes on from it. */
  const [taken, setTaken] = useState("");
  const names = useMemo(() => playersIn(reads, bot), [reads, bot]);
  const toPick = useMemo(
    () =>
      [
        ...new Set(
          reads.flatMap(({ writer, text }) => (writer === "nobody" ? [text.trim()] : [])).reverse(),
        ),
      ].slice(0, TO_PICK),
    [reads],
  );
  /** Puts `{blank}` where the cursor is, and the cursor behind it. */
  const putIn = (blank: string) => {
    const input = field.current;
    const [from, to] = [
      input?.selectionStart ?? pattern.length,
      input?.selectionEnd ?? pattern.length,
    ];
    onChange(`${pattern.slice(0, from)}{${blank}}${pattern.slice(to)}`);
    requestAnimationFrame(() => {
      input?.focus();
      input?.setSelectionRange(from + blank.length + 2, from + blank.length + 2);
    });
  };
  return (
    <div className="flex flex-col gap-2">
      <Field
        name="rule-pattern-field"
        label={LABELS[how]}
        hint={HINTS[how]}
        problem={problem === "" ? null : problem}
      >
        {({ id, describedBy, invalid }) => (
          <input
            ref={field}
            id={id}
            data-name="rule-text"
            type="text"
            spellCheck={false}
            autoComplete="off"
            maxLength={PATTERN_MOST[how] + 8}
            placeholder={EXAMPLES[how]}
            aria-describedby={describedBy}
            aria-invalid={invalid}
            value={pattern}
            onChange={(event) => onChange(event.target.value)}
            className={cx(INPUT, "w-full font-mono")}
          />
        )}
      </Field>
      <div className="flex flex-wrap items-center gap-1.5">
        {BLANKS_OF[how].map(({ id, label }) => (
          <Button
            key={id}
            data-name={`put-${id}`}
            variant="outline"
            size="sm"
            onClick={() => putIn(id)}
          >
            {label}
          </Button>
        ))}
        <select
          data-name="rule-from-line"
          aria-label="Take a line from the chat"
          value={toPick.includes(taken) ? taken : ""}
          onChange={({ target: { value } }) => {
            setTaken(value);
            onChange(
              how === "whole"
                ? wholeOf(value, names)
                : how === "start"
                  ? startOf(value)
                  : (guessedForm(value, names) ?? value),
            );
          }}
          className={cx(
            INPUT,
            "h-7 w-0 min-w-44 flex-1 px-2 text-note [&_option]:bg-popover [&_option]:text-popover-foreground",
          )}
        >
          <option value="" disabled>
            Take a line from the chat
          </option>
          {toPick.map((text) => (
            <option key={text} value={text}>
              {text}
            </option>
          ))}
        </select>
      </div>
    </div>
  );
}
