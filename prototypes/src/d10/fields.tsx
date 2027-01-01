// What the forms of the Workshop are made of, beside the fields a bot's person already knows.
import { ChevronRightIcon, GripVerticalIcon, type LucideIcon, PlusIcon, XIcon } from "lucide-react";
import { type KeyboardEvent, type ReactNode, useEffect, useRef, useState } from "react";
import { Field, INPUT } from "../d3/shared/fields";
import { Moves } from "../shared/motion/Moves";
import { Button, cx } from "../shared/ui";

/** A line of text, kept as it's typed. */
export function TextField({
  name = "text-field",
  label,
  hideLabel,
  value,
  most,
  placeholder,
  hint,
  problem,
  mono = false,
  isFirst = false,
  onChange,
}: {
  name?: string;
  label: string;
  hideLabel?: boolean;
  value: string;
  most: number;
  placeholder?: string;
  hint?: ReactNode;
  problem?: string | null;
  mono?: boolean;
  /** It's the first thing to do where it stands: it has the focus. */
  isFirst?: boolean;
  onChange: (value: string) => void;
}) {
  const field = useRef<HTMLInputElement>(null);
  const first = useRef(isFirst);
  useEffect(() => {
    if (first.current) {
      field.current?.focus({ preventScroll: true });
    }
  }, []);
  return (
    <Field
      name={name}
      label={label}
      {...(hideLabel === undefined ? {} : { hideLabel })}
      hint={hint}
      problem={problem ?? null}
    >
      {({ id, describedBy, invalid }) => (
        <input
          ref={field}
          id={id}
          type="text"
          spellCheck={false}
          autoComplete="off"
          maxLength={most}
          placeholder={placeholder}
          aria-describedby={describedBy}
          aria-invalid={invalid}
          value={value}
          onChange={(event) => onChange(event.target.value)}
          className={cx(INPUT, "w-full", mono && "font-mono")}
        />
      )}
    </Field>
  );
}

const KEY = /^[a-z][a-z0-9_]{0,31}$/;
/** What the script calls it. */
export function KeyField({
  value,
  taken,
  what,
  onChange,
}: {
  value: string;
  /** What the others of its kind are called. */
  taken: readonly string[];
  /** How the script names it: `chat.send("sell")`. */
  what: string;
  onChange: (value: string) => void;
}) {
  const [draft, setDraft] = useState<string | null>(null);
  const shown = draft ?? value;
  const problem = !KEY.test(shown)
    ? "Small letters, digits and _, a letter first."
    : taken.includes(shown)
      ? "Another one is called that already."
      : null;
  return (
    <TextField
      name="key-field"
      label="Its name in the script"
      mono
      most={32}
      value={shown}
      problem={problem}
      hint={<span className="font-mono">{what}</span>}
      onChange={(next) => {
        setDraft(next);
        if (KEY.test(next) && !taken.includes(next)) {
          onChange(next);
          setDraft(null);
        }
      }}
    />
  );
}

/** One setting of a form beside its name: `children` is what changes it. */
export function Line({
  label,
  about,
  children,
}: {
  label: string;
  about?: string | undefined;
  children: ReactNode;
}) {
  return (
    <div className="flex flex-wrap items-center gap-x-3 gap-y-1.5">
      <span className="flex min-w-0 flex-1 basis-44 flex-col">
        <span className="font-semibold">{label}</span>
        {about === undefined ? null : (
          <span className="text-note text-muted-foreground">{about}</span>
        )}
      </span>
      {children}
    </div>
  );
}

/** Words, one after the other, each to take away. */
export function WordsField({
  label,
  words,
  hint,
  onChange,
}: {
  label: string;
  words: readonly string[];
  hint?: string;
  onChange: (words: readonly string[]) => void;
}) {
  const [typed, setTyped] = useState("");
  const add = () => {
    const word = typed.trim();
    if (word !== "" && !words.includes(word)) {
      onChange([...words, word]);
    }
    setTyped("");
  };
  return (
    <Field name="words-field" label={label} hint={hint}>
      {({ id, describedBy }) => (
        <span className="flex flex-wrap items-center gap-1.5">
          {words.map((word) => (
            <button
              key={word}
              type="button"
              aria-label={`Take ${word} away`}
              onClick={() => onChange(words.filter((one) => one !== word))}
              className="inline-flex h-7 items-center gap-1 rounded-lg border control-plain px-2 font-mono text-xs"
            >
              {word}
              <XIcon aria-hidden className="size-3" />
            </button>
          ))}
          <input
            id={id}
            type="text"
            spellCheck={false}
            aria-describedby={describedBy}
            placeholder="Another word"
            value={typed}
            onChange={(event) => setTyped(event.target.value)}
            onBlur={add}
            onKeyDown={(event) => {
              if (event.key === "Enter") {
                event.preventDefault();
                add();
              }
            }}
            className={cx(INPUT, "w-32")}
          />
        </span>
      )}
    </Field>
  );
}

