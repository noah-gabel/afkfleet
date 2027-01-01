// Four-cornered faces as the graphics card takes them: a corner is eight numbers of 16 bits.
import type { Rgb } from "../pack/pack";

/** What a corner takes: x, y, z, the picture, u, v, and two times two bytes of colour. */
export const CORNER = 8;
const QUAD = 4 * CORNER;
/** A quad's bytes. */
export const QUAD_BYTES = QUAD * 2;

/** The most quads of one section. Above, its blocks are drawn as plain cubes, which stay below. */
export const MAX_SECTION_QUADS = 65_536;

/** Instead of a picture's number: a flat colour, what isn't known, and what nobody can see. */
export const FLAT = -1;
export const UNKNOWN = -2;
export const UNSEEN = -3;

/** How bright each side is: down, up, north, south, west, east. */
const SHADES = [0.5, 1, 0.8, 0.8, 0.6, 0.6] as const;

/** Corners' numbers: x, y, z four times over, in 1/1024 of a block, then u, v four times over. */
export type Corners = ArrayLike<number>;

export class Quads {
  private data = new Int16Array(QUAD * 64);
  count = 0;

  /**
   * Adds a quad at x, y, z, in 1/1024 of a block from its section's corner. Once the section has
   * as many as it may, nothing is added, and `full` says so.
   */
  add(
    corners: Corners,
    x: number,
    y: number,
    z: number,
    picture: number,
    side: number,
    colour: Rgb,
    alpha = 255,
  ): void {
    if (this.count === MAX_SECTION_QUADS) {
      return;
    }
    if ((this.count + 1) * QUAD > this.data.length) {
      const larger = new Int16Array(this.data.length * 2);
      larger.set(this.data);
      this.data = larger;
    }
    const data = this.data;
    const shade = SHADES[side] ?? 1;
    const red = (colour[0] * shade) | 0;
    const green = (colour[1] * shade) | 0;
    const blue = (colour[2] * shade) | 0;
    let at = this.count * QUAD;
    for (let corner = 0; corner < 4; corner += 1) {
      data[at] = x + (corners[corner * 3] ?? 0);
      data[at + 1] = y + (corners[corner * 3 + 1] ?? 0);
      data[at + 2] = z + (corners[corner * 3 + 2] ?? 0);
      data[at + 3] = picture;
      data[at + 4] = corners[12 + corner * 2] ?? 0;
      data[at + 5] = corners[13 + corner * 2] ?? 0;
      data[at + 6] = red | (green << 8);
      data[at + 7] = blue | (alpha << 8);
      at += CORNER;
    }
    this.count += 1;
  }

  /** Whether no more fit. */
  get full(): boolean {
    return this.count === MAX_SECTION_QUADS;
  }

  clear(): void {
    this.count = 0;
  }

  /** The quads in a buffer of their own, to be handed over. */
  done(): Int16Array<ArrayBuffer> {
    return this.data.slice(0, this.count * QUAD);
  }
}
