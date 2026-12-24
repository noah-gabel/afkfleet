// The fields a setting is filled in with. What's typed is a draft until Enter or until the field is
// left: a payout must never go to "Afk" while somebody still types "AfkMain". What isn't valid says why
// at once, and leaving it brings the last valid value back.
import { MinusIcon, PlusIcon } from "lucide-react";
import { type KeyboardEvent, type ReactNode, useId, useState } from "react";
import { amount, parseAmount, UNITS, type Unit, unitOf } from "../../shared/format";
import { Button, cx, Segmented } from "../../shared/ui";
import { useWorld } from "../../shared/world/world";

/** How every field looks that somebody types into. */
export const INPUT =
  "h-8 min-w-0 rounded-lg border border-input bg-field px-2.5 text-sm placeholder:text-muted-foreground aria-invalid:border-destructive";

/** Enter hands on what was typed, as leaving the field does. */
function onEnter(commit: () => void) {
  return (event: KeyboardEvent) => {
    if (event.key === "Enter") {
      commit();
    }
  };
}

/** A label over a control, with a remark or what's wrong under it. */
export function Field({
  name,
  label,
  hideLabel = false,
  hint,
  problem = null,
  children,
}: {
  /** What this field is called (`data-name`). */
  name: string;
  label: string;
  hideLabel?: boolean;
  hint?: ReactNode;
  problem?: string | null;
  /** Gets the IDs its control needs. */
  children: (ids: { id: string; describedBy: string; invalid: boolean }) => ReactNode;
}) {
  const id = useId();
  return (
    <div data-name={name} className="flex min-w-0 flex-col gap-1">
      <label htmlFor={id} className={hideLabel ? "sr-only" : "text-note font-semibold"}>
        {label}
      </label>
      {children({ id, describedBy: `${id}-hint`, invalid: problem !== null })}
      <p
        id={`${id}-hint`}
        aria-live="polite"
        className={cx(
          "text-note empty:hidden",
          problem === null ? "text-muted-foreground" : "tone-destructive tone-word",
        )}
      >
        {problem ?? hint}
      </p>
    </div>
  );
}

/** A whole number with its unit, and a step down and up. */
export function NumberField({
  label,
  hideLabel = false,
  unit,
  units,
  value,
  min,
  max,
  step = 1,
  tooLow,
  hint,
  onChange,
}: {
  label: string;
  hideLabel?: boolean;
  unit: string;
  /** A control to choose the unit with, in its place. */
  units?: ReactNode;
  value: number;
  min: number;
  max: number;
  step?: number;
  /** What's said when somebody goes under `min`. */
  tooLow?: string;
  hint?: ReactNode;
  onChange: (value: number) => void;
}) {
  const [draft, setDraft] = useState<string | null>(null);
  const [low, setLow] = useState(false);
  const tried = draft === null ? value : Number(draft.replace(",", "."));
  const problem =
    draft === "" || Number.isNaN(tried)
      ? "A number, please."
      : low || tried < min
        ? (tooLow ?? `At least ${min} ${unit}.`)
        : tried > max
          ? `At most ${max} ${unit}.`
          : !Number.isInteger(tried)
            ? "A whole number, please."
            : null;
  const commit = () => {
    if (draft !== null && problem === null) {
      onChange(tried);
    }
    if (problem === null) {
      setDraft(null);
    }
  };
  const go = (next: number) => {
    setDraft(null);
    setLow(next < min);
    if (next >= min && next <= max) {
      onChange(next);
    }
  };
  // From 7 a step of 5 leads to 5 or 10, as somebody who counts in fives expects.
  const down = () => go(value <= step && step > 1 ? value - 1 : Math.ceil(value / step - 1) * step);
  const up = () => go(value < step ? value + 1 : Math.floor(value / step + 1) * step);
  return (
    <Field
      name={units === undefined ? "number-field" : "interval-field"}
      label={label}
      hideLabel={hideLabel}
      hint={hint}
      problem={problem}
    >
      {({ id, describedBy, invalid }) => (
        <span className="flex flex-wrap items-center gap-1.5">
          <Button variant="outline" size="icon" aria-label={`Less, ${label}`} onClick={down}>
            <MinusIcon aria-hidden />
          </Button>
          <input
            id={id}
            type="text"
            inputMode="numeric"
            aria-describedby={describedBy}
            aria-invalid={invalid}
            value={draft ?? String(value)}
            onFocus={(event) => event.target.select()}
            onKeyDown={onEnter(commit)}
            onBlur={() => {
              commit();
              setDraft(null);
              setLow(false);
            }}
            onChange={(event) => {
              setDraft(event.target.value.trim());
              setLow(false);
            }}
            className={cx(INPUT, "w-16 text-center font-mono")}
          />
          <Button variant="outline" size="icon" aria-label={`More, ${label}`} onClick={up}>
            <PlusIcon aria-hidden />
          </Button>
          {units ?? <span className="text-muted-foreground">{unit}</span>}
        </span>
      )}
    </Field>
  );
}