interface OrderedRow {
  key: string;
  Icon?: LucideIcon;
  title: string;
  /** What stands at its right, in a few words. */
  value?: string;
  /** Something is missing in it. */
  wants?: string | null;
}

/**
 * A list whose order means something: a row opens, its grip moves it, by the pointer or with the arrow
 * keys.
 */
export function Ordered({
  rows,
  onOpen,
  onOrder,
}: {
  rows: readonly OrderedRow[];
  onOpen: (key: string) => void;
  onOrder: (keys: readonly string[]) => void;
}) {
  const list = useRef<HTMLDivElement>(null);
  const [held, setHeld] = useState<string | null>(null);
  const keys = rows.map(({ key }) => key);
  const move = (key: string, to: number) => {
    const from = keys.indexOf(key);
    if (to < 0 || to >= keys.length || to === from) {
      return;
    }
    const next = keys.filter((one) => one !== key);
    next.splice(to, 0, key);
    onOrder(next);
  };
  const onKey = (event: KeyboardEvent, key: string) => {
    const by = event.key === "ArrowUp" ? -1 : event.key === "ArrowDown" ? 1 : 0;
    if (by !== 0) {
      event.preventDefault();
      move(key, keys.indexOf(key) + by);
    }
  };
  return (
    <div ref={list}>
      <Moves as="ul" className="-mx-1 rule-y">
        {rows.map(({ key, Icon, title, value, wants }) => (
          <li
            key={key}
            data-key={key}
            className={cx("flex items-center", held === key && "surface-quiet")}
          >
            <button
              type="button"
              data-name="grip"
              aria-label={`Move ${title}: arrow keys`}
              onKeyDown={(event) => onKey(event, key)}
              onPointerDown={(event) => {
                event.currentTarget.setPointerCapture(event.pointerId);
                setHeld(key);
              }}
              onPointerMove={(event) => {
                const all = [...(list.current?.querySelectorAll("li") ?? [])];
                const height = all[0]?.offsetHeight ?? 1;
                const top = list.current?.getBoundingClientRect().top ?? 0;
                if (held === key) {
                  move(
                    key,
                    Math.min(
                      keys.length - 1,
                      Math.max(0, Math.floor((event.clientY - top) / height)),
                    ),
                  );
                }
              }}
              onPointerUp={() => setHeld(null)}
              onPointerCancel={() => setHeld(null)}
              className="flex h-10 w-6 shrink-0 cursor-grab touch-none items-center justify-center rounded-md text-muted-foreground hover:bg-accent active:cursor-grabbing"
            >
              <GripVerticalIcon aria-hidden className="size-4" />
            </button>
            <button
              type="button"
              data-name="part-row"
              onClick={() => onOpen(key)}
              className="flex min-h-10 min-w-0 flex-1 items-center gap-2.5 rounded-md px-1.5 py-1 text-left -outline-offset-2 hover:bg-accent"
            >
              {Icon === undefined ? null : (
                <Icon aria-hidden className="size-4 shrink-0 text-muted-foreground" />
              )}
              <span className="min-w-0 flex-1 truncate font-semibold">{title}</span>
              {wants == null ? (
                <span className="max-w-[55%] truncate text-note text-muted-foreground">
                  {value}
                </span>
              ) : (
                <span className="max-w-[55%] truncate text-note tone-warning tone-word">
                  {wants}
                </span>
              )}
              <ChevronRightIcon aria-hidden className="size-4 shrink-0 text-muted-foreground" />
            </button>
          </li>
        ))}
      </Moves>
    </div>
  );
}

/** "Add a …" under a list. */
export function AddButton({
  name,
  children,
  onClick,
}: {
  name: string;
  children: string;
  onClick: () => void;
}) {
  return (
    <Button
      data-name={name}
      variant="ghost"
      size="sm"
      onClick={onClick}
      className="-ml-1 self-start"
    >
      <PlusIcon aria-hidden />
      {children}
    </Button>
  );
}

/** What a list says while nothing is in it. */
export const Nothing = ({ children }: { children: ReactNode }) => (
  <p className="text-muted-foreground">{children}</p>
);
