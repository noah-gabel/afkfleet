// The world from above, a pixel a block: what one sees looking down from the height of the bot's
// head, so that a roof doesn't hide it (Plan.md P18.9). Rock that's cut there is a wall. What isn't
// known, and a block no open side shows, stay what they are: the map draws neither as a block.
import type { Area } from "../form/message";
import { codeIn, type Section } from "../form/section";
import type { SectionPos } from "../form/viewer";
import { isFull, type Looks } from "../mesh/looks";

/** What's at a place of the map. */
export const SPOT_MISSING = 0;
export const SPOT_HIDDEN = 1;
/** Something one looks down on. */
export const SPOT_GROUND = 2;
/** A block that's cut at the bot's height. */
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
  /** The height it's cut at: the block the bot's head is in. */
  readonly cut: number;
  /** What's at each place. */
  readonly spots: Uint8Array<ArrayBuffer>;
  /** Red, green, blue and 255, or four times 0 where there's no block to show. */
  readonly pixels: Uint8ClampedArray<ArrayBuffer>;
  /** How high the block is that's shown. */
  readonly heights: Int16Array<ArrayBuffer>;
}

/** What the raster reads the world from: a section, or nothing where nothing is known. */
export type Sections = (at: SectionPos) => Section | undefined;

/** Ground gets darker the deeper it lies, down to this many blocks. */
const DEEP = 24;
const DARKEST = 0.55;
/** A wall is darker than any ground, and a step in the ground a little lighter or darker. */
const WALL = 0.4;
const STEP = 0.1;

export function raster(sections: Sections, looks: Looks, area: Area, cut: number): Raster {
  const size = (2 * area.radius + 1) * 16;
  const x0 = (area.center.x - area.radius) * 16;
  const z0 = (area.center.z - area.radius) * 16;
  const lowest = area.lowest * 16;
  const top = Math.min(cut, lowest + area.sections * 16 - 1);
  const spots = new Uint8Array(size * size);
  const pixels = new Uint8ClampedArray(4 * size * size);
  const heights = new Int16Array(size * size).fill(lowest);
  for (let chunkZ = 0; chunkZ < size / 16; chunkZ += 1) {
    for (let chunkX = 0; chunkX < size / 16; chunkX += 1) {
      const column = new Map<number, Section | undefined>();
      const at = (y: number): Section | undefined => {
        if (!column.has(y)) {
          const x = area.center.x - area.radius + chunkX;
          const z = area.center.z - area.radius + chunkZ;
          column.set(y, sections({ x, y, z }));
        }
        return column.get(y);
      };
      for (let n = 0; n < 256; n += 1) {
        const pixel = (chunkZ * 16 + (n >> 4)) * size + chunkX * 16 + (n & 15);
        spots[pixel] = look(at, looks, n, top, lowest, cut, pixel, pixels, heights);
      }
    }
  }
  shade(size, top, spots, pixels, heights);
  return { x: x0, z: z0, size, cut, spots, pixels, heights };
}

/** Looks down one column, and notes the colour and the height of what it meets. */
function look(
  at: (y: number) => Section | undefined,
  looks: Looks,
  cell: number,
  top: number,
  lowest: number,
  cut: number,
  pixel: number,
  pixels: Uint8ClampedArray,
  heights: Int16Array,
): number {
  for (let y = top; y >= lowest; y -= 1) {
    const section = at(y >> 4);
    if (section === undefined) {
      return SPOT_MISSING;
    }
    const seen = looks.of(codeIn(section, ((y & 15) << 8) | cell));
    if (seen.kind === "nothing") {
      if (section.kind === "one") {
        // All of it is air: on with the section below.
        y = (y >> 4) * 16;
      }
      continue;
    }
    heights[pixel] = y;
    if (seen.kind !== "block") {
      return seen.kind === "missing" ? SPOT_MISSING : SPOT_HIDDEN;
    }
    pixels.set([...seen.fromAbove, 255], pixel * 4);
    return y === cut && isFull(seen) ? SPOT_WALL : SPOT_GROUND;
  }
  return SPOT_EMPTY;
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
      light = Math.max(DARKEST, 1 - ((top - height) / DEEP) * (1 - DARKEST)) + step;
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
