// Reads a pack of textures: which faces each block state has, and the pictures on them. Its layout
// is the text at the top of `crates/fleet-textures/src/pack.rs`, version 1 (ADR-0077). It's read
// whole before any of it is used, so that whoever draws from it needs to check nothing: any bytes
// give a pack or nothing, and no more room than they take themselves.

/** Six sides, numbered as in the pack: down, up, north, south, west, east. */
export const SIDES = 6;
/** No neighbour's side hides this face. */
export const NO_SIDE = 255;
/** No picture. */
export const NO_PICTURE = 65_535;
/** A picture's width and height, in pixels, and its bytes. */
export const PICTURE_SIZE = 16;
const PICTURE = PICTURE_SIZE * PICTURE_SIZE * 4;

const VERSION = 1;
const MARK = 0x504b_4641; // `AFKP`, its first byte the lowest
const HEAD = 64;
const STATE = 16;
const FACE = 48;
const COLOURS = 8;

/** The bounds the crate holds itself to (its `limits.rs`): a pack beyond them isn't one of its. */
export const MAX_STATES = 65_536;
export const MAX_FACES = 524_288;
export const MAX_PICTURES = 2_048;
/** How far a corner may lie outside its block, and how far a picture goes on, in 1/1024. */
const FARTHEST = 4_096;

/** A colour: red, green and blue, 0 to 255. */
export type Rgb = readonly [number, number, number];

/** How a state is drawn. */
export interface StateLook {
  /** Nothing of its own, by its faces, or as its outline in `colour`. */
  readonly drawn: "nothing" | "faces" | "outline";
  /** The sides on which it hides a neighbour's face, a bit each. */
  readonly hides: number;
  readonly colour: Rgb;
  /** One sees through it, so a whole outline of it hides nothing. */
  readonly seeThrough: boolean;
  readonly fluid: "none" | "water" | "lava";
  /** How high the fluid stands, in ninths of a block. */
  readonly height: number;
  /** 0, or a group: no side is drawn between two blocks of one. */
  readonly group: number;
  /** Its faces, by their numbers. */
  readonly first: number;
  readonly count: number;
}

export class Pack {
  readonly states: number;
  readonly pictures: number;
  /** The pictures of the fluids, `NO_PICTURE` without one. */
  readonly water: number;
  readonly lava: number;
  private readonly bytes: Uint8Array;
  private readonly view: DataView;
  private readonly numbers: Int16Array;
  private readonly facesAt: number;
  private readonly picturesAt: number;

  private constructor(bytes: Uint8Array, view: DataView) {
    this.bytes = bytes;
    this.view = view;
    this.numbers = new Int16Array(bytes.buffer, 0, bytes.length >> 1);
    this.states = view.getUint32(12, true);
    this.pictures = view.getUint32(20, true);
    this.facesAt = HEAD + this.states * STATE;
    this.picturesAt = this.facesAt + view.getUint32(16, true) * FACE;
    this.water = view.getUint16(24, true);
    this.lava = view.getUint16(26, true);
  }

  /** The pack in `bytes`, if it is one and has as many states as were asked for. */
  static read(bytes: Uint8Array, states: number): Pack | undefined {
    if (bytes.length < HEAD || bytes.length % 16 !== 0) {
      return undefined;
    }
    const view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
    const four = (at: number) => view.getUint32(at, true);
    const faces = four(16);
    const pictures = four(20);
    if (
      four(0) !== MARK ||
      view.getUint16(4, true) !== VERSION ||
      view.getUint16(6, true) !== PICTURE_SIZE ||
      four(8) !== bytes.length ||
      four(12) !== states ||
      states > MAX_STATES ||
      faces > MAX_FACES ||
      pictures > MAX_PICTURES ||
      HEAD + states * STATE + faces * FACE + pictures * PICTURE !== bytes.length
    ) {
      return undefined;
    }
    // Numbers of two bytes are read through an array over the buffer, which has to begin with it.
    const own = bytes.slice();
    const pack = new Pack(own, new DataView(own.buffer));
    return pack.holds(faces) ? pack : undefined;
  }

  /** Whether everything in it is what its layout allows. */
  private holds(faces: number): boolean {
    const { bytes, view, numbers } = this;
    const isPicture = (number: number) => number < this.pictures;
    for (let state = 0; state < this.states; state += 1) {
      const at = HEAD + state * STATE;
      const [look = 8, hides = 64] = bytes.subarray(at + 6, at + 8);
      const [seeThrough = 2, fluid = 3, height = 9] = bytes.subarray(at + 11, at + 14);
      const count = view.getUint16(at + 4, true);
      if (
        look > 7 ||
        count > 0 !== (look === 1) ||
        view.getUint32(at, true) + count > faces ||
        hides > 63 ||
        seeThrough > 1 ||
        fluid > 2 ||
        height > 8 ||
        (fluid === 0) !== (height === 0)
      ) {
        return false;
      }
    }
    for (let face = 0; face < faces; face += 1) {
      const at = this.facesAt + face * FACE;
      const [shade = 6, cull = 6, colour = COLOURS, blend = 3, plain = 2] = bytes.subarray(at + 42);
      if (
        !isPicture(view.getUint16(at + 40, true)) ||
        shade >= SIDES ||
        (cull >= SIDES && cull !== NO_SIDE) ||
        colour >= COLOURS ||
        blend > 2 ||
        plain > 1
      ) {
        return false;
      }
      for (let n = at >> 1; n < (at + 40) >> 1; n += 1) {
        if (Math.abs(numbers[n] ?? 0) > FARTHEST) {
          return false;
        }
      }
    }
    return [this.water, this.lava].every((one) => one === NO_PICTURE || isPicture(one));
  }

