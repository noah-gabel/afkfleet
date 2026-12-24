import { describe, expect, it } from "vitest";

import type { SlotFacts } from "../../api/liveFacts";
import { item } from "../../test/facts";
import { nextFade, type SlotRow, slotRows } from "./liveSlots";

const T0 = 1_800_000_000_000;
const EMPTY: SlotFacts = { last: null, unknownSince: null };
const HELMET: SlotFacts = { last: { item: item("minecraft:diamond_helmet") }, unknownSince: null };

/** Slots `first` to `last`, each as `slot`. */
function run(first: number, last: number, slot: SlotFacts): [number, SlotFacts][] {
  return Array.from({ length: last - first + 1 }, (_, n) => [first + n, slot]);
}

/** Each row's slots, as `first–last` or one number. */
function numbers(rows: readonly SlotRow[]): string[] {
  return rows.map(({ first, last }) => (first === last ? `${first}` : `${first}–${last}`));
}

describe("the rows", () => {
  it("name every slot once, with the armor and the offhand each on its own", () => {
    const rows = slotRows(new Map(run(5, 45, EMPTY)));

    expect(numbers(rows)).toEqual(["5", "6", "7", "8", "9–44", "45"]);
    expect(rows.every((row) => row.slot === EMPTY)).toBe(true);
  });

  it("are there while nothing is known, as never known", () => {
    const rows = slotRows(new Map());

    expect(numbers(rows)).toEqual(["5", "6", "7", "8", "9–44", "45"]);
    expect(rows.every((row) => row.slot === null)).toBe(true);
  });

  it("give every slot with an item its own, and part empty slots from never known ones", () => {
    const slots = new Map([...run(5, 20, EMPTY), ...run(22, 40, EMPTY), [36, HELMET] as const]);

    const rows = slotRows(slots);

    expect(numbers(rows)).toEqual([
      "5",
      "6",
      "7",
      "8",
      "9–20",
      "21",
      "22–35",
      "36",
      "37–40",
      "41–44",
      "45",
    ]);
    expect(rows.find((row) => row.first === 21)?.slot).toBeNull();
    expect(rows.find((row) => row.first === 36)?.slot).toBe(HELMET);
  });

  it("part the slots last known as empty from the empty ones, by since when", () => {
    const lost = (at: number): SlotFacts => ({ last: null, unknownSince: at });
    const slots = new Map([
      ...run(9, 11, EMPTY),
      ...run(12, 14, lost(T0)),
      ...run(15, 44, lost(T0 + 1)),
    ]);

    expect(numbers(slotRows(slots)).slice(4, -1)).toEqual(["9–11", "12–14", "15–44"]);
  });
});

describe("the next fade", () => {
  it("is just past 10 seconds after the slot that stopped being known first", () => {
    const slots = new Map([
      ...run(5, 6, EMPTY),
      [7, { last: null, unknownSince: T0 + 500 }] as const,
      [8, { last: null, unknownSince: T0 + 200 }] as const,
    ]);

    expect(nextFade(slots, T0 + 1200)).toBe(9001);
  });

  it("never comes for a slot that's known, or faded already", () => {
    const slots = new Map([[5, HELMET] as const, [6, { last: null, unknownSince: T0 }] as const]);

    expect(nextFade(slots, T0 + 10_001)).toBe(Number.POSITIVE_INFINITY);
  });
});
