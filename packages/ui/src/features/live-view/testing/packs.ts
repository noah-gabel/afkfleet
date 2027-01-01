// fleet-textures' golden packs, read from where they are: blocks and pictures that are made up,
// none of them Minecraft's.
import madeUp from "../../../../../../crates/fleet-textures/golden/made-up-blocks.bin?url&inline";
import withoutAJar from "../../../../../../crates/fleet-textures/golden/without-a-jar.bin?url&inline";

/** The bytes of a `data:` address. */
function bytes(address: string): Uint8Array {
  const binary = atob(address.slice(address.indexOf(",") + 1));
  return Uint8Array.from(binary, (character) => character.charCodeAt(0));
}

export const MADE_UP = bytes(madeUp);
export const WITHOUT_A_JAR = bytes(withoutAJar);

/** The states of `MADE_UP`, in its order. */
export const MADE_UP_STATES = [
  "minecraft:air",
  "minecraft:stone",
  "minecraft:oak_log[axis=x]",
  "minecraft:oak_log[axis=y]",
  "minecraft:grass_block[snowy=false]",
  "minecraft:oak_stairs[facing=east,half=bottom]",
  "minecraft:oak_stairs[facing=south,half=bottom]",
  "minecraft:oak_fence[east=false,north=true,south=false,waterlogged=false,west=true]",
  "minecraft:poppy",
  "minecraft:glass",
  "minecraft:oak_leaves[distance=1,persistent=false,waterlogged=false]",
  "minecraft:oak_leaves[distance=2,persistent=false,waterlogged=false]",
  "minecraft:oak_slab[type=bottom,waterlogged=true]",
  "minecraft:water[level=0]",
  "minecraft:water[level=3]",
  "minecraft:lava[level=0]",
  "minecraft:chest[facing=north]",
  "minecraft:heavy_core",
  "minecraft:bell",
  "no name at all",
] as const;
