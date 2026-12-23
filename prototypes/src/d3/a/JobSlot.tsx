// A job's picture (D3-5): an item in one of the inventory's own slots, the one the job declares.
import { ItemSlot } from "../../shared/bot/Inventory";
import { itemLook } from "../../shared/world/items";
import type { Bot, JobId } from "../../shared/world/types";
import type { JobSetup } from "../own";
import { jobInfo } from "./declared";

/** An item by its name, in a slot; `kinds` in its corner, where there are several. */
export function PictureSlot({ item, kinds = 1 }: { item: string; kinds?: number }) {
  return (
    <span data-name="job-picture" className="inline-flex shrink-0">
      <ItemSlot big item={{ ...itemLook(item), count: Math.max(1, kinds), about: "" }} />
    </span>
  );
}

/** The picture of `job` as `setup` has it, for `bot`. */
export function JobSlot({ bot, setup, job }: { bot: Bot; setup: JobSetup; job: JobId }) {
  const { item, kinds } = jobInfo(job).picture(setup, bot.slots[bot.held]?.name ?? null);
  return <PictureSlot item={item} kinds={kinds} />;
}