const MOST: Record<Unit, number> = { minutes: 720, hours: 72, days: 30 };

/** How often something comes round: a whole number of minutes, hours or days. */
export function IntervalField({
  label,
  hideLabel = false,
  minutes,
  tooLow,
  hint,
  onChange,
}: {
  label: string;
  hideLabel?: boolean;
  minutes: number;
  /** What's said when somebody goes under one minute. */
  tooLow?: string;
  hint?: ReactNode;
  onChange: (minutes: number) => void;
}) {
  // What was chosen here stays while the field is open: 60 minutes don't turn into an hour under it.
  const [chosen, setChosen] = useState(() => unitOf(minutes));
  const unit = Number.isInteger(minutes / UNITS[chosen]) ? chosen : unitOf(minutes);
  const many = minutes / UNITS[unit];
  return (
    <NumberField
      label={label}
      hideLabel={hideLabel}
      unit={many === 1 ? unit.slice(0, -1) : unit}
      units={
        <Segmented
          label={`${label}: minutes, hours or days`}
          values={[
            { value: "minutes", label: "minutes" },
            { value: "hours", label: "hours" },
            { value: "days", label: "days" },
          ]}
          value={unit}
          onChange={(next) => {
            setChosen(next);
            onChange(Math.min(many, MOST[next]) * UNITS[next]);
          }}
        />
      }
      value={many}
      min={1}
      max={MOST[unit]}
      step={unit === "minutes" ? 5 : 1}
      {...(tooLow === undefined || unit !== "minutes" ? {} : { tooLow })}
      hint={hint}
      onChange={(next) => onChange(next * UNITS[unit])}
    />
  );
}

/** An amount of money, written as the server does: `10M`, `500K`. */
export function AmountField({
  label,
  hideLabel = false,
  value,
  hint,
  onChange,
}: {
  label: string;
  hideLabel?: boolean;
  value: number;
  hint?: ReactNode;
  onChange: (value: number) => void;
}) {
  const [draft, setDraft] = useState<string | null>(null);
  const tried = draft === null ? value : (parseAmount(draft) ?? 0);
  const wrong = tried <= 0;
  const commit = () => {
    if (draft !== null && !wrong) {
      onChange(tried);
      setDraft(null);
    }
  };
  return (
    <Field
      label={label}
      hideLabel={hideLabel}
      hint={hint}
      name="amount-field"
      problem={wrong ? "An amount like 10M, 500K or 900." : null}
    >
      {({ id, describedBy, invalid }) => (
        <input
          id={id}
          type="text"
          aria-describedby={describedBy}
          aria-invalid={invalid}
          value={draft ?? amount(value)}
          onFocus={(event) => event.target.select()}
          onKeyDown={onEnter(commit)}
          onBlur={() => {
            commit();
            setDraft(null);
          }}
          onChange={(event) => setDraft(event.target.value)}
          className={cx(INPUT, "w-28 font-mono")}
        />
      )}
    </Field>
  );
}

const PLAYER = /^\w{3,16}$/;

/** A player's name, with who was paid before one click away. */
export function PlayerField({
  label,
  hideLabel = false,
  value,
  hint,
  live = false,
  onChange,
}: {
  label: string;
  hideLabel?: boolean;
  value: string;
  hint?: ReactNode;
  /** Hands on each name as it's typed, and "" for what's none: a button beside it says who gets it. */
  live?: boolean;
  onChange: (value: string) => void;
}) {
  const { world } = useWorld();
  const [draft, setDraft] = useState<string | null>(null);
  const shown = draft ?? value;
  const wrong = shown !== "" && !PLAYER.test(shown);
  const commit = () => {
    if (draft !== null && !wrong) {
      onChange(draft);
      setDraft(null);
    }
  };
  // A new friend has never paid anybody.
  const before = world.persona === "new" ? [] : ["AfkMain"];
  return (
    <Field
      label={label}
      hideLabel={hideLabel}
      hint={hint}
      name="player-field"
      problem={wrong ? "A name has 3 to 16 letters, digits or _." : null}
    >
      {({ id, describedBy, invalid }) => (
        <span className="flex flex-wrap items-center gap-1.5">
          <input
            id={id}
            type="text"
            placeholder="A player's name"
            spellCheck={false}
            autoComplete="off"
            maxLength={16}
            aria-describedby={describedBy}
            aria-invalid={invalid}
            value={shown}
            onKeyDown={onEnter(commit)}
            onBlur={() => {
              commit();
              setDraft(null);
            }}
            onChange={(event) => {
              const typed = event.target.value.trim();
              setDraft(typed);
              if (live) {
                onChange(PLAYER.test(typed) ? typed : "");
              }
            }}
            className={cx(INPUT, "w-40 font-mono")}
          />
          {before
            .filter((name) => name !== shown)
            .map((name) => (
              <Button
                key={name}
                variant="outline"
                size="sm"
                aria-label={`${name}, paid before`}
                onClick={() => onChange(name)}
                className="font-mono"
              >
                {name}
              </Button>
            ))}
        </span>
      )}
    </Field>
  );
}
