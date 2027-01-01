// From a section's blocks to the faces one can see: a side behind a block that covers it is left
// out, and equal whole sides next to each other become one (S3). Where an open place borders on
// something that isn't known, or on a place nobody can see, a side is drawn that says so: never
// nothing, which would look like air (ADR-0076, F5). Around the bot there's none of the second: an
// agent tells all that the bot's space is made of, and what stands beside it (F10).
import { AIR, MISSING } from "../form/caps";
import type { OutlineBox } from "../form/message";
import { codeIn, type Section, spread } from "../form/section";
import type { SectionPos } from "../form/viewer";
import { NO_PICTURE, NO_SIDE, type Rgb, SIDES } from "../pack/pack";
import {
  ALL_SIDES,
  across,
  type BlockLook,
  BOX_PARTS,
  EVERY_SIDE,
  LAVA,
  type Looks,
  OUTSIDE,
  times,
  WATER,
} from "./looks";
import { FLAT, Quads, UNKNOWN, UNSEEN } from "./quads";

/** What the mesher reads the world from. */
export interface World {
  /** A section's blocks; `missing` where nothing is known, `outside` past the picture's edge. */
  around(at: SectionPos): Section | "missing" | "outside";
}

/** A section's faces, those one sees through apart. */
export interface Meshed {
  readonly solid: Int16Array<ArrayBuffer>;
  readonly blended: Int16Array<ArrayBuffer>;
  /** How many quads both have. */
  readonly quads: number;
  /** The highest code it looked at, its neighbours' too. */
  readonly highest: number;
}

/** A block is 1,024 parts long. */
const PARTS = 1024;
/** A section with one layer of its neighbours around it is 18 blocks long. */
const LONG = 18;
const LAYER = LONG * LONG;
/** From a block to its neighbour: down, up, north, south, west, east. */
const STEPS = [-LAYER, LAYER, -LONG, LONG, -1, 1] as const;
const TOWARDS = [
  [0, -1, 0],
  [0, 1, 0],
  [0, 0, -1],
  [0, 0, 1],
  [-1, 0, 0],
  [1, 0, 0],
] as const;

/** A whole side's corners, counterclockwise from outside, its picture upright on it. */
const WHOLE_SIDES: readonly (readonly number[])[] = [
  [0, 0, 1, 0, 0, 0, 1, 0, 0, 1, 0, 1],
  [0, 1, 0, 0, 1, 1, 1, 1, 1, 1, 1, 0],
  [1, 1, 0, 1, 0, 0, 0, 0, 0, 0, 1, 0],
  [0, 1, 1, 0, 0, 1, 1, 0, 1, 1, 1, 1],
  [0, 1, 0, 0, 0, 0, 0, 0, 1, 0, 1, 1],
  [1, 1, 1, 1, 0, 1, 1, 0, 0, 1, 1, 0],
].map((corners) => [...corners, 0, 0, 0, 1, 1, 1, 1, 0].map((part) => part * PARTS));

/** Which of x, y, z runs along a side's picture to the right and down, and which out of it. */
const ALONG = [0, 0, 0, 0, 2, 2] as const;
const DOWN = [2, 2, 1, 1, 1, 1] as const;
const OUT = [1, 1, 2, 2, 0, 0] as const;

/** What a whole side is, in the top byte of its key; the rest says which. */
const KEY_FACE = 1 << 24;
const KEY_FLAT = 2 << 24;
const KEY_UNKNOWN = 3 << 24;
const KEY_UNSEEN = 4 << 24;
const KEY_WATER = 5 << 24;
const KEY_LAVA = 6 << 24;
const KEY_KIND = 0xff << 24;
const KEY_REST = 0xff_ffff;

/** How far a second face on a side stands out of it, so that the two don't flicker. */
const OUTWARDS = 4;
/** What one sees of water, and of a flat box one sees through. */
const WATER_ALPHA = 180;
const SEE_THROUGH_ALPHA = 90;
const WHITE: Rgb = [255, 255, 255];

const packed = ([r, g, b]: Rgb) => ((r & 255) << 16) | ((g & 255) << 8) | (b & 255);
const unpacked = (key: number): Rgb => [(key >> 16) & 255, (key >> 8) & 255, key & 255];

