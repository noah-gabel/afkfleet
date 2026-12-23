// The items an item window offers: ordinary names, a placeholder picture and what the fake shop pays
// for one. A name is an item's identity here, as it is in the bots' slots.
import type { ItemIconName } from "../itemDrawings";
import type { Item } from "./types";

export interface KnownItem {
  name: string;
  icon: ItemIconName;
  /** What the shop pays for one. */
  price: number;
  /** Whether it's a block, which a bot can mine and place. */
  block: boolean;
}

const item = (name: string, icon: ItemIconName, price: number): KnownItem => ({
  name,
  icon,
  price,
  block: false,
});
const block = (name: string, icon: ItemIconName, price: number): KnownItem => ({
  ...item(name, icon, price),
  block: true,
});

export const ITEMS: readonly KnownItem[] = [
  item("Sweet berries", "berry", 650),
  item("Glow berries", "glowberry", 700),
  item("Apple", "apple", 300),
  item("Bread", "bread", 250),
  item("Melon slice", "melon", 90),
  item("Carrot", "carrot", 110),
  item("Potato", "potato", 110),
  item("Wheat", "wheat", 120),
  item("Wheat seeds", "seeds", 15),
  item("Sugar cane", "cane", 140),
  item("Bamboo", "bamboo", 40),
  item("Kelp", "kelp", 45),
  item("Cocoa beans", "cocoa", 160),
  item("Honey bottle", "honey", 900),
  item("Egg", "egg", 60),
  item("Feather", "feather", 80),
  item("Leather", "leather", 220),
  item("String", "string", 70),
  item("Bone", "bone", 75),
  item("Gunpowder", "powder", 240),
  item("Ender pearl", "pearl", 480),
  item("Slimeball", "slime", 350),
  item("Rotten flesh", "flesh", 20),
  item("Arrow", "arrow", 30),
  item("Coal", "coal", 120),
  item("Iron ingot", "bar", 900),
  item("Gold ingot", "goldbar", 1_400),
  item("Copper ingot", "copperbar", 260),
  item("Diamond", "diamond", 9_000),
  item("Emerald", "emerald", 7_000),
  item("Redstone", "redstone", 130),
  item("Lapis lazuli", "lapis", 140),
  item("Quartz", "quartz", 190),
  item("Amethyst shard", "amethyst", 310),
  item("Paper", "paper", 90),
  item("Book", "book", 400),
  item("Torch", "torch", 35),
  block("Stone", "stone", 150),
  block("Cobblestone", "cobble", 60),
  block("Dirt", "dirt", 10),
  block("Sand", "sand", 50),
  block("Gravel", "gravel", 45),
  block("Oak log", "log", 180),
  block("Oak planks", "planks", 45),
  block("Glass", "glass", 90),
  block("Obsidian", "obsidian", 1_200),
  block("Pumpkin", "pumpkin", 260),
  block("Cactus", "cactus", 130),
  block("Coal ore", "coalore", 200),
  block("Iron ore", "ironore", 500),
  block("Gold ore", "goldore", 800),
  block("Diamond ore", "diamondore", 5_000),
];

/** What the prototype knows about the item `name`; null for what only a bot's slots hold. */
export function knownItem(name: string): KnownItem | null {
  return ITEMS.find((one) => one.name === name) ?? null;
}

/** What a bot holds or gets and no item window offers. */
const OTHERS: Readonly<Record<string, ItemIconName>> = {
  "Diamond pickaxe": "pickaxe",
  "Iron axe": "axe",
  "Star shard": "star",
};

/** How the item `name` looks, whatever is known of it. */
export function itemLook(name: string): { name: string; icon: ItemIconName } {
  return { name, icon: knownItem(name)?.icon ?? OTHERS[name] ?? "paper" };
}

/** What the shop pays for one `name`. */
export function priceOf(name: string): number {
  return knownItem(name)?.price ?? 100;
}

/** What a bot can eat, the best first. */
export const FOOD: readonly string[] = ["Bread", "Apple", "Carrot", "Potato", "Melon slice"];

const STACK = 64;

/** How many `name` lie in `slots`. */
export function countOf(slots: readonly (Item | null)[], name: string): number {
  return slots.reduce((sum, slot) => sum + (slot?.name === name ? slot.count : 0), 0);
}

/** `slots` without `many` of `name`, the fullest rows' last ones first. */
export function without(
  slots: readonly (Item | null)[],
  name: string,
  many: number,
): (Item | null)[] {
  let left = many;
  return slots
    .toReversed()
    .map((slot) => {
      if (slot === null || slot.name !== name || left <= 0) {
        return slot;
      }
      const taken = Math.min(left, slot.count);
      left -= taken;
      return taken === slot.count ? null : { ...slot, count: slot.count - taken };
    })
    .toReversed();
}

/** `slots` with `many` of `name` more, and how many didn't fit. */
export function withMore(
  slots: readonly (Item | null)[],
  name: string,
  many: number,
): { slots: (Item | null)[]; over: number } {
  const next = [...slots];
  let left = many;
  for (const [at, slot] of next.entries()) {
    if (left > 0 && slot?.name === name && slot.count < STACK) {
      const added = Math.min(left, STACK - slot.count);
      next[at] = { ...slot, count: slot.count + added };
      left -= added;
    }
  }
  // The bag first, so a farm doesn't fill the hotbar.
  for (const at of [...next.keys()].slice(9).concat([...next.keys()].slice(0, 9))) {
    if (left > 0 && next[at] === null) {
      const added = Math.min(left, STACK);
      next[at] = made(name, added);
      left -= added;
    }
  }
  return { slots: next, over: left };
}

/** `many` of `name` as a slot holds them. */
export function made(name: string, many: number): Item {
  if (name === SPAWNER) {
    return { icon: "spawner", name, count: many, about: "Bought with stars" };
  }
  return {
    icon: knownItem(name)?.icon ?? "paper",
    name,
    count: many,
    about: `Sells for ${priceOf(name)} each at the shop`,
  };
}

/** What stars are turned into, and how many one costs. */
export const SPAWNER = "Spawner";
export const SPAWNER_STARS = 64;
