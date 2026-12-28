// A class as a person makes it: its name, who writes such lines, and how they look. A sample line shows each
// change at once, on the chat's own ground. Options A and B; option C's classes are the app's own.
import { type KeyboardEvent, type ReactNode, useId } from "react";
import { INPUT } from "../d3/shared/fields";
import { moveByArrows } from "../d9/useArrows";
import { useChatSwitches } from "../frame/chat";
import { useTip } from "../frame/window";
import { Button, cx, Segmented } from "../shared/ui";
import {
  BADGE_MOST,
  type ChatClass,
  type ClassStyle,
  COLOURS,
  ICON_IDS,
  type Origin,
  type Read,
  type Weight,
} from "../shared/world/chatRules";
import { OneLine } from "./Line";
import { allowedLook, COLOUR_NAMES, ICONS, onPage } from "./looks";

export const ORIGIN_NAMES: Readonly<Record<Origin, string>> = {
  server: "The server",
  player: "A player",
  bot: "The bot",
};

const WEIGHTS: readonly { value: Weight; label: string }[] = [
  { value: "quiet", label: "Quiet" },
  { value: "plain", label: "As it is" },
  { value: "marked", label: "Highlighted" },
];

/** A class as it starts. */
export const newClass = (id: string, origin: Origin): ChatClass => ({
  id,
  name: "",
  origin,
  style: { colour: 4, weight: "quiet", icon: "megaphone", badge: "" },
  group: "quiet",
});

/** What's still missing in `one`; null if nothing. */
export function missingIn(one: ChatClass, others: readonly ChatClass[]): string | null {
  const name = one.name.trim();
  return name === ""
    ? "Give it a name."
    : others.some((other) => other.id !== one.id && other.name.toLowerCase() === name.toLowerCase())
      ? `There's a class “${name}” already.`
      : null;
}

