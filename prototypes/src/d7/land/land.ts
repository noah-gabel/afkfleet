// The made-up world, by code and the same in every option: a sweet berry farm with a nook the bot stands in, a
// field with a cow beside it, a path to the south, and meadow all around, as far as anybody goes. And a second,
// small one, the lobby. Every block is a function of its place, and of the time where it changes, so nothing is
// stored. North is towards smaller z.
import { FARM_WORLD } from "../../shared/world/post";
import { B, type Block } from "./blocks";

/** `hole`: the farm world again, with a shaft in its ground under whoever fell into it. */
export type LandId = "farm" | "lobby" | "hole";
export const landOf = (world: string): LandId => (world === FARM_WORLD ? "farm" : "lobby");

export interface Land {
  /** The lowest and the highest block that's ever drawn. */
  from: number;
  to: number;
  /** The highest block of the ground there; null where there's none. */
  groundAt: (x: number, z: number) => number | null;
  blockAt: (x: number, y: number, z: number, now: number) => Block;
  /** The bushes, each with where it stands. */
  bushes: readonly { x: number; y: number; z: number }[];
  /** Where a block changes now and then. */
  changes: readonly { x: number; z: number }[];
}

export const GROUND = 63;

type Area = readonly [west: number, north: number, east: number, south: number];
const isIn = ([west, north, east, south]: Area, x: number, z: number): boolean =>
  x >= west && x <= east && z >= north && z <= south;
const isEdge = ([west, north, east, south]: Area, x: number, z: number): boolean =>
  isIn([west, north, east, south], x, z) &&
  (x === west || x === east || z === north || z === south);

const FARM: Area = [119, -313, 145, -286];
const FIELD: Area = [145, -313, 162, -286];
/** The nook: a wall to the north and a low roof over the place the bot stands on. */
const ROOF: Area = [126, -302, 137, -295];
const ROOF_Y = 67;
const WALL: Area = [127, -301, 136, -301];
const POSTS: readonly (readonly [number, number])[] = [
  [126, -295],
  [137, -295],
  [126, -302],
  [137, -302],
];
/** The strip of water behind the wall. */
const WATER: Area = [121, -308, 143, -308];
/** From the nook through the gate to the south. */
const PATH: Area = [131, -294, 132, -236];
const GATE: Area = [131, -286, 132, -286];
/** Around all of it the meadow is flat, along the path as well. */
const FLAT: Area = [114, -319, 168, -236];

/** A melon beside the path, which is picked and grows again. */
const MELON = { x: 138, z: -291 };

const TREES: readonly (readonly [x: number, z: number])[] = [
  [113, -297],
  [116, -281],
  [150, -280],
  [139, -319],
  [122, -320],
  [166, -301],
  [106, -309],
  [140, -262],
  [122, -254],
];

/** The rows of bushes: in front of the bot, behind the wall on both sides of the water, and beside the nook. */
const ROWS: readonly Area[] = [
  [128, -300, 135, -300],
  [121, -304, 143, -304],
  [121, -306, 143, -306],
  [121, -310, 143, -310],
  [121, -312, 143, -312],
  [121, -300, 121, -288],
  [123, -300, 123, -288],
  [140, -300, 140, -288],
  [142, -300, 142, -288],
];
const isBush = (x: number, z: number): boolean => ROWS.some((row) => isIn(row, x, z));

/** The meadow: flat around the farm, and gentle hills further off. */
function farmGround(x: number, z: number): number {
  const [west, north, east, south] = FLAT;
  const away = Math.max(west - x, x - east, north - z, z - south, 0);
  if (away === 0) {
    return GROUND;
  }
  const hill = 1.6 + 1.7 * Math.sin(x / 11 + z / 17) + 1.3 * Math.sin(z / 9 - x / 23);
  return GROUND + Math.max(0, Math.round(hill * Math.min(1, away / 14)));
}

function treeAt(x: number, y: number, z: number): Block {
  for (const [tx, tz] of TREES) {
    const [dx, dz] = [Math.abs(x - tx), Math.abs(z - tz)];
    if (dx > 2 || dz > 2) {
      continue;
    }
    const up = y - farmGround(tx, tz);
    if (dx === 0 && dz === 0 && up >= 1 && up <= 4) {
      return B.log;
    }
    const isCorner = dx === 2 && dz === 2;
    if (((up === 3 || up === 4) && !isCorner) || (up === 5 && dx + dz <= 1)) {
      return B.leaves;
    }
  }
  return B.air;
}

/** What people built on the farm's flat ground. */
function builtAt(x: number, y: number, z: number, now: number): Block {
  if (y === ROOF_Y && isIn(ROOF, x, z)) {
    return B.planks;
  }
  if (y < ROOF_Y) {
    if (POSTS.some(([px, pz]) => px === x && pz === z)) {
      return B.log;
    }
    if (isIn(WALL, x, z)) {
      return B.bricks;
    }
  }
  if (y !== GROUND + 1) {
    return y === GROUND + 2 && x === 125 && z === -291 ? B.hay : B.air;
  }
  if (isBush(x, z)) {
    return B.bush;
  }
  if ((x === 125 && (z === -291 || z === -290)) || (x === 126 && z === -290)) {
    return B.hay;
  }
  if (x === MELON.x && z === MELON.z) {
    return isMelonThere(now) ? B.melon : B.air;
  }
  if (x === 136 && z === -299) {
    return B.chest;
  }
  if (x === 136 && z === -298) {
    return B.hopper;
  }
  if (x === 129 && z === -285) {
    return B.sign;
  }
  return !isIn(GATE, x, z) && (isEdge(FARM, x, z) || isEdge(FIELD, x, z)) ? B.fence : B.air;
}