export class Mesher {
  private readonly looks: Looks;
  /** How many pictures the graphics card takes; a face with a later one is drawn flat. */
  private readonly pictures: number;
  private readonly codes = new Uint16Array(LONG * LAYER);
  private readonly own = new Uint16Array(4096);
  /** The whole sides of every block, a side after the other; then a second face on each. */
  private readonly sides = [new Uint32Array(SIDES * 4096), new Uint32Array(SIDES * 4096)] as const;
  private readonly solid = new Quads();
  private readonly blended = new Quads();
  private readonly corners = new Int16Array(20);

  constructor(looks: Looks, pictures: number) {
    this.looks = looks;
    this.pictures = pictures;
  }

  /** The faces of the section at `at`, or nothing where there's no section. */
  mesh(world: World, at: SectionPos): Meshed | undefined {
    const section = world.around(at);
    if (typeof section === "string") {
      return undefined;
    }
    const highest = this.gather(world, at, section);
    this.draw(false);
    if (this.solid.full || this.blended.full) {
      // No world a player builds gets here, and a server can: its blocks are plain cubes then.
      this.draw(true);
    }
    return {
      solid: this.solid.done(),
      blended: this.blended.done(),
      quads: this.solid.count + this.blended.count,
      highest,
    };
  }

  /** Takes a section's codes and the nearest layer of each neighbour's. */
  private gather(world: World, at: SectionPos, section: Section): number {
    const { codes, own } = this;
    spread(section, own);
    let highest = 0;
    for (let cell = 0; cell < 4096; cell += 1) {
      const code = own[cell] ?? MISSING;
      codes[((cell >> 8) + 1) * LAYER + (((cell >> 4) & 15) + 1) * LONG + (cell & 15) + 1] = code;
      highest = Math.max(highest, code);
    }
    TOWARDS.forEach(([dx, dy, dz], side) => {
      const beside = world.around({ x: at.x + dx, y: at.y + dy, z: at.z + dz });
      const known = typeof beside !== "string";
      const nothing = beside === "outside" ? OUTSIDE : MISSING;
      // The neighbour's layer that touches this section, and where it goes.
      const out = OUT[side] ?? 0;
      const near = side & 1 ? 0 : 15;
      const place = [1, 1, 1];
      const cell = [0, 0, 0];
      for (let u = 0; u < 16; u += 1) {
        for (let v = 0; v < 16; v += 1) {
          cell[ALONG[side] ?? 0] = u;
          cell[DOWN[side] ?? 0] = v;
          cell[out] = near;
          const [x = 0, y = 0, z = 0] = cell;
          const code = known ? codeIn(beside, (y << 8) | (z << 4) | x) : nothing;
          for (let axis = 0; axis < 3; axis += 1) {
            place[axis] = (cell[axis] ?? 0) + 1;
          }
          place[out] = side & 1 ? 17 : 0;
          codes[(place[1] ?? 0) * LAYER + (place[2] ?? 0) * LONG + (place[0] ?? 0)] = code;
          if (known) {
            highest = Math.max(highest, code);
          }
        }
      }
    });
    // Above the four beside it: only whether water stands there, for `fluid`.
    for (const side of [2, 3, 4, 5]) {
      const [dx, , dz] = TOWARDS[side] ?? TOWARDS[0];
      const above = world.around({ x: at.x + dx, y: at.y + 1, z: at.z + dz });
      for (let n = 0; n < 16; n += 1) {
        const x = dx === 0 ? n : dx < 0 ? 15 : 0;
        const z = dz === 0 ? n : dz < 0 ? 15 : 0;
        codes[
          17 * LAYER +
            (dz === 0 ? n + 1 : dz < 0 ? 0 : 17) * LONG +
            (dx === 0 ? n + 1 : dx < 0 ? 0 : 17)
        ] = typeof above === "string" ? MISSING : codeIn(above, (z << 4) | x);
      }
    }
    return highest;
  }

