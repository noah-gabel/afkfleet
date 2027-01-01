// The parts the mended chat is made of: a kind's chip, filled or outlined (D5-17); a line with its chip and
// the quiet mark of a mention (D5-6); a fold with its count (D5-8); and the row of chips over the lines, each a
// filter, with the ones that don't fit under "More".
import { AtSignIcon, ChevronDownIcon } from "lucide-react";
import {
  type KeyboardEvent,
  memo,
  type ReactNode,
  useEffect,
  useLayoutEffect,
  useRef,
  useState,
} from "react";
import { leaves, useTip } from "../../frame/window";
import { count } from "../../shared/format";
import { cx } from "../../shared/ui";
import type { Read } from "../../shared/world/chatRules";
import type { Row } from "../foldRows";
import { LineParts, lineBox, lineData } from "../Line";
import { ICONS, inColour, type LineLook, Mark } from "../looks";
import { Around } from "../PressedRow";
import { FILLED_MEANS, isFilled, type Kind, OUTLINED_MEANS } from "./kinds";

/** A kind's chip. Filled: the line looks exactly like the server's own message. Outlined: a player could have written it. */
export function KindChip({
  kind,
  filled,
  withIcon = false,
  means = true,
}: {
  kind: Pick<Kind, "id" | "name" | "colour" | "icon">;
  filled: boolean;
  withIcon?: boolean;
  /** Whether a tip says what filled or outlined means. */
  means?: boolean;
}) {
  const tip = useTip();
  const { Icon } = ICONS[kind.icon];
  return (
    <span
      data-name="kind-chip"
      data-kind={kind.id}
      data-filled={filled}
      style={inColour(kind.colour)}
      {...(means ? tip(filled ? FILLED_MEANS : OUTLINED_MEANS, "top") : {})}
      className={cx(
        "inline-flex h-4.5 shrink-0 items-center gap-1 rounded-sm px-1 font-sans text-mark whitespace-nowrap",
        filled
          ? "border border-(--line) bg-(--line) font-semibold text-console-bg"
          : "border border-(--line) text-(--line)",
      )}
    >
      {withIcon ? <Icon aria-hidden className="size-3" /> : null}
      {kind.name}
      <span className="sr-only">
        {filled ? ", looks exactly like the server's own" : ", a player could have written it"}
      </span>
    </span>
  );
}

/** How a line of `kind` is drawn: its colour and icon, and one of the four looks. */
export const lookOfKind = (kind: Kind | null): LineLook => ({
  colour: kind?.colour ?? null,
  weight:
    kind === null
      ? "plain"
      : kind.look === "loud"
        ? "marked"
        : kind.look === "quiet"
          ? "quiet"
          : "plain",
  icon: kind?.icon ?? null,
  badge: "",
});

/** D5-6: a line that only mentions the bot has this, and nothing louder. */
function Mention({ bot }: { bot: string }) {
  const tip = useTip();
  return (
    <span
      data-name="mentions-bot"
      {...tip(`Mentions ${bot}`, "top")}
      className="inline-flex pt-[3px]"
    >
      <AtSignIcon aria-hidden className="size-3.5 text-console-fg" />
      <span className="sr-only">Mentions {bot}</span>
    </span>
  );
}

/** What stands behind a line's text: the mention's mark and the kind's chip. */
export function Behind({ read, kind, bot }: { read: Read; kind: Kind | null; bot: string }) {
  return (
    <>
      {read.toBot === "names" ? <Mention bot={bot} /> : null}
      {kind === null ? null : <KindChip kind={kind} filled={isFilled(read)} />}
    </>
  );
}

/** A line that can be pressed: "Show lines like this as …". */
export const KindRow = memo(function KindRow({
  read,
  kind,
  bot,
  isStop,
  onPress,
  onReach,
  onAround,
  onJob,
}: {
  read: Read;
  kind: Kind | null;
  bot: string;
  isStop: boolean;
  onPress: (read: Read) => void;
  /** Its number once it has the focus; null once the focus is off the lines. */
  onReach: (id: number | null) => void;
  /** Under a filter: the way to what stood around it. */
  onAround: ((id: number) => void) | null;
  /** D5-9: a payment line leads to the Job room. */
  onJob: (() => void) | null;
}) {
  const look = lookOfKind(kind);
  if (read.isApps) {
    return (
      <li data-name="played-line" className="px-2 py-1 font-sans text-note text-console-muted">
        {read.text}
      </li>
    );
  }
  return (
    <li
      {...lineData(read)}
      data-kind={kind?.id ?? ""}
      data-look={kind?.look ?? ""}
      onFocus={() => onReach(read.id)}
      onBlur={({ currentTarget, relatedTarget }) => {
        if (
          !(relatedTarget instanceof Node && currentTarget.parentElement?.contains(relatedTarget))
        ) {
          onReach(null);
        }
      }}
      style={inColour(look.colour)}
      className="flex items-start gap-1"
    >
      <button
        type="button"
        data-name="line"
        tabIndex={isStop ? 0 : -1}
        onClick={() => onPress(read)}
        className={cx(
          lineBox(look),
          "min-w-0 flex-1 text-left -outline-offset-2 hover:underline hover:decoration-dotted hover:underline-offset-4",
        )}
      >
        <LineParts read={read} look={look} bot={bot}>
          <Behind read={read} kind={kind} bot={bot} />
        </LineParts>
        <span className="sr-only">. Show lines like this as…</span>
      </button>
      {onJob === null ? null : (
        <button
          type="button"
          data-name="in-job-room"
          tabIndex={isStop ? 0 : -1}
          onClick={onJob}
          className="inline-flex h-5.5 shrink-0 items-center rounded-sm px-1 font-sans text-mark whitespace-nowrap text-console-fg underline underline-offset-4 -outline-offset-2 hover:no-underline"
        >
          In the Job room
        </button>
      )}
      {onAround === null ? null : <Around id={read.id} isStop={isStop} onAround={onAround} />}
    </li>
  );
});

