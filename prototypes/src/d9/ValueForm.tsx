// The one value an admin types beside a shipped one, or takes from what a bot saw: a correction of what bots
// read, or another command to suggest. What saving means stands over the button.
import { type ReactNode, useEffect, useRef, useState } from "react";
import { Field, INPUT } from "../d3/shared/fields";
import { arrive } from "../shared/motion/acts";
import { useComing } from "../shared/motion/useComing";
import { Button, cx } from "../shared/ui";
import { BLANKS, type DetailKey, detailOf, tidied, wrongIn } from "../shared/world/presets";
import { Value } from "./Value";

export function ValueForm({
  name,
  of,
  start,
  taken = null,
  label,
  refuses,
  means,
  yes,
  onSave,
  onCancel,
}: {
  /** What its parts are called (`data-name`): `correct` gives `correct-form` and `correct-save`. */
  name: string;
  of: DetailKey;
  /** What the field starts with. */
  start: string;
  /** What a bot saw, once that was taken into the field. */
  taken?: string | null;
  label: string;
  /** What's wrong with `text` beside its form; `""` where it only can't be saved, null if it can. */
  refuses: (text: string) => string | null;
  means: ReactNode;
  yes: string;
  onSave: (text: string) => void;
  onCancel: () => void;
}) {
  const [text, setText] = useState(taken ?? start);
  const coming = useComing<HTMLFormElement>();
  const box = useRef<HTMLDivElement>(null);
  useEffect(() => {
    const input = box.current?.querySelector<HTMLElement>("input, textarea");
    if (input != null) {
      input.focus({ preventScroll: true });
      input.scrollIntoView({ block: "nearest" });
      if (taken !== null) {
        arrive(input, { what: "word" });
      }
    }
  }, [taken]);
  const typed = tidied(of, text);
  const wrong = wrongIn(of, typed) ?? refuses(typed);
  const save = () => {
    if (wrong === null) {
      onSave(typed);
    }
  };
  const { kind, example, hint } = detailOf(of);
  return (
    <form
      ref={coming}
      data-name={`${name}-form`}
      className="relative flex w-full flex-col gap-2 surface-quiet p-3"
      onSubmit={(event) => {
        event.preventDefault();
        save();
      }}
      onKeyDown={(event) => {
        if (event.key === "Escape") {
          event.preventDefault();
          onCancel();
        }
      }}
    >
      <div ref={box}>
        <Field
          name={`${name}-field`}
          label={label}
          problem={wrong === "" ? null : wrong}
          hint={
            BLANKS[of] === undefined ? null : (
              <>
                It reads: <Value of={of} value={typed} />
                {kind === "patterns" ? hint : null}
              </>
            )
          }
        >
          {({ id, describedBy, invalid }) =>
            kind === "patterns" ? (
              <textarea
                id={id}
                aria-describedby={describedBy}
                aria-invalid={invalid}
                rows={3}
                spellCheck={false}
                placeholder={example}
                value={text}
                onChange={(event) => setText(event.target.value)}
                className={cx(INPUT, "h-auto w-full py-1.5 leading-5")}
              />
            ) : (
              <input
                id={id}
                aria-describedby={describedBy}
                aria-invalid={invalid}
                type="text"
                spellCheck={false}
                autoComplete="off"
                placeholder={example}
                value={text}
                onChange={(event) => setText(event.target.value)}
                className={cx(INPUT, "w-full", kind === "command" && "font-mono")}
              />
            )
          }
        </Field>
      </div>
      <p data-name={`${name}-means`}>{means}</p>
      <div className="flex flex-wrap gap-2">
        <Button data-name={`${name}-save`} size="sm" disabled={wrong !== null} onClick={save}>
          {yes}
        </Button>
        <Button data-name={`${name}-cancel`} variant="outline" size="sm" onClick={onCancel}>
          Cancel
        </Button>
      </div>
    </form>
  );
}