  private draw(coarse: boolean): void {
    this.solid.clear();
    this.blended.clear();
    for (const sides of this.sides) {
      sides.fill(0);
    }
    for (let cell = 0; cell < 4096; cell += 1) {
      const x = cell & 15;
      const y = cell >> 8;
      const z = (cell >> 4) & 15;
      const at = (y + 1) * LAYER + (z + 1) * LONG + x + 1;
      const code = this.codes[at] ?? MISSING;
      const look = this.looks.of(code);
      if (look.kind === "missing" || look.kind === "hidden") {
        continue;
      }
      const cube = coarse && look.kind === "block";
      this.borders(cell, at, cube ? ALL_SIDES : (this.looks.hides[code] ?? 0));
      if (look.kind === "nothing") {
        continue;
      }
      if (cube) {
        this.box(cell, at, code, [0, 0, 0, BOX_PARTS, BOX_PARTS, BOX_PARTS], look.fromAbove, false);
        continue;
      }
      if (look.faces !== undefined) {
        this.faces(cell, at, code, look.faces);
      }
      for (const box of look.boxes) {
        this.box(cell, at, code, box, look.colour, look.seeThrough);
      }
      if (look.fluid !== "none") {
        this.fluid(cell, at, code, look, look.fluid);
      }
    }
    this.merge();
  }

  /** The sides on which an open place borders on what isn't known or can't be seen. */
  private borders(cell: number, at: number, covered: number): void {
    for (const side of EVERY_SIDE) {
      const beside = this.codes[at + (STEPS[side] ?? 0)] ?? OUTSIDE;
      if (beside === AIR || beside === OUTSIDE || (covered >> side) & 1) {
        continue;
      }
      const { kind } = this.looks.of(beside);
      if (kind === "missing" || kind === "hidden") {
        // It's drawn from this section's side of the border, so that a chunk that isn't there
        // needs no faces of its own. It looks back at the open place: the side across.
        this.side(across(side), cell, kind === "missing" ? KEY_UNKNOWN : KEY_UNSEEN);
      }
    }
  }

  /** Whether the neighbour on a side hides a face there. */
  private hidden(at: number, code: number, side: number): boolean {
    const beside = this.codes[at + (STEPS[side] ?? 0)] ?? OUTSIDE;
    const group = this.looks.groups[code] ?? 0;
    return (
      (((this.looks.hides[beside] ?? 0) >> across(side)) & 1) === 1 ||
      (group !== 0 && group === this.looks.groups[beside])
    );
  }

  /** Notes a whole side, to become one with its like; a third one on a side is added as it is. */
  private side(side: number, cell: number, key: number): void {
    for (const sides of this.sides) {
      if (sides[side * 4096 + cell] === 0) {
        sides[side * 4096 + cell] = key;
        return;
      }
    }
    this.whole(key, side, cell, 1, 1, this.sides.length * OUTWARDS);
  }

  private faces(
    cell: number,
    at: number,
    code: number,
    { first, count }: { first: number; count: number },
  ): void {
    const pack = this.looks.pack;
    if (pack === undefined) {
      return;
    }
    for (let face = first; face < first + count; face += 1) {
      const cull = pack.cull(face);
      if (cull !== NO_SIDE && this.hidden(at, code, cull)) {
        continue;
      }
      if (pack.plain(face) && cull !== NO_SIDE) {
        this.side(cull, cell, KEY_FACE | face);
      } else {
        this.face(face, pack.corners(face), cell);
      }
    }
  }

  /** Adds a face of the pack at a block, or with other corners over several. */
  private face(face: number, corners: ArrayLike<number>, cell: number): void {
    const pack = this.looks.pack;
    if (pack === undefined) {
      return;
    }
    const picture = pack.picture(face);
    const to = pack.translucent(face) ? this.blended : this.solid;
    const [x, y, z] = placeOf(cell);
    if (picture < this.pictures) {
      to.add(corners, x, y, z, picture, pack.shade(face), pack.tint(face));
    } else {
      const flat = times(pack.average(picture), pack.tint(face));
      to.add(corners, x, y, z, FLAT, pack.shade(face), flat);
    }
  }

