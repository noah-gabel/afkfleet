// What a bot carries and wears, in the game's own arrangement: the four of its armor and the offhand, three
// rows of nine, and the hotbar under them with the slot in its hand marked. Every option shows the same
// grid, all of it or the hotbar alone. The arrows go from slot to slot, so it's one stop for the Tab key.
// Pointing at an item or reaching it says what it is, a press keeps that, and an item is moved by dragging
// it, by Enter, the arrows and Enter, or by "Move it" and a press. Until the bot has moved it, it stays drawn
// in its own slot with a mark, and its goal has one too.
import { ArrowRightIcon, HourglassIcon, ShieldIcon } from "lucide-react";
import { type KeyboardEvent, type ReactNode, useEffect, useRef, useState } from "react";
import { useAppWindow } from "../frame/window";
import { useSlots } from "../shared/bot/Inventory";
import { capital } from "../shared/format";
import { ItemIcon } from "../shared/icons";
import { Rolling } from "../shared/motion/Rolling";
import { useStackLeaving, useStacks } from "../shared/motion/useStacks";
import { cx } from "../shared/ui";
import {
  BAG_FROM,
  cannotPut,
  cannotTake,
  isOrAre,
  OFFHAND,
  placeOf,
  SAYS_FOR,
  WORN_FROM,
} from "../shared/world/facts";
import type { Bot, Item } from "../shared/world/types";
import { useWorld } from "../shared/world/world";
import { Details, PinnedActions, SlotBox, uncertainWords, WornQuestion } from "./Details";
import { type BotTold, type Told, useCannotMove, useSwitches } from "./told";
import { useMoving } from "./useMoving";

const range = (from: number, many: number) => Array.from({ length: many }, (_, at) => from + at);

/** The rows as they stand on the screen, by the slots' numbers; null is a gap. */
const WORN: readonly (number | null)[] = [36, 37, 38, 39, null, OFFHAND];
const BAG = [range(BAG_FROM, 9), range(BAG_FROM + 9, 9), range(BAG_FROM + 18, 9)];
const HOTBAR = range(0, 9);
type Rows = readonly (readonly (number | null)[])[];
const WHOLE: Rows = [WORN, ...BAG, HOTBAR];
const HOTBAR_ALONE: Rows = [HOTBAR];
/** As in the game, the offhand is at the hotbar's left while it holds something. */
const HOTBAR_AND_OFFHAND: Rows = [[OFFHAND, ...HOTBAR]];

/** The slot an arrow leads to from `at`: beside it, or the nearest in the next row that has one. */
function nextTo(rows: Rows, at: number, key: string): number | null {
  const row = rows.findIndex((one) => one.includes(at));
  const column = rows[row]?.indexOf(at) ?? -1;
  const sideways = key === "ArrowRight" ? 1 : key === "ArrowLeft" ? -1 : 0;
  if (sideways !== 0) {
    const all = rows.flat().filter((one) => one !== null);
    return all[all.indexOf(at) + sideways] ?? null;
  }
  const next = rows[row + (key === "ArrowDown" ? 1 : -1)];
  return next === undefined
    ? null
    : next.reduce<number | null>((best, one, where) => {
        const far =
          best === null ? Number.POSITIVE_INFINITY : Math.abs(next.indexOf(best) - column);
        return one !== null && Math.abs(where - column) < far ? one : best;
      }, null);
}

/** What a slot holds, for who can't see it: its kind and how many. Its names and lore are read once it's pinned. */
function slotWords(told: Told, held: boolean, menu: BotTold["menu"]): string {
  const { item, at } = told;
  const where = `${placeOf(at)}${held ? ", in its hand" : ""}`;
  const uncertain = uncertainWords(told, menu);
  if (item === null && told.is === "never") {
    return `${capital(where)}, not known`;
  }
  return [
    ...(item === null ? [capital(where), "empty"] : [item.name, String(item.count), where]),
    uncertain,
  ]
    .filter((part) => part !== null)
    .join(", ");
}

