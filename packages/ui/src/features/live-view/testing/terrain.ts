// A made-up terrain as large as the largest picture the spike measured (docs/spikes/S3.md: 1,186 KB
// inflated): hills, caves, ores, trees and a pond, 25 chunks from -64 to 80. It's told with every
// block by its name, also those no open side shows, which is the most a picture can be. Told as an
// agent tells it, the same hills are mostly rock nobody can see into.
import type { Name } from "../form/message";
import { MADE_UP_STATES } from "./packs";
import { CUBE, type MadeUpWorld } from "./world";

const LOWEST = -64;
const SEA = 62;
const PLANTS = ["minecraft:poppy", "minecraft:short_grass"] as const;
const OWN = [
  "minecraft:bedrock",
  "minecraft:sand",
  "minecraft:coal_ore",
  "minecraft:iron_ore",
  "minecraft:copper_ore",
  "minecraft:granite",
  "minecraft:andesite",
  "minecraft:diorite",
  "minecraft:deepslate[axis=y]",
  "minecraft:dirt",
] as const;
const GRASS = "minecraft:grass_block[snowy=false]";
const WATER = "minecraft:water[level=0]";
const LAVA = "minecraft:lava[level=0]";
const LEAVES = "minecraft:oak_leaves[distance=1,persistent=false,waterlogged=false]";

const NAMES: readonly Name[] = [
  ...MADE_UP_STATES.filter((text) => !text.includes(" ") && text !== "minecraft:poppy"),
  ...PLANTS,
  ...OWN,
].map((text) => ({
  text,
  outline:
    /air$|water|lava/.test(text) || (PLANTS as readonly string[]).includes(text) ? [] : [CUBE],
}));

function hash(x: number, y: number, z: number): number {
  let h = (x * 374_761_393 + y * 668_265_263 + z * 2_147_483_647) | 0;
  h = Math.imul(h ^ (h >>> 13), 1_274_126_177);
  return ((h ^ (h >>> 16)) >>> 0) / 2 ** 32;
}

const smooth = (t: number) => t * t * (3 - 2 * t);

function noise(x: number, y: number, z: number): number {
  const [i, j, k] = [Math.floor(x), Math.floor(y), Math.floor(z)];
  const [u, v, w] = [smooth(x - i), smooth(y - j), smooth(z - k)];
  let sum = 0;
  for (let corner = 0; corner < 8; corner += 1) {
    const [a, b, c] = [corner & 1, (corner >> 1) & 1, corner >> 2];
    sum += hash(i + a, j + b, k + c) * (a ? u : 1 - u) * (b ? v : 1 - v) * (c ? w : 1 - w);
  }
  return sum;
}

const ground = (x: number, z: number) =>
  Math.floor(64 + 14 * noise(x / 24, 0, z / 24) + 4 * noise(x / 7, 9, z / 7) - 8);

function aboveGround(x: number, y: number, z: number, top: number): string {
  if (y <= SEA) return WATER;
  const [tx, tz] = [Math.round(x / 9) * 9, Math.round(z / 9) * 9];
  const at = ground(tx, tz);
  if (at > SEA && hash(tx, 1, tz) < 0.5) {
    if (x === tx && z === tz && y <= at + 5) return "minecraft:oak_log[axis=y]";
    const near = Math.abs(x - tx) <= 2 && Math.abs(z - tz) <= 2;
    if (near && y >= at + 4 && y <= at + 6) return LEAVES;
  }
  if (y === top + 1 && top > SEA) {
    const h = hash(x, 5, z);
    if (h < 0.2) return PLANTS[1];
    if (h < 0.23) return PLANTS[0];
  }
  return "air";
}

function state(x: number, y: number, z: number): string {
  const top = ground(x, z);
  if (y > top) return aboveGround(x, y, z, top);
  if (y > LOWEST + 4 && noise(x / 9, y / 7, z / 9) > 0.72) return y < -54 ? LAVA : "air";
  if (y === LOWEST || (y < LOWEST + 4 && hash(x, y, z) < 0.5)) return OWN[0];
  if (y === top) return top > SEA ? GRASS : OWN[1];
  if (y > top - 4) return "minecraft:dirt";
  if (noise(x / 3, y / 3, z / 3) > 0.8) return OWN[2 + Math.floor(hash(x, y, z) * 3)] ?? OWN[2];
  if (noise(x / 11 + 50, y / 9, z / 11) > 0.7)
    return OWN[5 + Math.floor(noise(x / 40, 3, z / 40) * 3)] ?? OWN[5];
  return y < 0 ? OWN[8] : "minecraft:stone";
}

export function terrain(tellsAll = true): MadeUpWorld {
  // Every block is asked for up to seven times, and a hill takes its time to work out.
  const known = new Map<number, string>();
  const at = (x: number, y: number, z: number) => {
    const key = ((y - LOWEST) * 128 + (z + 64)) * 128 + (x + 64);
    let here = known.get(key);
    if (here === undefined) {
      here = state(x, y, z);
      known.set(key, here);
    }
    return here;
  };
  return {
    dimension: "minecraft:overworld",
    lowest: LOWEST / 16,
    sections: 24,
    center: { x: 0, z: 0 },
    radius: 2,
    names: NAMES,
    state: at,
    tellsAll,
    bot: { id: 1, x: 8.5, y: ground(8, 8) + 1, z: 8.5, yaw: 30, pitch: 10 },
    entities: [],
    blockEntities: [],
  };
}