  /** A box of a flat colour. */
  private box(
    cell: number,
    at: number,
    code: number,
    box: OutlineBox,
    colour: Rgb,
    seeThrough: boolean,
  ): void {
    const [x, y, z] = placeOf(cell);
    const scale = PARTS / BOX_PARTS;
    for (const side of EVERY_SIDE) {
      const out = OUT[side] ?? 0;
      // Whether this side of the box lies in its block's, and whether it's all of it.
      const edge =
        side & 1 ? box[(out + 3) as 3 | 4 | 5] === BOX_PARTS : box[out as 0 | 1 | 2] === 0;
      if (edge && this.hidden(at, code, side)) {
        continue;
      }
      const whole =
        edge &&
        [ALONG[side] ?? 0, DOWN[side] ?? 0].every(
          (axis) => box[axis as 0 | 1 | 2] === 0 && box[(axis + 3) as 3 | 4 | 5] === BOX_PARTS,
        );
      if (whole && !seeThrough) {
        this.side(side, cell, KEY_FLAT | packed(colour));
        continue;
      }
      const corners = this.corners;
      const unit = WHOLE_SIDES[side] ?? [];
      for (let n = 0; n < 12; n += 1) {
        const axis = n % 3;
        corners[n] = (box[(unit[n] === 0 ? axis : axis + 3) as 0] ?? 0) * scale;
      }
      corners.fill(0, 12);
      const to = seeThrough ? this.blended : this.solid;
      to.add(corners, x, y, z, FLAT, side, colour, seeThrough ? SEE_THROUGH_ALPHA : 255);
    }
  }

  /** The fluid in a block: level, as high as it stands, with sides down to a lower neighbour's. */
  private fluid(
    cell: number,
    at: number,
    code: number,
    look: BlockLook,
    fluid: "water" | "lava",
  ): void {
    const key = fluid === "water" ? KEY_WATER : KEY_LAVA;
    const heightAt = (place: number): number => {
      const beside = this.looks.of(this.codes[place] ?? OUTSIDE);
      return beside.kind === "block" && beside.fluid === fluid ? beside.height : 0;
    };
    /** How high it stands there: all the way up where there's more of it above. */
    const level = (place: number): number => {
      const height = heightAt(place);
      return height > 0 && heightAt(place + LAYER) > 0 ? 9 : height;
    };
    const filled = heightAt(at + LAYER) > 0;
    const high = filled ? 9 : look.height;
    const own = this.looks.hides[code] ?? 0;
    for (const side of EVERY_SIDE) {
      const beside = this.codes[at + (STEPS[side] ?? 0)] ?? OUTSIDE;
      const covered = ((this.looks.hides[beside] ?? 0) >> across(side)) & 1;
      if (side === 1) {
        // A block on top covers a surface only where the fluid reaches it.
        if (!filled && !((own >> 1) & 1)) {
          if (high === 8) {
            this.side(side, cell, key);
          } else {
            this.surface(fluid, cell, side, 0, high);
          }
        }
      } else if (!covered && !((own >> side) & 1)) {
        const low = side === 0 ? heightAt(at - LAYER) && 9 : level(at + (STEPS[side] ?? 0));
        if (low < high) {
          this.surface(fluid, cell, side, low, high);
        }
      }
    }
  }

  /** One side of a fluid between two heights, in ninths; its surface lies at the higher one. */
  private surface(
    fluid: "water" | "lava",
    cell: number,
    side: number,
    low: number,
    high: number,
    wide = 1,
    deep = 1,
  ): void {
    const corners = this.corners;
    const unit = WHOLE_SIDES[side] ?? [];
    const level = (ninths: number) => Math.round((ninths * PARTS) / 9);
    const top = level(high);
    const bottom = side === 1 ? top : level(low);
    for (let corner = 0; corner < 4; corner += 1) {
      const at = corner * 3;
      const upper = unit[at + 1] !== 0;
      corners[at] = (unit[at] ?? 0) * wide;
      corners[at + 1] = side === 0 ? 0 : upper ? top : bottom;
      corners[at + 2] = (unit[at + 2] ?? 0) * deep;
      corners[12 + corner * 2] = (unit[12 + corner * 2] ?? 0) * wide;
      corners[13 + corner * 2] =
        side < 2 ? (unit[13 + corner * 2] ?? 0) * deep : PARTS - (corners[at + 1] ?? 0);
    }
    const [x, y, z] = placeOf(cell);
    const pack = this.looks.pack;
    const picture = pack === undefined ? NO_PICTURE : fluid === "water" ? pack.water : pack.lava;
    const pictured = picture < this.pictures;
    const own = pack?.colour(fluid === "water" ? 3 : 6) ?? (fluid === "water" ? WATER : LAVA);
    const colour = pictured && fluid === "lava" ? WHITE : own;
    const to = fluid === "water" ? this.blended : this.solid;
    const alpha = fluid === "water" && !pictured ? WATER_ALPHA : 255;
    to.add(corners, x, y, z, pictured ? picture : FLAT, side, colour, alpha);
  }