/** A line as it would look, where a look is chosen: nothing can be done with it. */
export function ShownLine({ read, kind, bot }: { read: Read; kind: Kind | null; bot: string }) {
  const look = lookOfKind(kind);
  return (
    <div
      data-name="shown-line"
      data-kind={kind?.id ?? ""}
      style={inColour(look.colour)}
      className={cx(lineBox(look), kind?.look === "away" && "opacity-60")}
    >
      <LineParts read={read} look={look} bot={bot}>
        <Behind read={read} kind={kind} bot={bot} />
      </LineParts>
    </div>
  );
}

/** D5-8: what's put away, as one line with its count. One press shows its lines in place, another folds them. */
export function KindFold({
  row: { id, at, lines },
  kind,
  isOpen,
  onPress,
  children,
}: {
  row: Extract<Row, { is: "fold" }>;
  kind: Kind;
  isOpen: boolean;
  onPress: (id: string, at: number) => void;
  /** Its lines, once it's open. */
  children: ReactNode;
}) {
  const newest = lines.at(-1);
  if (newest === undefined) {
    return null;
  }
  return (
    <li
      data-name="fold"
      data-row={`fold-${id}`}
      data-kind={id}
      data-many={lines.length}
      style={inColour(kind.colour)}
    >
      <div
        className={cx("flex items-center gap-2 bg-console-bg", isOpen && "sticky -top-1.5 z-10")}
      >
        <button
          type="button"
          data-name={`fold-${id}`}
          aria-expanded={isOpen}
          onClick={() => onPress(id, at)}
          className="flex min-w-0 flex-1 items-center gap-[0.75ch] rounded-sm border-l-3 border-transparent py-px pr-1 pl-1.5 text-left text-console-muted -outline-offset-2 hover:text-console-fg"
        >
          <span className="shrink-0">{newest.time}</span>
          <span className="flex w-3.5 shrink-0 justify-center">
            <Mark icon={kind.icon} />
          </span>
          <span className="min-w-0 truncate">
            <span data-name="fold-count" className="font-semibold">
              {count(lines.length)} put away: {kind.name}
            </span>
            . The last: “{newest.text.trim()}”
          </span>
          <ChevronDownIcon
            aria-hidden
            className={cx("size-3.5 shrink-0 motion-turn", isOpen && "rotate-180")}
          />
        </button>
      </div>
      {isOpen ? (
        <ol
          aria-label="The newest first"
          className="ml-3 flex flex-col gap-0.5 border-l border-console-muted pl-1"
        >
          {children}
        </ol>
      ) : null}
    </li>
  );
}

export interface ChipOf {
  id: string;
  name: string;
  /** Null for "All" and "To the bot", which are no kinds. */
  kind: Kind | null;
}

const CHIP =
  "relative inline-flex h-7 shrink-0 items-center gap-1.5 surface-choice px-2.5 text-note font-semibold whitespace-nowrap control-size";

function ChipFace({ chip, many }: { chip: ChipOf; many: number }) {
  const Icon = chip.kind === null ? null : ICONS[chip.kind.icon].Icon;
  return (
    <>
      {Icon === null ? null : <Icon aria-hidden className="size-3.5 text-(--line)" />}
      {chip.name}
      {chip.kind?.look === "away" ? <span className="sr-only">, put away</span> : null}
      {many === 0 ? null : (
        <>
          <span
            aria-hidden="true"
            data-name="chip-new"
            className={cx(
              "inline-flex h-4.5 items-center justify-center rounded-full font-mono text-mark",
              chip.id === "bot"
                ? "min-w-4.5 bg-count px-1 font-semibold text-count-foreground"
                : "text-muted-foreground",
            )}
          >
            {many > 99 ? "99+" : many}
          </span>
          <span className="sr-only">, {count(many)} new</span>
        </>
      )}
    </>
  );
}

/**
 * The chips over the lines: one row. Those that don't fit are under "More", in the same order, which never
 * changes by itself (D2-8).
 */