const isMelonThere = (now: number): boolean => ((now % 34) + 34) % 34 < 22;

const farm: Land = {
  from: GROUND - 2,
  to: GROUND + 11,
  groundAt: farmGround,
  blockAt: (x, y, z, now) => {
    const ground = farmGround(x, z);
    if (y < ground) {
      return y < ground - 2 ? B.stone : B.dirt;
    }
    if (y === ground) {
      return isIn(WATER, x, z)
        ? B.water
        : isIn(PATH, x, z)
          ? B.path
          : isIn(ROOF, x, z)
            ? B.cobble
            : B.grass;
    }
    const built = ground === GROUND ? builtAt(x, y, z, now) : B.air;
    return built === B.air ? treeAt(x, y, z) : built;
  },
  bushes: ROWS.flatMap(([west, north, east, south]) =>
    Array.from({ length: (east - west + 1) * (south - north + 1) }, (_, at) => ({
      x: west + (at % (east - west + 1)),
      y: GROUND + 1,
      z: north + Math.floor(at / (east - west + 1)),
    })),
  ),
  changes: [MELON],
};

/** A round floor in the open sky, with a low wall, four lamps and a gate nobody goes through. */
const LOBBY_GROUND = 64;
const LOBBY_WIDE = 20;
const lobby: Land = {
  from: LOBBY_GROUND - 1,
  to: LOBBY_GROUND + 6,
  groundAt: (x, z) => (Math.hypot(x, z) <= LOBBY_WIDE ? LOBBY_GROUND : null),
  blockAt: (x, y, z) => {
    const far = Math.hypot(x, z);
    const up = y - LOBBY_GROUND;
    if (far > LOBBY_WIDE || up < -1) {
      return B.air;
    }
    if (up <= 0) {
      return far > 17 || (x + z) % 6 === 0 ? B.bricks : B.quartz;
    }
    if (far > 19) {
      return up === 1 ? B.bricks : B.air;
    }
    if (Math.abs(x) === 9 && Math.abs(z) === 9) {
      return up <= 3 ? B.quartz : up === 4 ? B.lamp : B.air;
    }
    if (z === -15 && Math.abs(x) <= 2 && up <= 5) {
      return Math.abs(x) === 2 || up === 5 ? B.stone : B.air;
    }
    return B.air;
  },
  bushes: [],
  changes: [],
};

const LANDS: Readonly<Record<Exclude<LandId, "hole">, Land>> = { farm, lobby };

/** The farm world with a shaft at (`x`, `z`), three blocks wide and down to where somebody stands at `y`. */
function holeAt(x: number, y: number, z: number): Land {
  const isShaft = (bx: number, by: number, bz: number) =>
    Math.abs(bx - x) <= 1 && Math.abs(bz - z) <= 1 && by >= y && by <= GROUND;
  return {
    ...farm,
    from: y - 2,
    groundAt: (bx, bz) =>
      Math.abs(bx - x) <= 1 && Math.abs(bz - z) <= 1 ? y - 1 : farm.groundAt(bx, bz),
    blockAt: (bx, by, bz, now) =>
      isShaft(bx, by, bz) ? B.air : by < y - 2 ? B.stone : farm.blockAt(bx, by, bz, now),
  };
}
const holes = new Map<string, Land>();

/** The land of a scene: there's one shaft at a time, and it's where the bot is. */
export function landIn({
  land,
  bot,
}: {
  land: LandId;
  bot: { x: number; y: number; z: number };
}): Land {
  if (land !== "hole") {
    return LANDS[land];
  }
  const at = [bot.x, bot.y, bot.z].map(Math.floor);
  const key = at.join(" ");
  const known = holes.get(key);
  if (known !== undefined) {
    return known;
  }
  const [x = 0, y = 0, z = 0] = at;
  const made = holeAt(x, y, z);
  holes.clear();
  holes.set(key, made);
  return made;
}

/** Something like chance that's the same every time, from 0 up to 1, by where it is. */
export function chanceAt(x: number, z: number): number {
  const mixed = Math.sin(x * 127.1 + z * 311.7) * 43_758.5453;
  return mixed - Math.floor(mixed);
}

/** How far a bush has grown: the ones the bot stands at are picked all the time, the others now and then. */
export function stageAt(x: number, z: number, now: number, isPicked: boolean): 1 | 2 | 3 {
  const isNear = z === -300;
  const takes = isNear ? 14 : 110;
  // Nobody picks while the job waits: they ripen, and stay so.
  if (isNear && !isPicked) {
    return 3;
  }
  const at = (now / takes + chanceAt(x, z)) % 1;
  return isNear ? (at < 0.6 ? 2 : 3) : at < 0.25 ? 1 : at < 0.6 ? 2 : 3;
}

/** The first of the blocks over (`x`, `z`) from `y` up that's a roof; null under the open sky. */
export function roofOver(land: Land, x: number, y: number, z: number, now: number): number | null {
  for (let up = y; up <= land.to; up += 1) {
    if (land.blockAt(x, up, z, now) !== B.air) {
      return up;
    }
  }
  return null;
}

/** The highest block of the farm world's ground at a place somebody stands at. */
export const farmHeight = (x: number, z: number): number =>
  farmGround(Math.floor(x), Math.floor(z));