  /** Makes one of equal whole sides that lie side by side. */
  private merge(): void {
    this.sides.forEach((sides, second) => {
      for (const side of EVERY_SIDE) {
        const along = [1, 256, 16][ALONG[side] ?? 0] ?? 1;
        const down = [1, 256, 16][DOWN[side] ?? 0] ?? 1;
        const out = [1, 256, 16][OUT[side] ?? 0] ?? 1;
        const from = side * 4096;
        for (let layer = 0; layer < 16; layer += 1) {
          for (let v = 0; v < 16; v += 1) {
            for (let u = 0; u < 16; u += 1) {
              const cell = layer * out + v * down + u * along;
              const key = sides[from + cell] ?? 0;
              if (key === 0) {
                continue;
              }
              let wide = 1;
              while (u + wide < 16 && sides[from + cell + wide * along] === key) {
                wide += 1;
              }
              let deep = 1;
              while (
                v + deep < 16 &&
                this.same(sides, from + cell + deep * down, along, wide, key)
              ) {
                deep += 1;
              }
              for (let dv = 0; dv < deep; dv += 1) {
                for (let du = 0; du < wide; du += 1) {
                  sides[from + cell + dv * down + du * along] = 0;
                }
              }
              this.whole(key, side, cell, wide, deep, second * OUTWARDS);
            }
          }
        }
      }
    });
  }

  private same(
    sides: Uint32Array,
    from: number,
    along: number,
    wide: number,
    key: number,
  ): boolean {
    for (let n = 0; n < wide; n += 1) {
      if (sides[from + n * along] !== key) {
        return false;
      }
    }
    return true;
  }

  /** Adds a side `wide` blocks along its picture and `deep` down it. */
  private whole(
    key: number,
    side: number,
    cell: number,
    wide: number,
    deep: number,
    outwards: number,
  ): void {
    const kind = key & KEY_KIND;
    if (kind === KEY_WATER || kind === KEY_LAVA) {
      this.surface(kind === KEY_WATER ? "water" : "lava", cell, side, 0, 8, wide, deep);
      return;
    }
    const face = kind === KEY_FACE ? key & KEY_REST : undefined;
    const unit =
      face === undefined ? (WHOLE_SIDES[side] ?? []) : (this.looks.pack?.corners(face) ?? []);
    const corners = this.corners;
    const longer = (value: number, count: number) =>
      value === 0 ? 0 : value + (count - 1) * PARTS;
    const along = ALONG[side] ?? 0;
    const down = DOWN[side] ?? 0;
    const border = kind === KEY_UNKNOWN || kind === KEY_UNSEEN;
    for (let corner = 0; corner < 4; corner += 1) {
      for (let axis = 0; axis < 3; axis += 1) {
        const value = unit[corner * 3 + axis] ?? 0;
        corners[corner * 3 + axis] =
          axis === along
            ? longer(value, wide)
            : axis === down
              ? longer(value, deep)
              : // A border's side belongs to the neighbour: it lies across the open place.
                (border ? PARTS - value : value) + (side & 1 ? outwards : -outwards);
      }
      corners[12 + corner * 2] = longer(unit[12 + corner * 2] ?? 0, wide);
      corners[13 + corner * 2] = longer(unit[13 + corner * 2] ?? 0, deep);
    }
    if (face !== undefined) {
      this.face(face, corners, cell);
      return;
    }
    const [x, y, z] = placeOf(cell);
    const picture = kind === KEY_UNKNOWN ? UNKNOWN : kind === KEY_UNSEEN ? UNSEEN : FLAT;
    this.solid.add(corners, x, y, z, picture, side, border ? WHITE : unpacked(key));
  }
}

/** Where a cell's corner is in its section, in parts. */
function placeOf(cell: number): readonly [number, number, number] {
  return [(cell & 15) * PARTS, (cell >> 8) * PARTS, ((cell >> 4) & 15) * PARTS];
}
