// The world from above, a pixel a block: in each place the highest block with open sky over it, and
// where the bot is under a roof or underground also the space that air joins to it, inside that
// roof's outline. **Nothing else that was sent is on the map,** no ore and no cave in rock: servers
// send made-up blocks there (the user's rule, D7-2). What isn't known, and a block no open side
// shows, stay what they are: the map draws neither as a block.
import { AIR } from "../form/caps";
import type { Area } from "../form/message";
import type { Look, Looks } from "../mesh/looks";
import { BESIDE, Blocks, MOST_PLACES, type Sections, Space, type Standing } from "./space";

export type { Sections, Standing } from "./space";

/** What's at a place of the map. */
export const SPOT_MISSING = 0;
export const SPOT_HIDDEN = 1;
/** Something one looks down on. */
export const SPOT_GROUND = 2;
/** A block beside the bot's space, cut at the height one looks down from. */
export const SPOT_WALL = 3;
/** Nothing down to the lowest block that's shown. */
export const SPOT_EMPTY = 4;

/** The map's pixels: from its north-west corner to the east, row by row to the south. */
export interface Raster {
  /** The block its first pixel shows. */
  readonly x: number;
  readonly z: number;
  /** How many blocks it's wide and high. */
  readonly size: number;
  /** What's at each place. */
  readonly spots: Uint8Array<ArrayBuffer>;
  /** Red, green, blue and 255, or four times 0 where there's no block to show. */
  readonly pixels: Uint8ClampedArray<ArrayBuffer>;
  /** How high the block is that's shown. */
  readonly heights: Int16Array<ArrayBuffer>;
}

/** What a map is made from. */
export interface Ground {
  readonly sections: Sections;
  readonly looks: Looks;
  readonly area: Area;
  /** Whether nothing of the world is higher than the area: only then is the sky known. */
  readonly toTheSky: boolean;
  readonly bot: Standing;
  /** The most places of the bot's space; for tests. */
  readonly most?: number;
}

/** Under the sky, in the bot's space, or on the roof over it, which the map leaves out. */
export type Open = "sky" | "space" | "roof";

/** A map, and who would be on it. */
export interface Onto {
  readonly map: Raster;
  /** Whether it shows a space the bot is in. */
  readonly space: boolean;
  /** Whether whoever is at a place, in blocks, is on the map: open to the sky or to the bot. */
  openAt(x: number, y: number, z: number, height: number): Open | undefined;
  /** Whether it's still the map for a bot that stands there, while no block changes. */
  isFor(bot: Standing): boolean;
}

/** Ground gets darker the deeper it lies, down to this many blocks. */
const DEEP = 24;
const DARKEST = 0.55;
/** A wall is darker than any ground, and a step in the ground a little lighter or darker. */
const WALL = 0.4;
const STEP = 0.1;
/** Higher than any block: nothing is known of the sky there. */
const NO_SKY = 2 ** 15 - 1;

