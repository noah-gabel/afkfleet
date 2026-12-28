// Option B, "Channels": a row of chips over the lines, each a kind of line with how many are new in it. One
// press shows only those, and a line there leads back to what was said around it. What a line is, is said in
// the chat too: a press on a line opens "Lines like this are…".
import { ListTreeIcon } from "lucide-react";
import {
  type KeyboardEvent,
  memo,
  useCallback,
  useEffect,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
} from "react";
import { moveByArrows } from "../../d9/useArrows";
import { useChatSwitches } from "../../frame/chat";
import { useIsCompact, useTip } from "../../frame/window";
import { count } from "../../shared/format";
import { cx } from "../../shared/ui";
import type { Read } from "../../shared/world/chatRules";
import type { Bot } from "../../shared/world/types";
import { useWorld } from "../../shared/world/world";
import { ChatBox, ChatFoot } from "../ChatFoot";
import { LineParts, lineBox, lineData } from "../Line";
import { type Allowed, inColour, lookOf } from "../looks";
import { useMine, usePaused, useReads } from "../reads";
import { Stream, type StreamTools } from "../Stream";
import { asChip, CHIP_NAMES, CHIPS, type ChipId, isUnder, NOTHING_IN } from "./chips";
import { LinesLikeThis } from "./LinesLikeThis";
import { Suggestions } from "./Suggestions";

export function ChannelChat({ bot }: { bot: Bot }) {
  const { world } = useWorld();
  const { palette, highlight } = useChatSwitches();
  const reads = useReads(bot);
  const paused = usePaused(reads);
  const [mine, setMine] = useMine();
  const chip = asChip(mine.chip);
  const { shown } = paused;
  const lines = useMemo(() => shown.filter((read) => isUnder(chip, read)), [shown, chip]);
  const newest = shown.at(-1)?.id ?? 0;
  const last = lines.at(-1);
  const tools = useRef<StreamTools>(null);
  /** The line the arrow keys are at; until then it's the newest one. */
  const [at, setAt] = useState<number | null>(null);
  const [pressed, setPressed] = useState<Read | null>(null);
  const stop = lines.some(({ id }) => id === at) ? at : (last?.id ?? null);

  // What was looked at is known again when this chat is opened the next time.
  const left = useRef({ chip, newest, mine, setMine });
  left.current = { chip, newest, mine, setMine };
  useEffect(
    () => () => {
      const { chip: on, newest: until, mine: own, setMine: set } = left.current;
      set({ looked: { ...own.looked, [on]: until } });
    },
    [],
  );
  const choose = (next: ChipId) => {
    setMine({ chip: next, looked: { ...mine.looked, [chip]: newest, [next]: newest } });
    setAt(null);
  };

  /** The line that's shown among all the others once they're there. */
  const around = useRef<number | null>(null);
  const showAround = useCallback((id: number) => {
    around.current = id;
    const { chip: on, newest: until, mine: own, setMine: set } = left.current;
    set({ chip: "all", looked: { ...own.looked, [on]: until, all: until } });
    setAt(id);
  }, []);
  // biome-ignore lint/correctness/useExhaustiveDependencies: once all the lines are there
  useLayoutEffect(() => {
    if (chip === "all" && around.current !== null) {
      tools.current?.show(around.current, "button");
      around.current = null;
    }
  }, [chip, lines]);

  const onKeyDown = (event: KeyboardEvent<HTMLOListElement>) => {
    const { target, currentTarget } = event;
    const row = target instanceof Element ? target.closest<HTMLElement>("[data-row]") : null;
    const all = [...currentTarget.querySelectorAll<HTMLElement>("[data-row]")];
    const from = row === null ? -1 : all.indexOf(row);
    if (from === -1) {
      return;
    }
    const to = {
      ArrowUp: from - 1,
      ArrowDown: from + 1,
      PageUp: Math.max(0, from - 8),
      PageDown: Math.min(all.length - 1, from + 8),
      Home: 0,
      End: all.length - 1,
    }[event.key];
    const next = to === undefined || to < 0 ? undefined : all[to];
    if (to === undefined) {
      return;
    }
    event.preventDefault();
    if (next !== undefined) {
      setAt(Number(next.dataset.row));
      next.querySelector("button")?.focus();
    }
  };
  const fresh = useCallback((id: number) => lines.filter((one) => one.id > id).length, [lines]);
  const press = useCallback((read: Read) => {
    setAt(read.id);
    setPressed(read);
  }, []);
  const rows = useMemo(
    () =>
      lines.map((read) => (
        <PressedRow
          key={read.id}
          read={read}
          bot={bot.name}
          palette={palette}
          highlight={highlight}
          isStop={read.id === stop}
          onPress={press}
          onReach={setAt}
          onAround={chip === "all" ? null : showAround}
        />
      )),
    [lines, bot.name, palette, highlight, stop, press, chip, showAround],
  );
  return (
    <ChatBox came={reads.length}>
      <Chips
        chosen={chip}
        newIn={(one) => {
          const since = mine.looked[one] ?? 0;
          return one === chip
            ? 0
            : shown.filter((read) => read.id > since && isUnder(one, read)).length;
        }}
        onChoose={choose}
      />
      <Stream
        key={chip}
        label={chip === "all" ? `Chat of ${bot.name}` : `${CHIP_NAMES[chip]}, chat of ${bot.name}`}
        last={last?.id ?? 0}
        isOwn={last?.by === world.me}
        fresh={fresh}
        onKeyDown={onKeyDown}
        isStop={lines.length === 0}
        tools={tools}
        className="flex-1"
      >
        {lines.length === 0 ? <li className="text-console-muted">{NOTHING_IN[chip]}</li> : rows}
      </Stream>
      <Suggestions bot={bot} reads={reads} />
      <ChatFoot bot={bot} paused={paused} />
      {pressed === null ? null : (
        <LinesLikeThis bot={bot} read={pressed} reads={reads} onClose={() => setPressed(null)} />
      )}
    </ChatBox>
  );
}