export function Slots({
  bot,
  told,
  only,
  beside,
  onStage = false,
  large = false,
}: {
  bot: Bot;
  told: BotTold;
  /** The hotbar without the rest. */
  only?: "hotbar";
  /**
   * What says what an item is and how a move goes, where the layout has a place for it beside the grid.
   * Without it that's a box at the slot and a line under the grid.
   */
  beside?: (details: ReactNode, line: ReactNode) => ReactNode;
  /** It lies over the live view: the slots keep a ground of their own. */
  onStage?: boolean;
  /** Larger, as far as all of it still stands in a window that isn't a small one. */
  large?: boolean;
}) {
  const { act } = useWorld();
  const { note } = useAppWindow();
  const { busy } = useSwitches();
  const { world } = useWorld();
  const cannot = useCannotMove(bot, told);
  const grid = useRef<HTMLDivElement>(null);
  const row = useSlots();
  const [reached, setStop] = useState<number>(only === "hotbar" ? bot.held : BAG_FROM);
  const [pointed, setPointed] = useState<number | null>(null);
  const [pinned, setPinned] = useState<number | null>(null);
  /** What went wrong before anything was sent; over once something else happens, and after a while. */
  const [failed, setFailed] = useState<Failed | null>(null);
  /** A move that would take something off the bot, before anything is sent. */
  const [asked, setAsked] = useState<{ from: number; to: number } | null>(null);
  const { slots, menu, move, said } = told;
  const items = slots.map((one) => one.item);
  const hasOffhand = items[OFFHAND] != null;
  // The offhand's cell beside the hotbar goes once it's empty: the Tab key has to come in elsewhere then.
  const stop = only === "hotbar" && reached === OFFHAND && !hasOffhand ? bot.held : reached;
  const rows = only !== "hotbar" ? WHOLE : hasOffhand ? HOTBAR_AND_OFFHAND : HOTBAR_ALONE;
  /** This grid sent the last move, so it says how that ended. */
  const sent = useRef(false);
  useStacks(grid, items, undefined, true);
  const fail = (text: string) => {
    setFailed({ text, after: said?.id ?? null, at: world.life.now });
    if (only === "hotbar") {
      note(text);
    }
  };
  const send = ({ from, to }: { from: number; to: number }) => {
    sent.current = true;
    setAsked(null);
    setFailed(null);
    setPinned(null);
    act({ type: "move-item", bot: bot.name, from, to, rule: busy });
  };
  const moving = useMoving(grid, {
    slots: items,
    can: cannot === null && move === null,
    cannotTake: (from) => cannotTake(world, bot, from),
    cannotPut: (from, to) => cannotPut(world, bot, from, to),
    onTake: () => {
      setPointed(null);
      setPinned(null);
      setFailed(null);
      setAsked(null);
    },
    onPut: (from, to) => {
      // What it wears keeps it alive: taking that off is asked about. An empty offhand has nothing to lose.
      if ([from, to].some((at) => at >= WORN_FROM && items[at] != null)) {
        setFailed(null);
        setPinned(null);
        setAsked({ from, to });
      } else {
        send({ from, to });
      }
    },
    onFail: fail,
  });
  // The hotbar alone has no line of its own: what went wrong is said at the window's foot.
  const lastSaid = useRef(said?.id ?? null);
  useEffect(() => {
    if (said === null || said.id === lastSaid.current) {
      return;
    }
    lastSaid.current = said.id;
    if (only === "hotbar" && sent.current && !said.good) {
      note(said.text);
    }
    sent.current = false;
  }, [said, only, note]);
  const { lifted } = moving;
  const focusOn = (at: number) => {
    setStop(at);
    grid.current?.querySelector<HTMLElement>(`[data-slot-at="${at}"]`)?.focus();
  };
  const lift = (at: number) => {
    setPinned(null);
    setPointed(null);
    setFailed(null);
    setAsked(null);
    moving.lift(at);
    focusOn(at);
  };

  const onKeyDown = (event: KeyboardEvent) => {
    const { key } = event;
    if (["ArrowRight", "ArrowLeft", "ArrowUp", "ArrowDown"].includes(key)) {
      event.preventDefault();
      const next = nextTo(rows, stop, key);
      if (next !== null) {
        focusOn(next);
        moving.over(next);
      }
    } else if (key === "Enter") {
      if (lifted !== null) {
        event.preventDefault();
        moving.put(stop);
      } else if (cannot === null && items[stop] != null) {
        event.preventDefault();
        lift(stop);
      }
    } else if (key === "Escape" && (lifted !== null || pinned !== null)) {
      // Only this: what lies around the grid stays open.
      event.preventDefault();
      event.stopPropagation();
      setPinned(null);
      if (lifted !== null) {
        moving.leave();
        focusOn(lifted);
      }
    }
  };

  // Asked about something that isn't so any more: then there's no question.
  const worn =
    asked === null
      ? undefined
      : [asked.from, asked.to].find((at) => at >= WORN_FROM && items[at] != null);
  const isMoot =
    asked !== null &&
    (cannot !== null || move !== null || worn === undefined || items[asked.from] == null);
  useEffect(() => {
    if (isMoot) {
      setAsked(null);
    }
  }, [isMoot]);
  const wornItem = worn === undefined ? null : (items[worn] ?? null);
  const question =
    asked === null || isMoot || worn === undefined || wornItem === null ? null : (
      <WornQuestion
        key={`${asked.from} ${asked.to}`}
        bot={bot}
        item={wornItem}
        at={worn}
        onYes={() => {
          focusOn(asked.from);
          send(asked);
        }}
        onNo={() => {
          setAsked(null);
          focusOn(asked.from);
        }}
      />
    );
  /** What's marked as on its way, or as what would go. */
  const way = move ?? (question === null ? null : asked);

  const shown = pinned ?? (lifted === null && move === null && question === null ? pointed : null);
  const about = shown === null ? null : (slots[shown] ?? null);
  const details =
    about === null ||
    (about.item === null && about.is !== "never" && about.at < WORN_FROM && beside === undefined)
      ? null
      : about;
  const actions =
    pinned === null ? null : (
      <PinnedActions
        onMove={
          cannot === null && move === null && details?.item != null ? () => lift(pinned) : null
        }
        onClose={() => {
          setPinned(null);
          focusOn(pinned);
        }}
      />
    );

  const cell = (at: number) => (
    <SlotCell
      key={at}
      told={slots[at] ?? { at, item: null, is: "never" }}
      held={at === bot.held}
      menu={menu}
      way={
        way?.from === at ? (move?.waits === true ? "waits" : "from") : way?.to === at ? "to" : null
      }
      pinned={at === pinned}
      lifting={lifted !== null}
      canMove={cannot === null}
      tabStop={at === stop}
      onStage={onStage}
      onReach={() => {
        setStop(at);
        setPointed(at);
      }}
      onPress={() => {
        if (lifted !== null) {
          moving.put(at);
        } else if (items[at] != null) {
          setAsked(null);
          setPinned(at === pinned ? null : at);
          setStop(at);
        }
      }}
    />
  );
  const isOver = failed !== null && world.life.now - failed.at >= SAYS_FOR;
  const line = lineOf({
    bot,
    told,
    lifted,
    failed: isOver ? null : failed,
    cannot,
    // Its buttons say what can be done with it, and beside the grid there's no room for both.
    hints: beside === undefined || pinned === null,
  });
  const anchorOf = (at: number) => grid.current?.querySelector(`[data-cell="${at}"]`) ?? null;
  const status = (
    <p
      role="status"
      data-name="move-line"
      className={cx(
        only === "hotbar"
          ? "sr-only"
          : beside === undefined
            ? "min-h-[2lh] text-note"
            : "text-note",
        line.strong ? "font-semibold" : "text-muted-foreground",
      )}
    >
      {line.text}
    </p>
  );
  return (
    <div
      data-name={only === "hotbar" ? "hotbar" : "inventory-grid"}
      data-last={told.isLast || undefined}
      className={cx(beside !== undefined && "flex flex-wrap items-start gap-5")}
    >
      <div
        className={cx(
          "flex w-full min-w-0 flex-col gap-2",
          large ? "max-w-[27rem]" : beside === undefined ? "max-w-[26rem]" : "max-w-[22.5rem]",
        )}
      >
        {/* biome-ignore lint/a11y/noStaticElementInteractions: only the arrow keys between its buttons */}
        <div
          ref={grid}
          onKeyDown={onKeyDown}
          // Here and not on each slot: a stack that lands under the pointer leaves the slot it came from
          // without the pointer ever leaving that.
          onPointerOver={({ target }) => {
            const its =
              target instanceof Element ? target.closest<HTMLElement>("[data-cell]") : null;
            setPointed(its === null ? null : Number(its.dataset.cell));
          }}
          onPointerLeave={() => setPointed(null)}
          onBlur={({ currentTarget, relatedTarget }) => {
            if (!(relatedTarget instanceof Node) || !currentTarget.contains(relatedTarget)) {
              setPointed(null);
              // The window lost the focus, or a press on its ground: the item stays where it's asked for.
              if (relatedTarget !== null) {
                moving.leave();
              }
            }
          }}
          className="@container flex flex-col gap-2"
        >
          {only === "hotbar" ? null : (
            <>
              <div data-name="worn" className={row}>
                {WORN.map((at) => (at === null ? <span key="gap" aria-hidden="true" /> : cell(at)))}
                <p
                  data-name="slots-used"
                  className="col-span-3 self-center pl-1.5 text-note leading-4 text-muted-foreground"
                >
                  {countWords(told)}
                </p>
              </div>
              <div data-name="bag" className={row}>
                {BAG.flat().map(cell)}
              </div>
            </>
          )}
          <div
            data-name="hotbar-row"
            className={cx(row, "relative", only !== "hotbar" && "rule-t pt-2")}
          >
            {/* Beside the nine and not among them, so nothing there moves as it comes and goes. */}
            {only === "hotbar" && hasOffhand ? (
              <div
                data-name="offhand-beside"
                className={cx(
                  "absolute top-0 right-full mr-2.5 w-[calc((100%-2rem)/9)]",
                  onStage && "rounded-lg bg-stage-panel p-1.5 [translate:0_-0.375rem] box-content",
                )}
              >
                {cell(OFFHAND)}
              </div>
            ) : null}
            {HOTBAR.map(cell)}
          </div>
        </div>
        {beside === undefined ? status : null}
      </div>
      {beside !== undefined ? (
        beside(
          question ??
            (details === null ? null : (
              <div role={pinned === null ? undefined : "status"}>
                <Details told={details} menu={menu} actions={actions} />
              </div>
            )),
          status,
        )
      ) : question !== null && worn !== undefined ? (
        <SlotBox stays anchor={() => anchorOf(asked?.from ?? worn)}>
          {question}
        </SlotBox>
      ) : details === null ? null : (
        <SlotBox stays={pinned !== null} anchor={() => anchorOf(details.at)}>
          <Details told={details} menu={menu} actions={actions} />
        </SlotBox>
      )}
    </div>
  );
}

