// What each code of a picture looks like: from the pack of textures where there is one, else as
// its outline's boxes in a flat colour (ADR-0078). **This is the one place that decides a block's
// shape:** a chest, a sign or a banner is a plain box here because the pack gives it no faces, and
// a later shape of its own (P18.15 to P18.19) begins in `lookOf`.
import { AIR, HIDDEN, MARKS, MISSING } from "../form/caps";
import type { Name, OutlineBox } from "../form/message";
import { MAX_STATES, NO_PICTURE, type Pack, type Rgb, SIDES } from "../pack/pack";

/** A code no picture has: what lies past the picture's edge. */
export const OUTSIDE = 65_535;

/** All six sides. */
export const ALL_SIDES = 0b111111;
/** An outline's numbers are 1/32 of a block. */
export const BOX_PARTS = 32;
/** A source's fluid stands 8 ninths high. */
const FULL = 8;

/** What's drawn of a block. */
export type Look =
  /** Nothing: air, or a block nobody sees. */
  | { readonly kind: "nothing" }
  /**
   * What isn't known, or is there and can't be seen: both are drawn as what they are, where an
   * open place borders on them, and never as air or as a block.
   */
  | { readonly kind: "missing" }
  | { readonly kind: "hidden" }
  | {
      readonly kind: "block";
      /** The sides on which it hides a neighbour's face, a bit each. */
      readonly hides: number;
      /** The sides its outline fills, whatever it looks like: nobody gets through there. */
      readonly closes: number;
      /** 0, or a group: no side is drawn between two blocks of one. */
      readonly group: number;
      readonly fluid: "none" | "water" | "lava";
      /** How high the fluid stands, in ninths. */
      readonly height: number;
      /** Its faces in the pack; where it has none, its boxes. */
      readonly faces: { readonly first: number; readonly count: number } | undefined;
      readonly boxes: readonly OutlineBox[];
      /** The boxes' colour. */
      readonly colour: Rgb;
      /** One sees through its boxes. */
      readonly seeThrough: boolean;
      /** Its colour on the map. */
      readonly fromAbove: Rgb;
    };

export type BlockLook = Extract<Look, { kind: "block" }>;

/** Air, and what lies over the highest place there is. */
export const NOTHING: Look = { kind: "nothing" };
const IS_MISSING: Look = { kind: "missing" };
const IS_HIDDEN: Look = { kind: "hidden" };

/** Water and lava without a picture: the colours the pack's head has for them. */
export const WATER: Rgb = [0x33, 0x66, 0xff];
export const LAVA: Rgb = [0xe0, 0x80, 0x20];

/** A block that has a name and no outline: something is there, and this says no more. */
const SOMETHING: OutlineBox = [10, 0, 10, 22, 12, 22];

/** The sides of its block that a box covers whole. */
function covers([ax, ay, az, bx, by, bz]: OutlineBox): number {
  const x = ax <= 0 && bx >= BOX_PARTS;
  const y = ay <= 0 && by >= BOX_PARTS;
  const z = az <= 0 && bz >= BOX_PARTS;
  const sides = [
    x && z && ay <= 0,
    x && z && by >= BOX_PARTS,
    x && y && az <= 0,
    x && y && bz >= BOX_PARTS,
    y && z && ax <= 0,
    y && z && bx >= BOX_PARTS,
  ];
  return sides.reduce((bits, covered, side) => bits | (covered ? 1 << side : 0), 0);
}

/** A colour multiplied by another. */
export function times([r, g, b]: Rgb, [s, t, u]: Rgb): Rgb {
  return [(r * s) / 255, (g * t) / 255, (b * u) / 255];
}

/**
 * A grey of a block's own, while no pack says its colour: blocks can be told apart, and none
 * claims a colour it may not have.
 */
function grey(text: string): Rgb {
  const block = text.split("[")[0] ?? "";
  let hash = 0;
  for (let n = 0; n < block.length; n += 1) {
    hash = (Math.imul(hash, 31) + block.charCodeAt(n)) >>> 0;
  }
  const light = 104 + (hash % 8) * 12;
  return [light, light, light];
}