export function KindChips({
  chips,
  chosen,
  newIn,
  onChoose,
}: {
  chips: readonly ChipOf[];
  chosen: string;
  newIn: (chip: string) => number;
  onChoose: (chip: string) => void;
}) {
  const row = useRef<HTMLDivElement>(null);
  const box = useRef<HTMLDivElement>(null);
  const [fit, setFit] = useState(chips.length);
  const [isOpen, setOpen] = useState(false);
  const many = chips.length;
  useLayoutEffect(() => {
    const element = row.current;
    if (element === null) {
      return;
    }
    const measure = () => {
      const all = [...element.querySelectorAll<HTMLElement>("[data-chip]")];
      const top = all[0]?.offsetTop ?? 0;
      setFit(Math.min(many, all.filter((one) => one.offsetTop === top).length));
    };
    measure();
    const observer = new ResizeObserver(measure);
    observer.observe(element);
    return () => observer.disconnect();
  }, [many]);
  useEffect(() => {
    if (!isOpen) {
      return;
    }
    const leave = (event: Event) => {
      if (leaves(event, box.current)) {
        setOpen(false);
      }
    };
    const onKey = (event: globalThis.KeyboardEvent) => {
      if (event.key === "Escape") {
        setOpen(false);
      }
    };
    document.addEventListener("pointerdown", leave);
    document.addEventListener("focusin", leave);
    document.addEventListener("keydown", onKey);
    return () => {
      document.removeEventListener("pointerdown", leave);
      document.removeEventListener("focusin", leave);
      document.removeEventListener("keydown", onKey);
    };
  }, [isOpen]);
  const rest = chips.slice(fit);
  const inRest = rest.find(({ id }) => id === chosen);
  const newInRest = rest.reduce((sum, { id }) => sum + (id === chosen ? 0 : newIn(id)), 0);
  /** The arrow keys go along the chips in sight. */
  const onKeyDown = (event: KeyboardEvent<HTMLElement>) => {
    const step = event.key === "ArrowRight" ? 1 : event.key === "ArrowLeft" ? -1 : 0;
    if (step === 0) {
      return;
    }
    const all = [
      ...event.currentTarget.querySelectorAll<HTMLButtonElement>("button:not([disabled])"),
    ];
    const next = all[all.findIndex((one) => one.matches(":focus")) + step];
    if (next !== undefined) {
      event.preventDefault();
      next.focus();
    }
  };
  return (
    <fieldset
      data-name="chips"
      aria-label="Which lines"
      onKeyDown={onKeyDown}
      className="mb-2 flex shrink-0 items-start gap-1"
    >
      <div ref={row} className="flex h-7 min-w-0 flex-1 flex-wrap gap-1 overflow-hidden">
        {chips.map((chip, at) => {
          const isHidden = at >= fit;
          return (
            <button
              key={chip.id}
              type="button"
              data-chip={chip.id}
              data-name={`chip-${chip.id}`}
              aria-pressed={chip.id === chosen}
              disabled={isHidden}
              onClick={() => onChoose(chip.id)}
              style={chip.kind === null ? undefined : inColour(chip.kind.colour)}
              className={cx(CHIP, isHidden && "invisible")}
            >
              <ChipFace chip={chip} many={chip.id === chosen ? 0 : newIn(chip.id)} />
            </button>
          );
        })}
      </div>
      {rest.length === 0 ? null : (
        <div ref={box} className="relative shrink-0">
          <button
            type="button"
            data-name="chips-more"
            aria-expanded={isOpen}
            aria-pressed={inRest !== undefined}
            onClick={() => setOpen(!isOpen)}
            className={CHIP}
          >
            {inRest === undefined ? `More (${rest.length})` : `More: ${inRest.name}`}
            {newInRest === 0 ? null : (
              <span
                data-name="chips-more-new"
                className="size-1.5 rounded-full bg-count"
                title="New lines in these"
              />
            )}
            <ChevronDownIcon aria-hidden className="size-3.5" />
          </button>
          {isOpen ? (
            <ul
              data-name="chips-more-list"
              className="absolute top-full right-0 z-30 mt-1 flex min-w-44 flex-col gap-0.5 surface-float p-1 text-sm font-normal"
            >
              {rest.map((chip) => (
                <li key={chip.id}>
                  <button
                    type="button"
                    data-name={`more-${chip.id}`}
                    aria-current={chip.id === chosen ? "true" : undefined}
                    onClick={() => {
                      setOpen(false);
                      onChoose(chip.id);
                    }}
                    style={chip.kind === null ? undefined : inColour(chip.kind.colour)}
                    className="flex w-full items-center gap-2 rounded-md px-2.5 py-1.5 text-left whitespace-nowrap hover:bg-accent aria-[current=true]:font-semibold"
                  >
                    <ChipFace chip={chip} many={chip.id === chosen ? 0 : newIn(chip.id)} />
                  </button>
                </li>
              ))}
            </ul>
          ) : null}
        </div>
      )}
    </fieldset>
  );
}
