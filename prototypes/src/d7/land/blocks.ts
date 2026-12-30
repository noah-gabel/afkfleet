// The blocks the made-up world is built of: what each looks like in flat colours of our own, and which of the
// game's textures it has where the user's own file brings them. Chests, signs and hoppers are plain boxes, as
// in the real view, which draws no block that has a model of its own (spike S3).

export const B = {
  air: 0,
  grass: 1,
  dirt: 2,
  path: 3,
  stone: 4,
  cobble: 5,
  planks: 6,
  log: 7,
  leaves: 8,
  water: 9,
  fence: 10,
  chest: 11,
  hopper: 12,
  sign: 13,
  quartz: 14,
  hay: 15,
  lamp: 16,
  melon: 17,
  bricks: 18,
  /** A bush stands in its place: it's drawn by itself, since it grows. */
  bush: 19,
} as const;
export type Block = (typeof B)[keyof typeof B];

export type Rgb = readonly [red: number, green: number, blue: number];
/** A box within a block, in sixteenths: from the first three to the last three. */
export type Box = readonly [number, number, number, number, number, number];

/** The names of the textures in names.json's `blocks`. */
export type Tile =
  | "grass-top"
  | "grass-side"
  | "dirt"
  | "path-top"
  | "path-side"
  | "stone"
  | "cobble"
  | "planks"
  | "log"
  | "log-top"
  | "leaves"
  | "quartz"
  | "hay"
  | "hay-top"
  | "melon"
  | "melon-top"
  | "bricks"
  | "bush-1"
  | "bush-2"
  | "bush-3";

export interface Look {
  /** Its flat colours. */
  top: Rgb;
  side: Rgb;
  /** Its textures, on top and beside; without them it keeps its flat colours. */
  tiles?: readonly [top: Tile, side: Tile];
  /** What a grey texture is coloured with (S3: one green for all grass). */
  tint?: { top?: Rgb; side?: Rgb };
  /** What it's made of where it doesn't fill its block. */
  boxes?: readonly Box[];
}

const rgb = (hex: number): Rgb => [
  ((hex >> 16) & 255) / 255,
  ((hex >> 8) & 255) / 255,
  (hex & 255) / 255,
];
const same = (hex: number) => ({ top: rgb(hex), side: rgb(hex) });

export const LOOKS: Readonly<Record<Block, Look | null>> = {
  [B.air]: null,
  [B.bush]: null,
  [B.grass]: {
    top: rgb(0x7fae5a),
    side: rgb(0x8f7350),
    tiles: ["grass-top", "grass-side"],
    tint: { top: [0.47, 0.74, 0.33] },
  },
  [B.dirt]: { ...same(0x8a6b4a), tiles: ["dirt", "dirt"] },
  [B.path]: {
    top: rgb(0xc2a772),
    side: rgb(0x8f7350),
    tiles: ["path-top", "path-side"],
    boxes: [[0, 0, 0, 16, 15, 16]],
  },
  [B.stone]: { ...same(0x8d9094), tiles: ["stone", "stone"] },
  [B.cobble]: { ...same(0x7b7f82), tiles: ["cobble", "cobble"] },
  [B.planks]: { ...same(0xb08d57), tiles: ["planks", "planks"] },
  [B.log]: { top: rgb(0xa98a55), side: rgb(0x5d4a30), tiles: ["log-top", "log"] },
  [B.leaves]: {
    ...same(0x4f8a3a),
    tiles: ["leaves", "leaves"],
    tint: { top: [0.36, 0.6, 0.2], side: [0.36, 0.6, 0.2] },
  },
  [B.water]: { ...same(0x3f76c9), boxes: [[0, 0, 0, 16, 14, 16]] },
  [B.fence]: {
    ...same(0xa07f4c),
    tiles: ["planks", "planks"],
    boxes: [[6, 0, 6, 10, 16, 10]],
  },
  [B.chest]: { top: rgb(0xb5802f), side: rgb(0x9a6a24), boxes: [[1, 0, 1, 15, 14, 15]] },
  [B.hopper]: {
    ...same(0x4b4d52),
    boxes: [
      [0, 10, 0, 16, 16, 16],
      [4, 4, 4, 12, 10, 12],
    ],
  },
  [B.sign]: {
    ...same(0xc09d63),
    tiles: ["planks", "planks"],
    boxes: [
      [7, 0, 7, 9, 9, 9],
      [0, 9, 7, 16, 16, 9],
    ],
  },
  [B.quartz]: { ...same(0xe6e1d6), tiles: ["quartz", "quartz"] },
  [B.hay]: { top: rgb(0xd0ab2e), side: rgb(0xb8922a), tiles: ["hay-top", "hay"] },
  [B.lamp]: { ...same(0xf3dfa0) },
  [B.melon]: { top: rgb(0x8fa53a), side: rgb(0x6f9430), tiles: ["melon-top", "melon"] },
  [B.bricks]: { ...same(0x9a9a98), tiles: ["bricks", "bricks"] },
};

