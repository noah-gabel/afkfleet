// Below the motions, still: the inventory's slot in the look that's on, as it is in the grid and standing
// alone, small and large.
import { ItemSlot, SlotCell } from "../shared/bot/Inventory";
import { made } from "../shared/world/items";
import type { Item } from "../shared/world/types";

const GRID: readonly (Item | null)[] = [
  made("Sweet berries", 64),
  made("Diamond pickaxe", 1),
  made("Bread", 12),
  made("Stone", 64),
  made("Diamond", 3),
  null,
  null,
];
const ALONE: readonly (Item | null)[] = [
  made("Sweet berries", 1),
  made("Diamond", 3),
  made("Stone", 64),
  null,
];

export function SlotShow() {
  return (
    <section data-name="lab-slots" aria-label="Inventory slots" className="flex flex-col gap-2">
      <div className="flex flex-wrap items-center gap-x-4 gap-y-1">
        <h2 className="type-section">An inventory slot</h2>
        <p className="text-note text-muted-foreground">
          In the grid, the third one held, and standing alone in its two sizes.
        </p>
      </div>
      <div className="flex flex-wrap items-center gap-x-10 gap-y-4 surface-card p-4">
        <div className="grid w-80 grid-cols-7 gap-1">
          {GRID.map((item, at) => (
            <SlotCell
              // biome-ignore lint/suspicious/noArrayIndexKey: a slot is its place
              key={at}
              slot={{ at, place: `slot ${at + 1}`, item }}
              held={at === 2}
              picked={false}
              tabStop={at === 0}
              onFocus={() => {}}
              onPick={() => {}}
            />
          ))}
        </div>
        {[false, true].map((big) => (
          <div key={String(big)} className="flex items-center gap-3">
            {ALONE.map((item) => (
              <ItemSlot key={item?.name ?? "empty"} item={item} big={big} />
            ))}
          </div>
        ))}
      </div>
    </section>
  );
}
