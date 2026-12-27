// What the bot carries: 27 slots, the hotbar's nine set apart under them, and what it wears. A slot
// with something in it is a button: hovering or focusing it names the item, a click keeps it named in
// the line below. The arrow keys move between them, so the grid is one stop for the Tab key. A stack that
// comes in is seen coming, one that's gone is seen leaving, and one can be dragged to another slot.
import { type KeyboardEvent, useRef, useState } from "react";
import { useControls } from "../../frame/rights";
import { useTip } from "../../frame/window";
import { ItemIcon } from "../icons";
import { Rolling } from "../motion/Rolling";
import { useStackLeaving, useStacks } from "../motion/useStacks";
import { useTextures } from "../pictures/Pixels";
import { cx, Panel } from "../ui";
import { wasAsked } from "../world/change";
import type { Bot, Item } from "../world/types";
import { useWorld } from "../world/world";
import { NEVER_ONLINE } from "./state";

const WORN = ["Head", "Chest", "Legs", "Feet", "Offhand"];

export interface Slot {
  /** Its number on the whole panel: the hotbar's 0 to 8, then the 27, then what's worn. */
  at: number;
  /** Where it is, in words. */
  place: string;
  item: Item | null;
}

export function Inventory({ bot: given }: { bot: Bot }) {
  const never = given.unseen === true;
  const bot = never
    ? { ...given, slots: given.slots.map(() => null), worn: given.worn.map(() => null) }
    : given;
  const slots: Slot[] = [
    ...bot.slots.map((item, at) => ({
      at,
      place: at < 9 ? `hotbar ${at + 1}${at === bot.held ? ", held" : ""}` : `slot ${at - 8}`,
      item,
    })),
    ...bot.worn.map((item, index) => ({ at: 36 + index, place: WORN[index] ?? "", item })),
  ];
  const hotbar = slots.slice(0, 9);
  const bag = slots.slice(9, 36);
  const worn = slots.slice(36);
  const [picked, setPicked] = useState<number | null>(null);
  const named = slots.find((slot) => slot.at === picked) ?? null;
  const used = bot.slots.filter((item) => item !== null).length;
  const grid = useRef<HTMLDivElement>(null);
  const row = useSlots();
  const { world, act } = useWorld();
  const own = wasAsked(world, [bot]);
  const controls = useControls()(bot);
  useStacks(grid, bot.slots, (from, to) => {
    if (controls && from < bot.slots.length && to < bot.slots.length) {
      act({ type: "move-stack", bot: bot.name, from, to });
    }
  });
  // The order on the screen: what's worn, the bag, the hotbar.
  const order = [...worn, ...bag, ...hotbar].filter((slot) => slot.item !== null);
  const [stop, setStop] = useState<number | null>(null);
  const tabStop = order.some((slot) => slot.at === stop) ? stop : (order[0]?.at ?? null);

  const onKeyDown = (event: KeyboardEvent) => {
    const now = order.findIndex((slot) => slot.at === tabStop);
    const step =
      event.key === "ArrowRight" || event.key === "ArrowDown"
        ? 1
        : event.key === "ArrowLeft" || event.key === "ArrowUp"
          ? -1
          : 0;
    const next = order[now + step];
    if (step === 0) {
      return;
    }
    event.preventDefault();
    if (next !== undefined) {
      setStop(next.at);
      grid.current?.querySelector<HTMLElement>(`[data-slot-at="${next.at}"]`)?.focus();
    }
  };
  const cell = (slot: Slot) => (
    <SlotCell
      key={slot.at}
      slot={slot}
      own={own}
      held={slot.at === bot.held}
      picked={slot.at === picked}
      tabStop={slot.at === tabStop}
      onFocus={() => setStop(slot.at)}
      onPick={() => setPicked(slot.at === picked ? null : slot.at)}
    />
  );
  return (
    <Panel
      name="inventory"
      title="Inventory"
      aside={
        never ? null : (
          <span className="text-note text-muted-foreground">{used} of 36 slots used</span>
        )
      }
    >
      {/* biome-ignore lint/a11y/noStaticElementInteractions: only the arrow keys between its buttons */}
      <div
        ref={grid}
        onKeyDown={onKeyDown}
        className="@container flex max-w-[26rem] flex-col gap-2"
      >
        <div className={row}>{worn.map(cell)}</div>
        <div className={row}>{bag.map(cell)}</div>
        <div className={cx(row, "rule-t pt-2")}>{hotbar.map(cell)}</div>
      </div>
      <p className="mt-2 min-h-5 text-note text-muted-foreground">
        {never ? (
          NEVER_ONLINE
        ) : named === null || named.item === null ? (
          "Pick a slot to see what's in it."
        ) : (
          <>
            <span className="font-semibold text-foreground">
              {named.item.name} × {named.item.count}
            </span>
            {`, ${named.place.toLowerCase()}. ${named.item.about}.`}
          </>
        )}
      </p>
    </Panel>
  );
}