  /**
   * Whether this is `before` with more behind it: every number of `before` says the same here. It
   * does when the same jar was asked for the same names and more (ADR-0077).
   */
  continues(before: Pack): boolean {
    const same = (from: number, to: number, count: number) => {
      for (let n = 0; n < count; n += 1) {
        if (this.bytes[to + n] !== before.bytes[from + n]) {
          return false;
        }
      }
      return true;
    };
    return (
      before.states <= this.states &&
      before.picturesAt - before.facesAt <= this.picturesAt - this.facesAt &&
      before.pictures <= this.pictures &&
      same(32, 32, HEAD - 32) &&
      same(HEAD, HEAD, before.states * STATE) &&
      same(before.facesAt, this.facesAt, before.picturesAt - before.facesAt) &&
      same(before.picturesAt, this.picturesAt, before.pictures * PICTURE) &&
      [
        [before.water, this.water],
        [before.lava, this.lava],
      ].every(([had, has]) => had === NO_PICTURE || had === has)
    );
  }

  /** How a state is drawn, by its place among the ones that were asked for. */
  look(state: number): StateLook {
    const at = HEAD + state * STATE;
    const byte = (offset: number) => this.bytes[at + offset] ?? 0;
    const look = byte(6);
    return {
      drawn: look === 0 ? "nothing" : look === 1 ? "faces" : "outline",
      hides: byte(7),
      colour: [byte(8), byte(9), byte(10)],
      seeThrough: byte(11) === 1,
      fluid: (["none", "water", "lava"] as const)[byte(12)] ?? "none",
      height: byte(13),
      group: this.view.getUint16(at + 14, true),
      first: this.view.getUint32(at, true),
      count: this.view.getUint16(at + 4, true),
    };
  }

  /**
   * A face's 20 numbers as they are in the pack: four corners of x, y, z, in 1/1024 of a block,
   * then each corner's place in the picture.
   */
  corners(face: number): Int16Array {
    const at = (this.facesAt + face * FACE) >> 1;
    return this.numbers.subarray(at, at + 20);
  }

  picture(face: number): number {
    return this.view.getUint16(this.facesAt + face * FACE + 40, true);
  }

  private one(face: number, offset: number): number {
    return this.bytes[this.facesAt + face * FACE + offset] ?? 0;
  }

  /** The side it's lit like. */
  shade(face: number): number {
    return this.one(face, 42);
  }

  /** The side whose neighbour hides it, or `NO_SIDE`. */
  cull(face: number): number {
    return this.one(face, 43);
  }

  /** What its picture is multiplied by. */
  tint(face: number): Rgb {
    return this.colour(this.one(face, 44));
  }

  /** Whether one sees through some of it. */
  translucent(face: number): boolean {
    return this.one(face, 45) === 2;
  }

  /** Whether it may be drawn as one with the same face of the next block. */
  plain(face: number): boolean {
    return this.one(face, 46) === 1;
  }

  /** A colour of the head: 3 is water's, 6 is lava's. */
  colour(number: number): Rgb {
    const at = 32 + number * 4;
    return [this.bytes[at] ?? 0, this.bytes[at + 1] ?? 0, this.bytes[at + 2] ?? 0];
  }

  /** The first pictures' pixels, one picture behind the other, in a buffer of their own. */
  pixels(pictures: number): Uint8Array<ArrayBuffer> {
    return this.bytes.slice(this.picturesAt, this.picturesAt + pictures * PICTURE);
  }

  /** What a picture looks like from far away: the colour its covering pixels have on average. */
  average(picture: number): Rgb {
    const from = this.picturesAt + picture * PICTURE;
    let [red, green, blue, covered] = [0, 0, 0, 0];
    for (let at = from; at < from + PICTURE; at += 4) {
      const covers = this.bytes[at + 3] ?? 0;
      red += (this.bytes[at] ?? 0) * covers;
      green += (this.bytes[at + 1] ?? 0) * covers;
      blue += (this.bytes[at + 2] ?? 0) * covers;
      covered += covers;
    }
    const mean = (sum: number) => Math.round(sum / Math.max(1, covered));
    return [mean(red), mean(green), mean(blue)];
  }
}
