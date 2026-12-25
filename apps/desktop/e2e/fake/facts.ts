// A bot's live facts in the e2e fake (Plan.md P18.7; ADR-0063; docs/ui-contract.md, "A bot's live
// facts"): what the fake knows of a bot, what its watch answers of it, and what a `bot_facts` event
// makes of it, so a spec's pushed event and the next renewal of the page's watch say the same.
import type { BotFacts } from "@afkfleet/ui/generated/BotFacts";
import type { BotFactsSlot } from "@afkfleet/ui/generated/BotFactsSlot";
import type { FactsPart } from "@afkfleet/ui/generated/FactsPart";
import type { WatchStatus } from "@afkfleet/ui/generated/WatchStatus";

import { PAPER, POTION, SWORD } from "./screen";

/** What the fake knows of a bot's live facts, and whether its agent can send them. */
export interface LiveFacts {
  readonly status: WatchStatus;
  readonly facts: BotFacts;
}

/** The parts of a bot's facts, in the order an answer names them. */
const PARTS: readonly FactsPart[] = ["vitals", "place", "inventory"];

/** The slots a server says nothing of while the bot has a container open. */
const HIDDEN: readonly number[] = [5, 6, 7, 8, 45];

/** A container opened: the armor and the offhand aren't known. */
export const CONTAINER_OPENS: BotFacts = {
  slots: HIDDEN.map((slot) => ({ slot, unknown: true })),
};

/** The slots with an item in `IN_A_WORLD`. */
const HELD: readonly BotFactsSlot[] = [
  {
    slot: 5,
    item: {
      id: "minecraft:diamond_helmet",
      count: 1,
      name: "Diamond Helmet",
      lore: [],
      enchantments: [{ id: "minecraft:respiration", level: 3 }],
      stored_enchantments: [],
      durability: 300,
    },
    max_durability: 363,
  },
  { slot: 9, item: PAPER },
  { slot: 20, item: POTION },
  { slot: 36, item: SWORD, max_durability: 1561 },
];

/** A bot in a world, everything known: a helmet on, a sword in its hand, paper and a potion. */
export const IN_A_WORLD: LiveFacts = {
  status: "watching",
  facts: {
    vitals: { health: 13.5, max_health: 20, food: 17 },
    place: { x: 12.5, y: 64, z: -300.2, yaw: 90, pitch: 0, dimension: "minecraft:overworld" },
    held: 0,
    slots: Array.from(
      { length: 41 },
      (_, n) => HELD.find((one) => one.slot === n + 5) ?? { slot: n + 5 },
    ),
  },
};

/** What a watch of `parts` answers of `facts`. */
export function asked(facts: BotFacts, parts: readonly FactsPart[]): BotFacts {
  const { vitals, place, held, slots } = facts;
  const answer: BotFacts = {
    ...(parts.includes("vitals") && vitals !== undefined ? { vitals } : {}),
    ...(parts.includes("place") && place !== undefined ? { place } : {}),
    ...(parts.includes("inventory") && held !== undefined ? { held } : {}),
    ...(parts.includes("inventory") && slots !== undefined ? { slots } : {}),
  };
  const known = { vitals: answer.vitals, place: answer.place, inventory: answer.slots };
  const forgotten = PARTS.filter((part) => parts.includes(part) && known[part] === undefined);
  return forgotten.length === 0 ? answer : { forgotten, ...answer };
}

/** `facts` after an event that carries `told`: what it forgets first, then its values. */
export function after(facts: BotFacts, told: BotFacts): BotFacts {
  const forgotten = told.forgotten ?? [];
  const left = asked(
    facts,
    PARTS.filter((part) => !forgotten.includes(part)),
  );
  const { forgotten: _, ...values } = told;
  const slots = new Map((left.slots ?? []).map((slot) => [slot.slot, slot]));
  for (const slot of told.slots ?? []) {
    slots.set(slot.slot, slot);
  }
  const { forgotten: __, ...kept } = left;
  return { ...kept, ...values, ...(slots.size === 0 ? {} : { slots: [...slots.values()] }) };
}