/** Why a move wasn't sent, when that was, and after which of the moves that were. */
interface Failed {
  text: string;
  after: number | null;
  at: number;
}

/** How full it is, as far as that can be said: a slot that isn't known is never counted. */
function countWords({ slots, quiet, isLast }: BotTold): string | null {
  const main = slots.slice(0, WORN_FROM);
  if (quiet === "never-online" || quiet === "too-old" || quiet === "no-fleet") {
    return null;
  }
  if (isLast) {
    return "Last known";
  }
  if (main.every(({ is }) => is !== "known")) {
    return "Not known right now";
  }
  return main.every(({ is }) => is === "known")
    ? `${main.filter(({ item }) => item !== null).length} of 36 slots used`
    : null;
}

/** The one line under the grid: what's going on with a move, or what one can do. */
function lineOf({
  bot,
  told: { slots, move, said, quiet, menu },
  lifted,
  failed,
  cannot,
  hints,
}: {
  bot: Bot;
  told: BotTold;
  lifted: number | null;
  failed: Failed | null;
  cannot: string | null;
  /** While nothing is going on it says what one can do. */
  hints: boolean;
}): { text: string; strong: boolean } {
  const itemAt = (at: number) => slots[at]?.item ?? null;
  if (move !== null) {
    const item = itemAt(move.from);
    return {
      strong: true,
      text: move.waits
        ? `${item?.name ?? "It"} waits until ${bot.name} is done with its inventory.`
        : `${item === null ? "It is" : isOrAre(item)} on ${item !== null && isOrAre(item).endsWith("are") ? "their" : "its"} way to ${placeOf(move.to)}.`,
    };
  }
  if (lifted !== null) {
    return {
      strong: true,
      text: `Where should ${itemAt(lifted)?.name ?? "it"} go? Press a slot, or go there with the arrows and press Enter. Escape leaves it.`,
    };
  }
  if (failed !== null && failed.after === (said?.id ?? null)) {
    return { strong: true, text: failed.text };
  }
  if (said !== null) {
    return { strong: true, text: said.text };
  }
  if (cannot !== null) {
    return { strong: false, text: quiet === "never-online" ? "" : cannot };
  }
  if (menu === "open") {
    return {
      strong: false,
      text: "Its armor and offhand aren't known while it has a menu open.",
    };
  }
  return {
    strong: false,
    text: hints ? "Drag an item to move it. Click an item to keep its description open." : "",
  };
}