/** Whether a face behind it can't be seen. */
export const isSolid = (block: Block): boolean => {
  const look = LOOKS[block];
  return look !== null && look.boxes === undefined;
};
/** Whether somebody can't walk through it, nor see through it. */
export const isWall = (block: Block): boolean => isSolid(block) && block !== B.leaves;

/** How a bush looks in flat colours, by its stage: how wide and high it is, and whether its berries show. */
export const BUSHES: Readonly<
  Record<1 | 2 | 3, { wide: number; high: number; colour: Rgb; tile: Tile; ripe: boolean }>
> = {
  1: { wide: 7, high: 6, colour: rgb(0x4d7c3f), tile: "bush-1", ripe: false },
  2: { wide: 12, high: 11, colour: rgb(0x3f7440), tile: "bush-2", ripe: false },
  3: { wide: 14, high: 14, colour: rgb(0x3b6d3d), tile: "bush-3", ripe: true },
};

/** Players and animals are plain boxes with a name, in colours of our own. */
export type Being = "player" | "hidden" | "bot" | "cow" | "zombie" | "stand";
export interface Part {
  box: Box;
  colour: Rgb;
}
/** The body's boxes in sixteenths of a block, its middle at 0 and facing north. */
export const BODIES: Readonly<Record<Being, readonly Part[]>> = {
  player: person(rgb(0xd9a77c), rgb(0x3f6fb0), rgb(0x3a4157)),
  bot: person(rgb(0xe2b48a), rgb(0xb8433f), rgb(0x4a3a35)),
  zombie: person(rgb(0x5f8f4a), rgb(0x3f8f8c), rgb(0x46427a)),
  /** A player nobody sees in the game: pale, where the tuning panel shows them at all. */
  hidden: person(rgb(0xe9eef0), rgb(0xd3dcdf), rgb(0xc0cacd)),
  stand: [
    { box: [-6, 0, -6, 6, 1, 6], colour: rgb(0x9a9a96) },
    { box: [-1, 1, -1, 1, 26, 1], colour: rgb(0x9b7b4a) },
    { box: [-6, 20, -1, 6, 22, 1], colour: rgb(0x8d6f42) },
  ],
  cow: [
    { box: [-6, 11, -10, 6, 21, 8], colour: rgb(0x5a4334) },
    { box: [-4, 13, -16, 4, 21, -10], colour: rgb(0x6b5140) },
    { box: [-3, 13, -17, 3, 16, -16], colour: rgb(0xd8c2b0) },
    { box: [-6, 0, -9, -2, 11, -5], colour: rgb(0x4a372b) },
    { box: [2, 0, -9, 6, 11, -5], colour: rgb(0x4a372b) },
    { box: [-6, 0, 3, -2, 11, 7], colour: rgb(0x4a372b) },
    { box: [2, 0, 3, 6, 11, 7], colour: rgb(0x4a372b) },
  ],
};

function person(skin: Rgb, shirt: Rgb, legs: Rgb): readonly Part[] {
  const hair: Rgb = [legs[0] * 0.7, legs[1] * 0.7, legs[2] * 0.7];
  return [
    { box: [-4, 0, -2, 0, 12, 2], colour: legs },
    { box: [0, 0, -2, 4, 12, 2], colour: [legs[0] * 0.9, legs[1] * 0.9, legs[2] * 0.9] },
    { box: [-4, 12, -2, 4, 24, 2], colour: shirt },
    { box: [-7, 12, -2, -4, 24, 2], colour: skin },
    { box: [4, 12, -2, 7, 24, 2], colour: skin },
    { box: [-4, 24, -4, 4, 30, 4], colour: skin },
    { box: [-4, 30, -4, 4, 32, 4], colour: hair },
    // Two dark eyes, so it's seen which way it looks.
    { box: [-3, 27, -4.4, -1, 28, -4], colour: [0.12, 0.12, 0.16] },
    { box: [1, 27, -4.4, 3, 28, -4], colour: [0.12, 0.12, 0.16] },
  ];
}
