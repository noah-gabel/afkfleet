// The prototype's primitives, after the app's own (packages/ui/src/components/ui at cd560975): the
// button, the card, the state line and a few more, on plain React and the tokens. They say what a part
// is; what that looks like is the look's, in tokens.css.
import { CheckIcon } from "lucide-react";
import {
  type ComponentProps,
  createContext,
  type ReactNode,
  useContext,
  useEffect,
  useId,
  useRef,
} from "react";
import { Moves } from "./motion/Moves";
import { useGround } from "./motion/useGround";
import type { Edition } from "./world/types";
import { editionName } from "./world/world";

/** `parts` that are set, as one class list. */
export function cx(...parts: readonly (string | false | null | undefined)[]): string {
  return parts.filter(Boolean).join(" ");
}

const BUTTON =
  "inline-flex shrink-0 items-center justify-center gap-1.5 border font-semibold whitespace-nowrap control-size motion-fade select-none disabled:pointer-events-none disabled:opacity-50 aria-disabled:cursor-default [&_svg]:pointer-events-none [&_svg]:shrink-0";
const VARIANT = {
  default: "border-transparent bg-primary text-primary-foreground hover:bg-primary/90",
  outline: "control-plain",
  secondary: "border-transparent bg-secondary text-secondary-foreground hover:bg-accent",
  ghost: "border-transparent hover:bg-accent",
  destructive: "border-transparent bg-destructive/10 text-destructive hover:border-destructive",
  link: "border-transparent text-primary underline-offset-4 hover:underline",
} as const;
const SIZE = {
  default: "h-8 rounded-lg px-2.5 text-sm [&_svg]:size-4",
  sm: "h-7 rounded-lg px-2.5 text-note [&_svg]:size-3.5",
  lg: "h-9 rounded-lg px-3.5 text-sm [&_svg]:size-4",
  icon: "size-8 rounded-lg [&_svg]:size-4",
  "icon-sm": "size-7 rounded-lg [&_svg]:size-3.5",
} as const;

/** Whether what's in here can't be done now, since it's the fleet's server that does it, and that's out of reach. */
export const OffContext = createContext(false);
/** The app's button. */
export function Button({
  variant = "default",
  size = "default",
  className,
  disabled,
  ...props
}: Omit<ComponentProps<"button">, "type"> & {
  variant?: keyof typeof VARIANT;
  size?: keyof typeof SIZE;
}) {
  const isOff = useContext(OffContext) && (variant === "default" || variant === "destructive");
  return (
    <button
      type="button"
      className={cx(BUTTON, VARIANT[variant], SIZE[size], className)}
      disabled={disabled === true || isOff}
      {...props}
    />
  );
}

/** A titled box of a screen, a region with `title` as its name. */
export function Panel({
  name,
  title,
  aside,
  children,
  className,
}: {
  /** What this part is called (`data-name`), for whoever talks about it. */
  name: string;
  title: string;
  /** What stands at the title's right. */
  aside?: ReactNode;
  children: ReactNode;
  className?: string;
}) {
  const titleId = useId();
  const card = useRef<HTMLElement>(null);
  useGround(card);
  return (
    <section
      ref={card}
      data-name={name}
      // Cards under each other make room for one that grows.
      data-key={name}
      aria-labelledby={titleId}
      className={cx("relative min-w-0 surface-card pad-card", className)}
    >
      <div className="mb-2 flex min-h-7 flex-wrap items-center justify-between gap-x-3 gap-y-1">
        <h2 id={titleId} className="type-section">
          {title}
        </h2>
        {aside}
      </div>
      {children}
    </section>
  );
}

/** What a state means at a glance. */
export type Tone = "success" | "info" | "warning" | "destructive" | "neutral";

const TONES: Record<Tone, string> = {
  success: "tone-success",
  info: "tone-info",
  warning: "tone-warning",
  destructive: "tone-destructive",
  neutral: "tone-neutral",
};

/**
 * A state: a small mark and a word, in the state's colour, on its ground, or in ink beside a coloured
 * mark, as the look has it. `bare` leaves the ground out, where many stand under each other.
 */
export function StatusLine({
  tone,
  bare = false,
  children,
}: {
  tone: Tone;
  bare?: boolean;
  children: ReactNode;
}) {
  return (
    <span data-name="state" className={cx("state-line", bare && "state-bare", TONES[tone])}>
      <span
        aria-hidden="true"
        className={cx(
          "size-2 shrink-0 state-mark",
          // Stopped is hollow: the shape says it too.
          tone === "neutral" && "border-2 border-muted-foreground bg-transparent",
        )}
      />
      {children}
    </span>
  );
}

/** A small label. */
export function Badge({
  children,
  strong = false,
  className,
}: {
  children: ReactNode;
  strong?: boolean;
  className?: string;
}) {
  return (
    <span
      data-name="badge"
      className={cx(
        "badge-box inline-flex h-5 shrink-0 items-center text-mark whitespace-nowrap",
        strong ? "border-chosen font-semibold text-chosen" : "text-muted-foreground",
        className,
      )}
    >
      {children}
    </span>
  );
}

/** The Minecraft edition of an account, in a small box. */
export function EditionMark({ edition }: { edition: Edition }) {
  return <Badge>{editionName(edition)}</Badge>;
}

/** How many things wait behind a control, beside its name. `what` says it to a screen reader. */
export function CountBadge({
  count,
  what,
  most,
}: {
  count: number;
  what: string;
  /** From this many on it only says that there are more. */
  most?: number;
}) {
  return count === 0 ? null : (
    <span
      data-name="count-badge"
      className="inline-flex h-4.5 min-w-4.5 items-center justify-center rounded-full bg-count px-1 font-mono text-mark font-semibold text-count-foreground"
    >
      <span aria-hidden="true">{most !== undefined && count > most ? `${most}+` : count}</span>
      <span className="sr-only">{what}</span>
    </span>
  );
}