/** The slot itself, which stays while its stack comes and goes. The one in the bot's hand has the accent. */
function SlotCell({
  told,
  held,
  menu,
  way,
  pinned,
  lifting,
  canMove,
  tabStop,
  onStage,
  onReach,
  onPress,
}: {
  told: Told;
  held: boolean;
  menu: BotTold["menu"];
  /** What's in it is on its way elsewhere, or waits to be, or it's where something is on its way to. */
  way: "from" | "waits" | "to" | null;
  pinned: boolean;
  /** An item waits for its goal: every slot can be pressed. */
  lifting: boolean;
  canMove: boolean;
  tabStop: boolean;
  onStage: boolean;
  onReach: () => void;
  onPress: () => void;
}) {
  const { at, item, is } = told;
  const isIdle = item === null && !lifting;
  return (
    <span
      data-cell={at}
      data-known={is}
      data-way={way === "waits" ? "from" : (way ?? undefined)}
      className="group/cell relative block aspect-square"
    >
      <button
        type="button"
        data-name="item-slot"
        data-slot-at={at}
        tabIndex={tabStop ? 0 : -1}
        aria-label={slotWords(told, held, menu)}
        aria-pressed={item === null ? undefined : pinned}
        // An empty slot can be reached, so an item can be brought there; pressed, it has nothing to say.
        aria-disabled={isIdle}
        onClick={onPress}
        onFocus={onReach}
        className={cx(
          "absolute inset-0 motion-fade",
          item === null && !onStage ? "surface-slot-empty" : "surface-slot",
          is === "never" && "border-dashed",
          isIdle ? "cursor-default" : "hover:bg-accent aria-pressed:bg-accent",
          item !== null && canMove && "cursor-grab",
          "group-data-[goal=yes]/cell:bg-here group-data-[goal=yes]/cell:border-foreground",
          // The goal of a move that's sent looks as it did under the hand, until it's there.
          way === "to" && "border-foreground! bg-here!",
          held && "border-2 border-primary",
        )}
      >
        {at === OFFHAND && item === null ? (
          // As in the game, the hand it doesn't use shows a shield while it's empty.
          <ShieldIcon
            aria-hidden
            className="absolute inset-0 m-auto size-1/2 text-muted-foreground opacity-80"
          />
        ) : is === "never" ? (
          <span
            aria-hidden="true"
            className="absolute inset-0 m-auto size-1.5 rounded-full bg-muted-foreground opacity-60"
          />
        ) : null}
        {item === null ? null : <Stack key={item.name} item={item} faded={is === "faded"} />}
        {way === "from" || way === "waits" ? <OnItsWay waits={way === "waits"} /> : null}
      </button>
    </span>
  );
}