/** The fluid a state is, by its name alone. */
function fluidNamed(text: string): { fluid: "water" | "lava"; height: number } | undefined {
  const named = /^minecraft:(water|lava|bubble_column)(?:\[(?:.*,)?level=(\d+).*\])?/.exec(text);
  if (named === null || !/^(?:\[|$)/.test(text.slice(`minecraft:${named[1]}`.length))) {
    return undefined;
  }
  const level = Number(named[2] ?? 0);
  const height = level > 0 && level < FULL ? FULL - level : FULL;
  return { fluid: named[1] === "lava" ? "lava" : "water", height };
}

/** A block drawn as its outline. */
function boxed(
  name: Name,
  colour: Rgb,
  seeThrough: boolean,
  more: Partial<BlockLook> = {},
): BlockLook {
  const boxes = name.outline.length === 0 ? [SOMETHING] : name.outline;
  return {
    kind: "block",
    hides: seeThrough ? 0 : boxes.reduce((sides, box) => sides | covers(box), 0),
    // One doesn't see through lava, and what an agent tells ends at it (ADR-0076, F10).
    closes:
      more.fluid === "lava"
        ? ALL_SIDES
        : name.outline.reduce((sides, box) => sides | covers(box), 0),
    group: 0,
    fluid: "none",
    height: 0,
    faces: undefined,
    boxes,
    colour,
    seeThrough,
    fromAbove: colour,
    ...more,
  };
}

/** How a fluid looks from above: its picture's colour, or the one the pack has for it. */
function fluidColour(fluid: "water" | "lava", pack: Pack | undefined): Rgb {
  if (pack === undefined) {
    return fluid === "water" ? WATER : LAVA;
  }
  const picture = fluid === "water" ? pack.water : pack.lava;
  const own = pack.colour(fluid === "water" ? 3 : 6);
  if (picture === NO_PICTURE) {
    return own;
  }
  return fluid === "water" ? times(pack.average(picture), own) : pack.average(picture);
}

/** What the state called `name` looks like; `state` is its number in the pack, if it has one. */
function lookOf(name: Name, pack: Pack | undefined, state: number | undefined): Look {
  if (name.text === "") {
    return IS_MISSING;
  }
  if (pack === undefined || state === undefined || state >= pack.states) {
    const fluid = fluidNamed(name.text);
    return fluid === undefined
      ? boxed(name, grey(name.text), false)
      : boxed(name, WATER, true, {
          ...fluid,
          boxes: [],
          fromAbove: fluidColour(fluid.fluid, pack),
        });
  }
  const look = pack.look(state);
  const { group, fluid, height, first, count } = look;
  if (look.drawn === "nothing" && fluid === "none") {
    return NOTHING;
  }
  if (look.drawn === "outline") {
    return boxed(name, look.colour, look.seeThrough, { group, fluid, height });
  }
  const more = { group, fluid, height, boxes: [] };
  if (look.drawn === "nothing") {
    const fromAbove = fluid === "none" ? look.colour : fluidColour(fluid, pack);
    return boxed(name, look.colour, true, { ...more, fromAbove });
  }
  let top = first;
  for (let face = first; face < first + count; face += 1) {
    if (pack.shade(face) === 1) {
      top = face;
      break;
    }
  }
  return boxed(name, look.colour, look.seeThrough, {
    ...more,
    hides: look.hides,
    faces: { first, count },
    fromAbove: times(pack.average(pack.picture(top)), pack.tint(top)),
  });
}

/**
 * What every code of a picture looks like. The names are kept in a list of their own, which only
 * grows while pictures come and go: so one pack serves them all, and a new picture of the same
 * place has its textures from its first moment.
 */
export class Looks {
  private looks: Look[] = [];
  private names: readonly Name[] = [];
  private listed: string[] = [];
  private lists = 0;
  private numbers = new Map<string, number>();
  /** The sides on which each code hides a neighbour's face: read for every side of every block. */
  readonly hides = new Uint8Array(OUTSIDE + 1);
  readonly groups = new Uint16Array(OUTSIDE + 1);
  /** The sides on which each code ends the space beside it, whatever its textures are. */
  readonly closes = new Uint8Array(OUTSIDE + 1).fill(ALL_SIDES);
  private dressed: Pack | undefined;

  constructor() {
    // What isn't known has no side one sees through, so nothing is drawn towards it.
    this.hides[OUTSIDE] = ALL_SIDES;
    this.start([]);
  }

  get pack(): Pack | undefined {
    return this.dressed;
  }

  /** The names a pack is asked for, in its states' order. */
  get texts(): readonly string[] {
    return this.listed;
  }

  /** Which list `texts` is: a number in one list means another state in the next. */
  get list(): number {
    return this.lists;
  }

  /** Another picture's names, which may grow. */
  start(names: readonly Name[]): void {
    if (this.listed.length > MAX_STATES / 2) {
      // No game has so many: they'd never all fit into one pack.
      this.listed = [];
      this.lists += 1;
      this.numbers.clear();
      this.dressed = undefined;
    }
    this.looks = [];
    this.names = names;
    this.set(MISSING, IS_MISSING);
    this.set(AIR, NOTHING);
    this.set(HIDDEN, IS_HIDDEN);
    this.grow();
  }

  /** More names came. */
  grow(): void {
    for (let code = this.looks.length; code < MARKS + this.names.length; code += 1) {
      const text = this.names[code - MARKS]?.text ?? "";
      if (text !== "" && !this.numbers.has(text) && this.listed.length < MAX_STATES) {
        this.numbers.set(text, this.listed.length);
        this.listed.push(text);
      }
      this.put(code);
    }
  }

  /**
   * A pack came, or went, for the names up to its last state. Answers the lowest code that looks
   * different now.
   */
  dress(pack: Pack | undefined): number {
    const before = this.dressed;
    const had =
      pack !== undefined && before !== undefined && pack.continues(before) ? before.states : 0;
    this.dressed = pack;
    let lowest = OUTSIDE;
    for (let code = this.looks.length - 1; code >= MARKS; code -= 1) {
      const number = this.numbers.get(this.names[code - MARKS]?.text ?? "");
      if (number !== undefined && number >= had) {
        this.put(code);
        lowest = code;
      }
    }
    return lowest;
  }

  private put(code: number): void {
    const name = this.names[code - MARKS];
    if (name !== undefined) {
      this.set(code, lookOf(name, this.dressed, this.numbers.get(name.text)));
    }
  }

  private set(code: number, look: Look): void {
    this.looks[code] = look;
    this.hides[code] = look.kind === "block" ? look.hides : look.kind === "nothing" ? 0 : ALL_SIDES;
    this.groups[code] = look.kind === "block" ? look.group : 0;
    this.closes[code] =
      look.kind === "block" ? look.closes : look.kind === "nothing" ? 0 : ALL_SIDES;
  }

  /** What a code looks like; outside the picture there's nothing, and nothing is claimed. */
  of(code: number): Look {
    return this.looks[code] ?? (code === OUTSIDE ? NOTHING : IS_MISSING);
  }
}

/** Whether a look is a block that covers all its place. */
export function isFull(look: Look): look is BlockLook {
  return look.kind === "block" && look.hides === ALL_SIDES;
}

/** The side across from one. */
export function across(side: number): number {
  return side ^ 1;
}

/** Every side's number. */
export const EVERY_SIDE: readonly number[] = Array.from({ length: SIDES }, (_, side) => side);
