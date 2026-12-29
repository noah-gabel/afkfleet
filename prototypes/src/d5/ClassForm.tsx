// A class as a person makes it: its name and how its lines look. A sample line shows each change at once, on
// the chat's own ground. How much a class can stand out is its meaning's, and the names and marks of lines that
// stand out are the app's own. Option C's classes are all the app's own.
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
  type Meaning,
  NAME_MOST,
  type Read,
  standsOut,
  type Weight,
  weightsOf,
  wrongInBadge,
  wrongInName,
} from "../shared/world/chatRules";
import { OneLine } from "./Line";
import { COLOUR_NAMES, classLook, ICONS, onPage } from "./looks";

/** What a class of each meaning says about its lines, in a few words. */
export const MEANING_WORDS: Readonly<Record<Meaning, string>> = {
  payment: "Stands out",
  reply: "Stands out",
  sale: "Stands out",
  announcement: "Quiet",
  noise: "Put away",
  talk: "A player's lines",
  private: "A player's lines",
};

const WEIGHTS: readonly { value: Weight; label: string }[] = [
  { value: "quiet", label: "Quiet" },
  { value: "plain", label: "As it is" },
  { value: "marked", label: "Highlighted" },
];

/** A class as it starts. */
export const newClass = (id: string, meaning: "noise" | "talk"): ChatClass => ({
  id,
  name: "",
  meaning,
  style:
    meaning === "noise"
      ? { colour: null, weight: "quiet", icon: "away", badge: "" }
      : { colour: 4, weight: "plain", icon: "users", badge: "" },
});

/** `one` as it's kept. */
export const tidied = (one: ChatClass): ChatClass => ({
  ...one,
  name: one.name.trim(),
  style: { ...one.style, badge: one.style.badge.trim() },
});

/** What's still wrong or missing in `one`; null if nothing, `""` while it only has no name yet. */
export const missingIn = (one: ChatClass, others: readonly ChatClass[]): string | null =>
  wrongInName(one, others) || (wrongInBadge(one, others) ?? wrongInName(one, others));

/** A line a class is shown on. */
export type Sample = Pick<Read, "kind" | "text" | "sender" | "writer">;

/** What a class nothing was of yet is shown on. */
const SAMPLES: Readonly<Record<"form" | "other", Sample>> = {
  form: {
    kind: "system",
    text: "[Owls] NightOwl : such a line looks like this",
    sender: "NightOwl",
    writer: "form",
  },
  other: {
    kind: "system",
    text: "[Server] Such a line looks like this",
    sender: null,
    writer: "nobody",
  },
};

/** The last line of the class `one` in `reads`, or one that shows what such a line is like. */
export const lastOf = (reads: readonly Read[], one: ChatClass): Sample =>
  reads.findLast(({ gives }) => gives?.id === one.id) ??
  SAMPLES[one.meaning === "talk" || one.meaning === "private" ? "form" : "other"];

/** `sample` as a line of the class `one`. */
export const sampleOf = (one: ChatClass, { kind, text, sender, writer }: Sample): Read => ({
  kind,
  text,
  sender,
  writer,
  id: 0,
  at: 0,
  real: 0,
  time: "14:32",
  by: null,
  gives: one,
  rule: null,
  toBot: null,
});

export function ClassForm({
  one,
  sample,
  bot,
  problem,
  onChange,
  children,
}: {
  one: ChatClass;
  /** A line it's shown on. */
  sample: Sample;
  bot: string;
  problem: string | null;
  onChange: (one: ChatClass) => void;
  children?: ReactNode;
}) {
  const allowed = useChatSwitches();
  const id = useId();
  const { style, meaning } = one;
  const isOwn = standsOut(meaning);
  const weights = weightsOf(meaning);
  const setStyle = (change: Partial<ClassStyle>) =>
    onChange({ ...one, style: { ...style, ...change } });
  return (
    <div data-name="class-form" className="flex flex-col gap-3">
      <OneLine read={sampleOf(one, sample)} look={classLook(one, allowed)} bot={bot} />
      {isOwn ? (
        <p data-name="own-name" className="text-muted-foreground">
          “{one.name}” and its mark are the app's own, so no other lines can look like these.
        </p>
      ) : null}
      <div className={cx("flex flex-wrap gap-3", isOwn && "hidden")}>
        <span className="flex min-w-0 flex-1 basis-48 flex-col gap-1">
          <label htmlFor={`${id}-name`} className="text-note font-semibold">
            Name
          </label>
          <input
            id={`${id}-name`}
            data-name="class-name"
            type="text"
            autoComplete="off"
            maxLength={NAME_MOST + 8}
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
            maxLength={BADGE_MOST + 4}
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
        {problem === "" ? null : problem}
      </p>
      <div className="flex flex-col gap-1">
        <span className="text-note font-semibold">How much they stand out</span>
        {weights.length === 1 ? (
          <p className="text-muted-foreground">
            Always quiet: lines told by how they begin never stand out.
          </p>
        ) : (
          <Segmented
            label="How much they stand out"
            values={WEIGHTS.filter(
              ({ value }) =>
                weights.includes(value) && (value !== "marked" || allowed.highlight === "on"),
            )}
            value={classLook(one, allowed).weight}
            onChange={(weight) => setStyle({ weight })}
          />
        )}
      </div>
      <Grid label="Colour" name="class-colour">
        {([null, ...COLOURS.slice(0, Number(allowed.palette))] as const).map((colour) => (
          <Cell
            key={colour ?? "none"}
            name={colour === null ? "No colour" : COLOUR_NAMES[colour]}
            isChosen={classLook(one, allowed).colour === colour}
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
