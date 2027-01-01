// The Live card's list of slots, and when the card next changes by itself (Plan.md P18.7), from what
// the page knows (api/liveFacts.ts). Pure.
//
// The five slots a container hides (the armor and the offhand) and every slot with an item have a row
// of their own. The rest, empty or never known, is told in runs: consecutive slots that stand the
// same are one row.
import {
  FADE_AFTER_MS,
  FIRST_SLOT,
  isFaded,
  isLastKnown,
  type KnownFacts,
  LAST_SLOT,
  type SlotFacts,
} from "../../api/liveFacts";

/** One row: the slots from `first` to `last`, which all stand as `slot` says; null: never known. */
export interface SlotRow {
  readonly first: number;
  readonly last: number;
  readonly slot: SlotFacts | null;
}

/** The first slot of the main rows. */
const MAIN = 9;
/** The hotbar's last slot. */
const LAST_HOTBAR = 44;

/** What each of `slots` holds, all 41 in order. */
export function slotRows(slots: ReadonlyMap<number, SlotFacts>): SlotRow[] {
  const rows: SlotRow[] = [];
  for (let number = FIRST_SLOT; number <= LAST_SLOT; number += 1) {
    const slot = slots.get(number) ?? null;
    const before = rows.at(-1);
    if (before !== undefined && joins(before, number, slot)) {
      rows[rows.length - 1] = { ...before, last: number };
    } else {
      rows.push({ first: number, last: number, slot });
    }
  }
  return rows;
}

/** Whether slot `number` stands as the row before it, both without an item in the main rows. */
function joins(before: SlotRow, number: number, slot: SlotFacts | null): boolean {
  if (before.first < MAIN || number > LAST_HOTBAR || before.slot?.last || slot?.last) {
    return false;
  }
  return before.slot === null || slot === null
    ? before.slot === slot
    : before.slot.unknownSince === slot.unknownSince;
}

/** In how many milliseconds after `now` the next slot fades; infinity when none will. */
export function nextFade(slots: ReadonlyMap<number, SlotFacts>, now: number): number {
  const waits = [...slots.values()]
    .filter((slot) => slot.unknownSince !== null && !isFaded(slot, now))
    .map((slot) => (slot.unknownSince ?? now) + FADE_AFTER_MS + 1 - now);
  return Math.min(...waits);
}

/**
 * In how many milliseconds after `now` the card next shows something else by itself: a slot fades,
 * or `known` is only the last known state from then. Infinity when neither comes.
 */
export function nextChange(known: KnownFacts, now: number): number {
  const { slots, leaseEnds } = known;
  const runsOut =
    leaseEnds === null || isLastKnown(known, now) ? Number.POSITIVE_INFINITY : leaseEnds - now;
  return Math.min(nextFade(slots, now), runsOut);
}
