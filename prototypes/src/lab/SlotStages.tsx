// Ten slots of the inventory, for a stack that comes in and for one that changes its slot. In the second
// one a stack can also be taken with the mouse.
import { useEffect, useRef, useState } from "react";
import { SlotCell } from "../shared/bot/Inventory";
import { BotTile, HeadsContext } from "../shared/icons";
import { useStacks } from "../shared/motion/useStacks";
import { cx } from "../shared/ui";
import { made } from "../shared/world/items";
import type { Item } from "../shared/world/types";
import type { StageProps } from "./stage";

type Slots = readonly (Item | null)[];

function Slots({
  slots,
  withBot = false,
  onMove,
}: {
  slots: Slots;
  /** The bot stands beside them: what it picks up comes from it. */
  withBot?: boolean;
  onMove?: (from: number, to: number) => void;
}) {
  const grid = useRef<HTMLDivElement>(null);
  useStacks(grid, slots, onMove);
  return (
    <div className="flex h-full items-center justify-center gap-8 p-4">
      {withBot ? (
        <HeadsContext value={true}>
          <BotTile name="BerryBot" colour={1} size="lg" />
        </HeadsContext>
      ) : null}
      <div ref={grid} className="grid w-60 grid-cols-5 gap-1">
        {slots.map((item, at) => (
          <SlotCell
            // biome-ignore lint/suspicious/noArrayIndexKey: a slot is its place
            key={at}
            slot={{ at, place: `slot ${at + 1}`, item }}
            held={false}
            picked={false}
            tabStop={false}
            onFocus={() => {}}
            onPick={() => {}}
          />
        ))}
      </div>
    </div>
  );
}

const LYING: Slots = [
  made("Sweet berries", 64),
  made("Sweet berries", 30),
  made("Bread", 8),
  null,
  null,
  made("Iron ingot", 22),
  null,
  null,
  null,
  made("Stone", 64),
];
/** Where the new one goes. */
const FREE = 7;

export function PickUpStage({ there }: StageProps) {
  const slots = LYING.map((item, at) => (at === FREE && there ? made("Diamond", 3) : item));
  return <Slots withBot slots={slots} />;
}

const DIAMONDS: Slots = LYING.map((item, at) => (at === 3 ? made("Diamond", 3) : item));
/** Where they go and come back to. */
const THERE = 6;
const HERE = 3;

function moved(slots: Slots, from: number, to: number): Slots {
  const [one, other] = [slots[from] ?? null, slots[to] ?? null];
  return slots.map((item, at) => (at === from ? other : at === to ? one : item));
}

export function MoveStage({ there }: StageProps) {
  const [slots, setSlots] = useState(DIAMONDS);
  const before = useRef(there);
  useEffect(() => {
    if (before.current === there) {
      return;
    }
    before.current = there;
    setSlots((now) => {
      const from = now.findIndex((item) => item?.name === "Diamond");
      return moved(now, from, there ? THERE : HERE);
    });
  }, [there]);
  return (
    <div className={cx("h-full")}>
      <Slots slots={slots} onMove={(from, to) => setSlots((now) => moved(now, from, to))} />
    </div>
  );
}
