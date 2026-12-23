// What the bot carries: 27 slots, the hotbar's nine set apart under them, and what it wears. A slot
// with something in it is a button: hovering or focusing it names the item, a click keeps it named in
// the line below. The arrow keys move between them, so the grid is one stop for the Tab key.
import { type KeyboardEvent, useRef, useState } from "react";
import { useTip } from "../../frame/window";
import { ItemIcon } from "../icons";
import { cx, Panel } from "../ui";
import type { Bot, Item } from "../world/types";

const WORN = ["Head", "Chest", "Legs", "Feet", "Offhand"];

interface Slot {
  /** Its number on the whole panel: the hotbar's 0 to 8, then the 27, then what's worn. */
  at: number;
  /** Where it is, in words. */
  place: string;
  item: Item | null;
}

export function Inventory({ bot }: { bot: Bot }) {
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
      aside={<span className="text-[0.8rem] text-muted-foreground">{used} of 36 slots used</span>}
    >
      {/* biome-ignore lint/a11y/noStaticElementInteractions: only the arrow keys between its buttons */}
      <div ref={grid} onKeyDown={onKeyDown} className="flex max-w-[26rem] flex-col gap-2">
        <div className="grid grid-cols-9 gap-1">{worn.map(cell)}</div>
        <div className="grid grid-cols-9 gap-1">{bag.map(cell)}</div>
        <div className="grid grid-cols-9 gap-1 border-t pt-2">{hotbar.map(cell)}</div>
      </div>
      <p className="mt-2 min-h-5 text-[0.8rem] text-muted-foreground">
        {named === null || named.item === null ? (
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

const CELL = "relative flex aspect-square items-center justify-center rounded-md border";

function SlotCell({
  slot,
  held,
  picked,
  tabStop,
  onFocus,
  onPick,
}: {
  slot: Slot;
  held: boolean;
  picked: boolean;
  tabStop: boolean;
  onFocus: () => void;
  onPick: () => void;
}) {
  const tip = useTip();
  const { item } = slot;
  if (item === null) {
    return (
      <span
        data-name="item-slot"
        className={cx(CELL, held ? "border-2 border-primary" : "bg-muted/50")}
      />
    );
  }
  const { onFocus: showName, ...hover } = tip(`${item.name} × ${item.count}`, "top");
  return (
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
        CELL,
        "bg-muted hover:bg-accent aria-pressed:bg-accent",
        held ? "border-2 border-primary" : null,
      )}
    >
      <ItemIcon name={item.icon} className="size-3/5" />
      {item.count === 1 ? null : (
        <span className="absolute right-0.5 bottom-0 font-mono text-[0.625rem] leading-3.5 font-semibold">
          {item.count}
        </span>
      )}
    </button>
  );
}