/**
 * A screen's heading. When the control that led here is gone, so the focus fell back to the page,
 * the heading takes it: the keyboard goes on from the screen that opened.
 */
export function ScreenTitle({ children, className }: { children: ReactNode; className?: string }) {
  const heading = useRef<HTMLHeadingElement>(null);
  useEffect(() => {
    if (document.activeElement === document.body) {
      heading.current?.focus({ preventScroll: true });
    }
  }, []);
  return (
    <h1 ref={heading} tabIndex={-1} className={cx("type-title outline-none", className)}>
      {children}
    </h1>
  );
}

/** A screen's title row, with what stands at its right. */
export function ScreenHead({ title, children }: { title: string; children?: ReactNode }) {
  return (
    <div
      data-name="screen-title"
      className="flex min-h-8 flex-wrap items-center justify-between gap-2"
    >
      <ScreenTitle>{title}</ScreenTitle>
      {children}
    </div>
  );
}

/** What stands where nothing is yet, with the one next step. */
export function Empty({
  title,
  children,
  action,
}: {
  title: string;
  children: ReactNode;
  action?: ReactNode;
}) {
  return (
    <div
      data-name="empty-state"
      className="flex flex-col items-center gap-3 rounded-xl border border-dashed border-input px-6 py-12 text-center"
    >
      <p className="type-section">{title}</p>
      <p className="max-w-sm text-muted-foreground">{children}</p>
      {action}
    </div>
  );
}

/** One of a few values, each a button. */
export function Segmented<T extends string>({
  label,
  values,
  value,
  onChange,
}: {
  label: string;
  values: readonly { value: T; label: string }[];
  /** Null while nobody chose. */
  value: T | null;
  onChange: (value: T) => void;
}) {
  return (
    <fieldset data-name="choice" aria-label={label} className="flex segment-box p-0.5">
      {values.map((one) => (
        <button
          key={one.value}
          type="button"
          aria-pressed={one.value === value}
          onClick={() => onChange(one.value)}
          className="h-6.5 segment px-2.5 text-note font-semibold whitespace-nowrap text-muted-foreground hover:text-foreground"
        >
          {one.label}
        </button>
      ))}
    </fieldset>
  );
}

/** On or off. `label` names what it switches. */
export function Switch({
  label,
  on,
  onChange,
  disabled,
  ...props
}: Omit<ComponentProps<"button">, "type" | "onChange" | "children"> & {
  label: string;
  on: boolean;
  onChange: (on: boolean) => void;
}) {
  const isOff = useContext(OffContext);
  return (
    <button
      type="button"
      disabled={disabled === true || isOff}
      data-name="switch"
      role="switch"
      aria-checked={on}
      aria-label={label}
      onClick={() => onChange(!on)}
      className="group inline-flex h-7 w-10 shrink-0 items-center rounded-full control-size"
      {...props}
    >
      <span
        aria-hidden="true"
        className="inline-flex h-5 w-10 items-center rounded-full border border-input bg-muted px-0.5 motion-fade group-aria-checked:border-primary group-aria-checked:bg-primary"
      >
        <span className="size-3.5 rounded-full bg-muted-foreground motion-knob group-aria-checked:translate-x-5 group-aria-checked:bg-primary-foreground" />
      </span>
    </button>
  );
}

/** A native select in the app's look. */
export function Select({
  label,
  hideLabel = false,
  children,
  ...props
}: Omit<ComponentProps<"select">, "className"> & { label: string; hideLabel?: boolean }) {
  return (
    <label
      data-name="select"
      className="inline-flex min-w-0 items-center gap-1.5 text-muted-foreground"
    >
      <span className={hideLabel ? "sr-only" : undefined}>{label}</span>
      <select
        className="h-8 min-w-0 rounded-lg border border-input bg-field px-2 text-sm text-foreground control-size [&_option]:bg-popover [&_option]:text-popover-foreground"
        {...props}
      >
        {children}
      </select>
    </label>
  );
}

/** A choice among a few, large enough to read what it means. */
export function ChoiceCard({
  title,
  about,
  chosen,
  onChoose,
  children,
}: {
  title: string;
  /** Without it the title says all of it. */
  about?: string;
  chosen: boolean;
  onChoose: () => void;
  children?: ReactNode;
}) {
  return (
    <button
      type="button"
      data-name="choice-card"
      aria-pressed={chosen}
      onClick={onChoose}
      className="flex w-full items-center gap-3 surface-choice p-3 text-left"
    >
      {children}
      <span className="flex min-w-0 flex-1 flex-col gap-0.5">
        <span className="font-semibold">{title}</span>
        {about === undefined ? null : (
          <span className="text-note text-muted-foreground">{about}</span>
        )}
      </span>
      <CheckIcon
        aria-hidden
        className={cx("size-4 shrink-0 text-primary", chosen ? null : "invisible")}
      />
    </button>
  );
}

/** A list, a hairline between its rows. A row that comes, goes or changes its place has a `data-key`. */
export function Rows({
  within = false,
  children,
}: {
  /** It stands in a card, whose surface it takes: then its rows reach to that card's edges. */
  within?: boolean;
  children: ReactNode;
}) {
  return (
    <Moves
      as="ul"
      className={cx("overflow-hidden rule-y", within ? "-mx-3 -mb-2" : "surface-list")}
    >
      {children}
    </Moves>
  );
}