export function ClassForm({
  one,
  sample,
  bot,
  fixedOrigin,
  problem,
  onChange,
  children,
}: {
  one: ChatClass;
  /** A line it's shown on. */
  sample: Pick<Read, "kind" | "text" | "sender" | "origin">;
  bot: string;
  /** Why who writes it can't be changed here; null if it can. */
  fixedOrigin: string | null;
  problem: string | null;
  onChange: (one: ChatClass) => void;
  children?: ReactNode;
}) {
  const allowed = useChatSwitches();
  const id = useId();
  const { style } = one;
  const setStyle = (change: Partial<ClassStyle>) =>
    onChange({ ...one, style: { ...style, ...change } });
  const read: Read = {
    ...sample,
    id: 0,
    at: 0,
    time: "14:32",
    by: null,
    gives: one,
    rule: null,
    toBot: null,
  };
  return (
    <div data-name="class-form" className="flex flex-col gap-3">
      <OneLine read={read} look={allowedLook(style, allowed)} bot={bot} />
      <div className="flex flex-wrap gap-3">
        <span className="flex min-w-0 flex-1 basis-48 flex-col gap-1">
          <label htmlFor={`${id}-name`} className="text-note font-semibold">
            Name
          </label>
          <input
            id={`${id}-name`}
            data-name="class-name"
            type="text"
            autoComplete="off"
            maxLength={32}
            placeholder="What such lines are"
            aria-describedby={`${id}-problem`}
            value={one.name}
            onChange={(event) => onChange({ ...one, name: event.target.value })}
            className={cx(INPUT, "w-full")}
          />
        </span>
        <span className="flex flex-col gap-1">
          <label htmlFor={`${id}-badge`} className="text-note font-semibold">
            Badge
          </label>
          <input
            id={`${id}-badge`}
            data-name="class-badge"
            type="text"
            autoComplete="off"
            maxLength={BADGE_MOST}
            placeholder="None"
            value={style.badge}
            onChange={(event) => setStyle({ badge: event.target.value })}
            className={cx(INPUT, "w-32")}
          />
        </span>
      </div>
      <p
        id={`${id}-problem`}
        aria-live="polite"
        className="text-note tone-destructive tone-word empty:hidden"
      >
        {problem}
      </p>
      <div className="flex flex-col gap-1">
        <span className="text-note font-semibold">Who writes such lines</span>
        {fixedOrigin === null ? (
          <Segmented
            label="Who writes such lines"
            values={(["server", "player", "bot"] as const).map((value) => ({
              value,
              label: ORIGIN_NAMES[value],
            }))}
            value={one.origin}
            onChange={(origin) => onChange({ ...one, origin })}
          />
        ) : (
          <p className="text-muted-foreground">
            {ORIGIN_NAMES[one.origin]}. {fixedOrigin}
          </p>
        )}
      </div>
      <div className="flex flex-col gap-1">
        <span className="text-note font-semibold">How much they stand out</span>
        <Segmented
          label="How much they stand out"
          values={WEIGHTS.filter(({ value }) => value !== "marked" || allowed.highlight === "on")}
          value={allowedLook(style, allowed).weight}
          onChange={(weight) => setStyle({ weight })}
        />
      </div>
      <Grid label="Colour" name="class-colour">
        {([null, ...COLOURS.slice(0, Number(allowed.palette))] as const).map((colour) => (
          <Cell
            key={colour ?? "none"}
            name={colour === null ? "No colour" : COLOUR_NAMES[colour]}
            isChosen={allowedLook(style, allowed).colour === colour}
            onChoose={() => setStyle({ colour })}
          >
            <span
              aria-hidden="true"
              style={onPage(colour)}
              className={cx(
                "size-4 rounded-full",
                colour === null ? "border-2 border-(--line)" : "bg-(--line)",
              )}
            />
          </Cell>
        ))}
      </Grid>
      <Grid label="Icon" name="class-icon">
        {([null, ...ICON_IDS] as const).map((icon) => {
          const { Icon, name } = icon === null ? { Icon: null, name: "No icon" } : ICONS[icon];
          return (
            <Cell
              key={icon ?? "none"}
              name={name}
              isChosen={style.icon === icon}
              onChoose={() => setStyle({ icon })}
            >
              {Icon === null ? (
                <span aria-hidden="true">–</span>
              ) : (
                <Icon aria-hidden className="size-4" />
              )}
            </Cell>
          );
        })}
      </Grid>
      {children}
    </div>
  );
}

/** A few things to choose one from, one stop of the Tab key. */
function Grid({ label, name, children }: { label: string; name: string; children: ReactNode }) {
  const id = useId();
  return (
    <div className="flex flex-col gap-1">
      <span id={id} className="text-note font-semibold">
        {label}
      </span>
      <fieldset
        data-name={name}
        aria-labelledby={id}
        onKeyDown={(event: KeyboardEvent<HTMLFieldSetElement>) => moveByArrows(event)}
        className="flex flex-wrap gap-1"
      >
        {children}
      </fieldset>
    </div>
  );
}

function Cell({
  name,
  isChosen,
  onChoose,
  children,
}: {
  name: string;
  isChosen: boolean;
  onChoose: () => void;
  children: ReactNode;
}) {
  const tip = useTip();
  return (
    <button
      type="button"
      aria-label={name}
      {...tip(name, "top")}
      aria-pressed={isChosen}
      tabIndex={isChosen ? 0 : -1}
      onClick={onChoose}
      className="inline-flex size-8 items-center justify-center surface-choice control-size"
    >
      {children}
    </button>
  );
}

/** The two buttons a class or a rule is kept or left with. */
export function KeepOrNot({
  keep,
  disabled,
  onKeep,
  onNot,
}: {
  keep: string;
  disabled: boolean;
  onKeep: () => void;
  onNot: () => void;
}) {
  return (
    <>
      <Button data-name="keep" disabled={disabled} onClick={onKeep}>
        {keep}
      </Button>
      <Button data-name="cancel" variant="outline" onClick={onNot}>
        Cancel
      </Button>
    </>
  );
}
