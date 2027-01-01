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

const HEAD = 64;
const STATE = 16;

/**
 * A golden pack for other states: each that it has looks as it does there, and every other is an
 * outline, as one the jar doesn't know. So made-up pictures can be shown with any names.
 */
export function packFor(names: readonly string[], golden = MADE_UP): Uint8Array<ArrayBuffer> {
  const states = MADE_UP_STATES.length;
  const rest = golden.slice(HEAD + states * STATE);
  const pack = new Uint8Array(HEAD + names.length * STATE + rest.length);
  pack.set(golden.slice(0, HEAD));
  const head = new DataView(pack.buffer);
  head.setUint32(8, pack.length, true);
  head.setUint32(12, names.length, true);
  names.forEach((name, n) => {
    const known = (MADE_UP_STATES as readonly string[]).indexOf(name);
    const from = HEAD + (known < 0 ? UNKNOWN_STATE : known) * STATE;
    pack.set(golden.slice(from, from + STATE), HEAD + n * STATE);
  });
  pack.set(rest, HEAD + names.length * STATE);
  return pack;
}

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

/** The state above that its jar doesn't know. */
const UNKNOWN_STATE = MADE_UP_STATES.indexOf("minecraft:heavy_core");
