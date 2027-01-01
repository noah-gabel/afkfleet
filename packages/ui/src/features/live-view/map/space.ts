// The space the bot is in: what air joins to it under the roof over it. The map shows nothing else
// of what lies under a roof or in rock (the user's rule, D7-2), since a server may have made it up.
import { MISSING } from "../form/caps";
import type { Area } from "../form/message";
import { codeIn, type Section } from "../form/section";
import type { SectionPos } from "../form/viewer";
import { ALL_SIDES, across, EVERY_SIDE, type Looks } from "../mesh/looks";
import { SIDES } from "../pack/pack";

/** What a map reads the world from: a section, or nothing where nothing is known. */
export type Sections = (at: SectionPos) => Section | undefined;

/** Where the bot is, in blocks. */
export interface Standing {
  readonly x: number;
  readonly z: number;
  /** The heights its feet and its head are at. */
  readonly feet: number;
  readonly head: number;
}

/**
 * The most places of a space that are looked at, the nearest first: a large hall has some ten
 * thousand, and a world without a floor has no end. What's past it stays as it looks from the sky.
 */
export const MOST_PLACES = 2 ** 17;

/** The blocks of a picture, by their places in it: from its lowest north-west corner. */
export class Blocks {
  /** The block its first place is. */
  readonly x: number;
  readonly y: number;
  readonly z: number;
  /** How many blocks it's wide and long, and how high. */
  readonly size: number;
  readonly high: number;
  private readonly chunks: number;
  private readonly sections: (Section | undefined)[] = [];

  constructor(sections: Sections, { center, radius, lowest, sections: count }: Area) {
    this.chunks = 2 * radius + 1;
    this.size = this.chunks * 16;
    this.high = count * 16;
    this.x = (center.x - radius) * 16;
    this.y = lowest * 16;
    this.z = (center.z - radius) * 16;
    for (let y = lowest; y < lowest + count; y += 1) {
      for (let z = center.z - radius; z <= center.z + radius; z += 1) {
        for (let x = center.x - radius; x <= center.x + radius; x += 1) {
          this.sections.push(sections({ x, y, z }));
        }
      }
    }
  }

  section(x: number, y: number, z: number): Section | undefined {
    return this.sections[((y >> 4) * this.chunks + (z >> 4)) * this.chunks + (x >> 4)];
  }

  code(x: number, y: number, z: number): number {
    const section = this.section(x, y, z);
    return section === undefined
      ? MISSING
      : codeIn(section, ((y & 15) << 8) | ((z & 15) << 4) | (x & 15));
  }

  has(x: number, y: number, z: number): boolean {
    return x >= 0 && y >= 0 && z >= 0 && x < this.size && y < this.high && z < this.size;
  }
}

/** From a place to the next: down, up, north, south, west, east. */
const STEPS = [
  [0, -1, 0],
  [0, 1, 0],
  [0, 0, -1],
  [0, 0, 1],
  [-1, 0, 0],
  [1, 0, 0],
] as const;

export class Space {
  /** For every column, the height one looks down from, or -1 where the space isn't. */
  readonly from: Int16Array;
  private readonly blocks: Blocks;
  private readonly found: Uint8Array;

  private constructor(blocks: Blocks) {
    this.blocks = blocks;
    this.from = new Int16Array(blocks.size ** 2).fill(-1);
    this.found = new Uint8Array(blocks.size ** 2 * blocks.high);
  }

  /**
   * The space around the bot, if it's under a roof. `roofs` is how high the highest block of each
   * column is: over it is the open sky, which ends the space.
   */
  static around(
    blocks: Blocks,
    looks: Looks,
    roofs: Int16Array,
    bot: Standing,
    most: number,
  ): Space | undefined {
    const [x, z] = [bot.x - blocks.x, bot.z - blocks.z];
    const head = bot.head - blocks.y;
    if (!blocks.has(x, head, z) || head > (roofs[z * blocks.size + x] ?? -1)) {
      return undefined;
    }
    const space = new Space(blocks);
    space.fill(looks.closes, roofs, x, z, [head, bot.feet - blocks.y], most);
    return space.any ? space : undefined;
  }

  private any = false;
  /** Nothing of it was left out. */
  private whole = true;

  /** Whether it's the same space, all of it, for a bot that has its head and its feet there. */
  isFor({ x, z, head, feet }: Standing): boolean {
    const { blocks } = this;
    return (
      this.whole &&
      [head, feet].every((y) => this.has(x - blocks.x, y - blocks.y, z - blocks.z))
    );
  }

  /** Whether a place of the picture is in it. */
  has(x: number, y: number, z: number): boolean {
    return this.blocks.has(x, y, z) && this.found[this.at(x, y, z)] === 1;
  }

  private at(x: number, y: number, z: number): number {
    return (y * this.blocks.size + z) * this.blocks.size + x;
  }

  /** Goes from place to place, as long as neither closes the side between them. */
  private fill(
    closes: Uint8Array,
    roofs: Int16Array,
    x: number,
    z: number,
    heights: readonly number[],
    most: number,
  ): void {
    const { blocks, found } = this;
    const { size } = blocks;
    const places: number[] = [];
    const add = (px: number, py: number, pz: number) => {
      const at = this.at(px, py, pz);
      found[at] = 1;
      places.push(at);
      this.note(pz * size + px, py, heights[0] ?? 0);
    };
    for (const y of heights) {
      if (
        blocks.has(x, y, z) &&
        found[this.at(x, y, z)] !== 1 &&
        closes[blocks.code(x, y, z)] !== ALL_SIDES
      ) {
        add(x, y, z);
      }
    }
    this.any = places.length > 0;
    for (let n = 0; n < places.length; n += 1) {
      if (places.length >= most) {
        this.whole = false;
        return;
      }
      const at = places[n] ?? 0;
      const [px, pz, py] = [at % size, Math.floor(at / size) % size, Math.floor(at / size ** 2)];
      const closed = closes[blocks.code(px, py, pz)] ?? ALL_SIDES;
      for (const side of EVERY_SIDE) {
        const [dx, dy, dz] = STEPS[side] ?? STEPS[0];
        const [nx, ny, nz] = [px + dx, py + dy, pz + dz];
        if (
          (closed >> side) & 1 ||
          !blocks.has(nx, ny, nz) ||
          found[this.at(nx, ny, nz)] === 1 ||
          ny > (roofs[nz * size + nx] ?? -1)
        ) {
          continue;
        }
        const beside = closes[blocks.code(nx, ny, nz)] ?? ALL_SIDES;
        if (beside !== ALL_SIDES && ((beside >> across(side)) & 1) === 0) {
          add(nx, ny, nz);
        }
      }
    }
  }

  /** One looks down from the bot's head, or from the place of the space that's nearest to it. */
  private note(column: number, y: number, head: number): void {
    const from = this.from[column] ?? -1;
    const better = from < 0 || (y <= head ? from > head || y > from : from > head && y < from);
    if (better) {
      this.from[column] = y;
    }
  }
}

/** The columns beside one: north, south, west, east. */
export const BESIDE = STEPS.slice(2, SIDES).map(([x, , z]) => [x, z] as const);