/** The mark on an item that still lies where it was, and is to go elsewhere. */
function OnItsWay({ waits }: { waits: boolean }) {
  const Icon = waits ? HourglassIcon : ArrowRightIcon;
  return (
    <span
      data-name="on-its-way"
      aria-hidden="true"
      className="absolute -top-1 -left-1 z-[3] inline-flex size-4 items-center justify-center rounded-full bg-primary text-primary-foreground"
    >
      <Icon className="size-2.5" strokeWidth={3} />
    </span>
  );
}

/** What lies in a slot: its picture, how many, and how worn it is. */
function Stack({ item, faded }: { item: Item; faded: boolean }) {
  const leaving = useStackLeaving(item.name);
  const { uses } = item;
  return (
    <span
      ref={leaving}
      data-stack={item.name}
      className="absolute inset-0 flex touch-none items-center justify-center rounded-md"
    >
      {/* Only the picture fades: how many there were stays readable. */}
      <span className={cx("contents", faded && "[&>*]:opacity-45")}>
        <ItemIcon item={item} className="size-3/5" />
      </span>
      {item.count === 1 ? null : (
        <span className="absolute right-0.5 bottom-0 font-mono text-tiny leading-3.5 font-semibold text-rimmed">
          <Rolling value={item.count} own={false} format={(many) => String(Math.round(many))} />
        </span>
      )}
      {uses === undefined || uses.left === uses.most ? null : (
        <Wear share={uses.left / uses.most} faded={faded} />
      )}
    </span>
  );
}

/** How much of it is left, as a bar at the slot's foot: green, then yellow, then red, as in the game. */
function Wear({ share, faded }: { share: number; faded: boolean }) {
  const colour = share > 0.5 ? "bg-success" : share > 0.2 ? "bg-warning" : "bg-destructive";
  return (
    <span
      data-name="wear"
      aria-hidden="true"
      className={cx(
        "absolute inset-x-[12%] bottom-[9%] h-[3px] overflow-hidden rounded-full bg-wear",
        faded && "opacity-45",
      )}
    >
      <span
        className={cx("block h-full rounded-full", colour)}
        style={{ width: `${Math.max(6, share * 100)}%` }}
      />
    </span>
  );
}
