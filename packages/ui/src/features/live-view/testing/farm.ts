// A small farm that's made up, of fleet-textures' made-up blocks: a pen with cows, a channel, a
// hut with a roof over the bot, trees, a shaft, and rock below. In the rock is a cow: it stands in
// a closed cave, of which an agent tells only that nobody can see it.
import type { Details, Entity, Name, OutlineBox } from "../form/message";
import { MADE_UP_STATES } from "./packs";
import { CUBE, type MadeUpWorld } from "./world";

const OUTLINES: Partial<Record<(typeof MADE_UP_STATES)[number], readonly OutlineBox[]>> = {
  "minecraft:air": [],
  "minecraft:oak_stairs[facing=east,half=bottom]": [
    [0, 0, 0, 32, 16, 32],
    [16, 16, 0, 32, 32, 32],
  ],
  "minecraft:oak_stairs[facing=south,half=bottom]": [
    [0, 0, 0, 32, 16, 32],
    [0, 16, 16, 32, 32, 32],
  ],
  "minecraft:oak_fence[east=false,north=true,south=false,waterlogged=false,west=true]": [
    [12, 0, 12, 20, 32, 20],
    [12, 12, 0, 20, 30, 12],
    [0, 12, 12, 12, 30, 20],
  ],
  "minecraft:poppy": [[10, 0, 10, 22, 20, 22]],
  "minecraft:oak_slab[type=bottom,waterlogged=true]": [[0, 0, 0, 32, 16, 32]],
  "minecraft:water[level=0]": [],
  "minecraft:water[level=3]": [],
  "minecraft:lava[level=0]": [],
  "minecraft:chest[facing=north]": [[2, 0, 2, 30, 28, 30]],
  "minecraft:heavy_core": [[8, 0, 8, 24, 16, 24]],
  "minecraft:bell": [[8, 8, 8, 24, 26, 24]],
};

const KINDS = ["minecraft:player", "minecraft:cow", "minecraft:item", "minecraft:chest"] as const;

export const FARM_NAMES: readonly Name[] = [
  ...MADE_UP_STATES.map((text) => ({
    // The one that's no name has characters no state's has: it can't be told here.
    text: text.includes(" ") ? "minecraft:dirt" : text,
    outline: OUTLINES[text] ?? [CUBE],
  })),
  ...KINDS.map((text) => ({ text, outline: [] })),
];

const codeOf = (kind: (typeof KINDS)[number], marks: number) =>
  marks + FARM_NAMES.findIndex(({ text }) => text === kind);

const NO_DETAILS: Details = new Map();
const FENCE = "minecraft:oak_fence[east=false,north=true,south=false,waterlogged=false,west=true]";
const LEAVES = "minecraft:oak_leaves[distance=1,persistent=false,waterlogged=false]";

/** What's at a place of the farm. The bot stands on the block below 64. */
function state(x: number, y: number, z: number): string {
  // A hut of stone with a roof, a door to the south and a window.
  const wall = Math.max(Math.abs(x), Math.abs(z)) === 4;
  const inside = Math.max(Math.abs(x), Math.abs(z)) < 4;
  if (y >= 64 && y <= 67 && wall) {
    if (z === 4 && x === 0 && y < 66) return "air";
    if (x === 4 && y === 65 && Math.abs(z) < 2) return "minecraft:glass";
    return "minecraft:stone";
  }
  if (y === 68 && (wall || inside)) return "minecraft:oak_log[axis=x]";
  if (y === 64 && inside) {
    if (x === -3 && z === -3) return "minecraft:chest[facing=north]";
    if (x === -2 && z === -3) return "minecraft:chest[facing=north]";
    if (x === 3 && z === -3) return "minecraft:bell";
  }
  // A pen in the south, with a channel through it.
  const penned = x >= -10 && x <= 10 && z >= 12 && z <= 24;
  if (y === 64 && penned && (x === -10 || x === 10 || z === 12 || z === 24)) return FENCE;
  if (y === 63 && penned && z === 18 && Math.abs(x) < 10) {
    return x < 5 ? "minecraft:water[level=0]" : "minecraft:water[level=3]";
  }
  // Trees in rows in the west, flowers in the east.
  if (x < -14 && y >= 64 && y < 71) {
    const [tx, tz] = [Math.round((x + 20) / 8) * 8 - 20, Math.round(z / 8) * 8];
    if (x === tx && z === tz && y < 69) return "minecraft:oak_log[axis=y]";
    if (Math.abs(x - tx) <= 2 && Math.abs(z - tz) <= 2 && y >= 67) return LEAVES;
  }
  if (y === 64 && x > 13 && (x * 7 + z * 13) % 11 === 0) return "minecraft:poppy";
  if (x === 12 && z === 2 && y > 40 && y < 64) return "air";
  if (y > 63) return "air";
  return y === 63 ? "minecraft:grass_block[snowy=false]" : "minecraft:stone";
}

/** The farm, for a reader whose codes have this many marks. */
export function farm(marks: number): MadeUpWorld {
  const entity = (
    id: number,
    kind: (typeof KINDS)[number],
    name: string,
    [x, y, z]: readonly [number, number, number],
    [width, height]: readonly [number, number],
  ): Entity => ({
    id,
    kind: codeOf(kind, marks),
    name,
    width,
    height,
    spot: { x: x * 64, y: y * 64, z: z * 64, body: id * 40, head: id * 40, pitch: 0 },
    details: NO_DETAILS,
  });
  return {
    dimension: "minecraft:overworld",
    lowest: 2,
    sections: 4,
    center: { x: 0, z: 0 },
    radius: 2,
    names: FARM_NAMES,
    state,
    bot: { id: 1, x: 0.5, y: 64, z: 1.5, yaw: 0, pitch: 8 },
    entities: [
      entity(1, "minecraft:player", "AfkBot1", [0.5, 64, 1.5], [38, 115]),
      entity(2, "minecraft:player", "AfkBot2", [2.5, 64, 8.5], [38, 115]),
      entity(3, "minecraft:cow", "Bessie ❤", [-2.5, 64, 15.5], [58, 90]),
      entity(4, "minecraft:cow", "", [3.5, 64, 20.5], [58, 90]),
      entity(5, "minecraft:cow", "", [-6.5, 64, 21.5], [58, 90]),
      entity(6, "minecraft:item", "", [1.5, 64, 10.5], [16, 16]),
      // In the closed cave.
      entity(7, "minecraft:cow", "Hidden", [2.5, 50, -0.5], [58, 90]),
    ],
    blockEntities: [-3, -2].map((x) => ({
      at: { x, y: 64, z: -3 },
      kind: codeOf("minecraft:chest", marks),
      details: NO_DETAILS,
    })),
  };
}