/** The chips. Each keeps the room of its count, so none moves as the numbers come and go. */
function Chips({
  chosen,
  newIn,
  onChoose,
}: {
  chosen: ChipId;
  newIn: (chip: ChipId) => number;
  onChoose: (chip: ChipId) => void;
}) {
  return (
    <fieldset
      data-name="chips"
      aria-label="Which lines"
      onKeyDown={moveByArrows}
      className="mb-2 flex shrink-0 flex-wrap gap-1"
    >
      {CHIPS.map((chip) => {
        const many = newIn(chip);
        const isChosen = chip === chosen;
        return (
          <button
            key={chip}
            type="button"
            data-name={`chip-${chip}`}
            aria-pressed={isChosen}
            tabIndex={isChosen ? 0 : -1}
            onClick={() => onChoose(chip)}
            className="inline-flex h-7 items-center gap-1.5 surface-choice pr-1.5 pl-2.5 text-note font-semibold whitespace-nowrap control-size"
          >
            {CHIP_NAMES[chip]}
            <span
              data-name="chip-new"
              className={cx(
                "inline-flex h-4.5 min-w-6.5 items-center justify-center rounded-full px-1 font-mono text-mark",
                many > 0 &&
                  (chip === "bot" || chip === "money"
                    ? "bg-count font-semibold text-count-foreground"
                    : "text-muted-foreground"),
              )}
            >
              {many === 0 ? null : (
                <>
                  <span aria-hidden="true">{many > 99 ? "99+" : many}</span>
                  <span className="sr-only">, {count(many)} new</span>
                </>
              )}
            </span>
          </button>
        );
      })}
    </fieldset>
  );
}

/** A line that can be pressed, and under a chip the way to what's around it. */
const PressedRow = memo(function PressedRow({
  read,
  bot,
  palette,
  highlight,
  isStop,
  onPress,
  onReach,
  onAround,
}: {
  read: Read;
  bot: string;
  isStop: boolean;
  onPress: (read: Read) => void;
  /** Its number once it has the focus, so it's the stop as long as it has it; null once the focus is gone. */
  onReach: (id: number | null) => void;
  onAround: ((id: number) => void) | null;
} & Allowed) {
  const look = lookOf(read, { palette, highlight });
  return (
    <li
      {...lineData(read)}
      onFocus={() => onReach(read.id)}
      onBlur={({ currentTarget, relatedTarget }) => {
        // Off the lines altogether, the newest one is the stop again.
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
        <LineParts read={read} look={look} bot={bot} />
        <span className="sr-only">. What are lines like this?</span>
      </button>
      {onAround === null ? null : <Around id={read.id} isStop={isStop} onAround={onAround} />}
    </li>
  );
});

function Around({
  id,
  isStop,
  onAround,
}: {
  id: number;
  isStop: boolean;
  onAround: (id: number) => void;
}) {
  const tip = useTip();
  const isCompact = useIsCompact();
  return (
    <button
      type="button"
      data-name="show-around"
      aria-label="Show around it"
      tabIndex={isStop ? 0 : -1}
      onClick={() => onAround(id)}
      {...(isCompact ? tip("Show around it", "top") : {})}
      className="inline-flex h-5.5 shrink-0 items-center gap-1 rounded-sm px-1 font-sans text-mark whitespace-nowrap text-console-muted -outline-offset-2 hover:text-console-fg hover:underline"
    >
      <ListTreeIcon aria-hidden className="size-3.5" />
      {isCompact ? null : "Show around it"}
    </button>
  );
}