/**
 * Nine slots beside each other. A texture has its size in whole pixels, so there a slot is never smaller
 * than one with its frame, and the gaps give way first.
 */
export const useSlots = (): string =>
  useTextures()
    ? "grid grid-cols-9 gap-[clamp(0px,calc((100cqi-9*(var(--pixel)*16+2px))/8),4px)]"
    : "grid grid-cols-9 gap-1";

/** The slot itself, which stays while its stack comes and goes. The held one has the accent's frame. */
const CELL = "relative block aspect-square";

export function SlotCell({
  slot,
  own = false,
  held,
  picked,
  tabStop,
  onFocus,
  onPick,
}: {
  slot: Slot;
  /** Whether what's in it now came of something the person did: then its number counts. */
  own?: boolean;
  held: boolean;
  picked: boolean;
  tabStop: boolean;
  onFocus: () => void;
  onPick: () => void;
}) {
  const tip = useTip();
  const { item } = slot;
  const frame = held && "border-2 border-primary";
  if (item === null) {
    return (
      <span
        data-cell={slot.at}
        data-name="item-slot"
        className={cx(CELL, frame, "surface-slot-empty")}
      />
    );
  }
  const { onFocus: showName, ...hover } = tip(`${item.name} × ${item.count}`, "top");
  return (
    <span data-cell={slot.at} className={CELL}>
      <button
        type="button"
        data-name="item-slot"
        data-slot-at={slot.at}
        tabIndex={tabStop ? 0 : -1}
        aria-label={`${item.name}, ${item.count}, ${slot.place}`}
        aria-pressed={picked}
        onClick={onPick}
        onFocus={(event) => {
          onFocus();
          showName(event);
        }}
        {...hover}
        className={cx(
          "absolute inset-0 surface-slot motion-fade hover:bg-accent aria-pressed:bg-accent",
          frame,
        )}
      >
        <Stack key={item.name} item={item} own={own} />
      </button>
    </span>
  );
}

/** What lies in a slot. */
function Stack({ item, own }: { item: Item; own: boolean }) {
  const leaving = useStackLeaving(item.name);
  return (
    <span
      ref={leaving}
      data-stack={item.name}
      className="absolute inset-0 flex touch-none items-center justify-center rounded-md"
    >
      <ItemIcon item={item} className="size-3/5" />
      {item.count === 1 ? null : (
        <span className={cx(COUNT, "text-tiny leading-3.5")}>
          <Rolling value={item.count} own={own} format={(count) => String(Math.round(count))} />
        </span>
      )}
    </span>
  );
}

/** How many, in the slot's corner. Over a picture, a drawing too, a number needs an edge of its own. */
const COUNT = "absolute right-0.5 bottom-0 font-mono font-semibold text-rimmed";

/**
 * One slot standing alone, as the picture of something: the same as the grid's, in the grid's size or
 * large. It's no button and says nothing by itself; what stands beside it does.
 */
export function ItemSlot({ item, big = false }: { item: Item | null; big?: boolean }) {
  return (
    <span
      data-name="lone-slot"
      aria-hidden="true"
      className={cx(
        "relative inline-flex shrink-0 items-center justify-center",
        item === null ? "surface-slot-empty" : "surface-slot",
        big
          ? "size-[max(3.75rem,calc(var(--pixel-big)*16+10px))]"
          : "size-[max(2.25rem,calc(var(--pixel)*16+4px))]",
      )}
    >
      {item === null ? null : <ItemIcon item={item} big={big} className="size-3/5" />}
      {item === null || item.count === 1 ? null : (
        <span className={cx(COUNT, big ? "right-1 bottom-0.5 text-xs" : "text-tiny leading-3.5")}>
          {item.count}
        </span>
      )}
    </span>
  );
}