export function raster({ sections, looks, area, toTheSky, bot, most = MOST_PLACES }: Ground): Onto {
  const blocks = new Blocks(sections, area);
  const { size, high } = blocks;
  const spots = new Uint8Array(size * size);
  const pixels = new Uint8ClampedArray(4 * size * size);
  const heights = new Int16Array(size * size);

  /** Looks down a column from a height, and notes what it meets. Answers how high that is. */
  const look = (x: number, z: number, top: number): number => {
    const pixel = z * size + x;
    for (let y = top; y >= 0; y -= 1) {
      const section = blocks.section(x, y, z);
      if (section?.kind === "one" && section.code === AIR) {
        // All of it is air: on with the section below.
        y = (y >> 4) * 16;
        continue;
      }
      const seen = looks.of(blocks.code(x, y, z));
      if (seen.kind !== "nothing") {
        note(pixel, y, seen, SPOT_GROUND);
        return y;
      }
    }
    spots[pixel] = SPOT_EMPTY;
    return -1;
  };
  const note = (pixel: number, y: number, seen: Look, spot: number) => {
    heights[pixel] = y;
    pixels.fill(0, pixel * 4, pixel * 4 + 4);
    if (seen.kind === "block") {
      pixels.set([...seen.fromAbove, 255], pixel * 4);
      spots[pixel] = spot;
    } else {
      spots[pixel] = seen.kind === "missing" ? SPOT_MISSING : SPOT_HIDDEN;
    }
  };

  const roofs = new Int16Array(size * size).fill(NO_SKY);
  for (let z = 0; z < size && toTheSky; z += 1) {
    for (let x = 0; x < size; x += 1) {
      const height = look(x, z, high - 1);
      const known = blocks.section(x, high - 1, z) !== undefined;
      roofs[z * size + x] = known ? height : NO_SKY;
    }
  }

  const space = Space.around(blocks, looks, roofs, bot, most);
  if (space !== undefined) {
    space.from.forEach((from, pixel) => {
      const [x, z] = [pixel % size, Math.floor(pixel / size)];
      if (from >= 0) {
        look(x, z, from);
        return;
      }
      // Rock right beside the space shows one of its sides to the bot: it's the space's wall.
      for (const [dx, dz] of BESIDE) {
        const beside = blocks.has(x + dx, 0, z + dz)
          ? (space.from[pixel + dz * size + dx] ?? -1)
          : -1;
        const seen = beside < 0 ? undefined : looks.of(blocks.code(x, beside, z));
        if (seen?.kind === "block" && beside <= (roofs[pixel] ?? -1)) {
          note(pixel, beside, seen, SPOT_WALL);
          return;
        }
      }
    });
  }
  shade(size, bot.head - blocks.y, spots, pixels, heights);
  return {
    map: {
      x: blocks.x,
      z: blocks.z,
      size,
      spots,
      pixels,
      heights: heights.map((height) => height + blocks.y),
    },
    space: space !== undefined,
    openAt: (atX, atY, atZ, height) => {
      const [x, y, z] = [Math.floor(atX) - blocks.x, atY - blocks.y, Math.floor(atZ) - blocks.z];
      if (!blocks.has(x, 0, z)) {
        return undefined;
      }
      // Its head is over the highest block, or in it, as in high grass.
      if (y + height > (roofs[z * size + x] ?? NO_SKY)) {
        return (space?.from[z * size + x] ?? -1) < 0 ? "sky" : "roof";
      }
      const inIt = [y, y + height / 2].some((one) => space?.has(x, Math.floor(one), z));
      return inIt ? "space" : undefined;
    },
    isFor: (now) => {
      const [x, z] = [now.x - blocks.x, now.z - blocks.z];
      if (now.head !== bot.head || !blocks.has(x, 0, z)) {
        // What's as deep as it was is as dark as it was only from the same height.
        return false;
      }
      const open = now.head - blocks.y > (roofs[z * size + x] ?? NO_SKY);
      return space === undefined ? open : space.isFor(now);
    },
  };
}

/** Darkens what lies deep, and lights the ground from the north, so that its steps show. */
function shade(
  size: number,
  top: number,
  spots: Uint8Array,
  pixels: Uint8ClampedArray,
  heights: Int16Array,
): void {
  for (let pixel = 0; pixel < spots.length; pixel += 1) {
    const spot = spots[pixel];
    if (spot !== SPOT_GROUND && spot !== SPOT_WALL) {
      continue;
    }
    const height = heights[pixel] ?? 0;
    let light = WALL;
    if (spot === SPOT_GROUND) {
      const north = pixel - size;
      const beside = spots[north] === SPOT_GROUND ? (heights[north] ?? 0) : height;
      const step = Math.sign(height - beside) * STEP;
      const deep = Math.min(1, Math.max(0, (top - height) / DEEP));
      light = 1 - deep * (1 - DARKEST) + step;
    }
    for (let part = 0; part < 3; part += 1) {
      pixels[pixel * 4 + part] = (pixels[pixel * 4 + part] ?? 0) * light;
    }
  }
}

/** What the map shows at a block's place, and how high that is; nothing past its edge. */
export function spotAt(
  map: Raster,
  x: number,
  z: number,
): { readonly spot: number; readonly height: number } | undefined {
  const [column, row] = [x - map.x, z - map.z];
  if (column < 0 || row < 0 || column >= map.size || row >= map.size) {
    return undefined;
  }
  const pixel = row * map.size + column;
  return { spot: map.spots[pixel] ?? SPOT_MISSING, height: map.heights[pixel] ?? 0 };
}
