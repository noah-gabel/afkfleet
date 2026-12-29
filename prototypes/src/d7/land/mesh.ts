// Turns a chunk of the made-up world into triangles: only the faces somebody can see, and those of one kind
// that lie beside each other as one. Six numbers a corner: where it is, its colour, which way it faces, and
// its texture.
import { B, type Block, type Box, isSolid, LOOKS, type Rgb, type Tile } from "./blocks";
import { chanceAt, type Land } from "./land";

export const CHUNK = 16;
/** So many numbers has each corner: three for its place, three for its colour, its side and its texture. */
export const PER_CORNER = 8;

export interface Mesh {
  corners: Float32Array;
  indices: Uint32Array;
}

/** Where a texture lies in the pile of them; -1 where it's drawn in flat colours. */
export type TileAt = (tile: Tile) => number;

/** The six sides: which way each faces, and its two axes along the face. */
const SIDES = [
  { axis: 0, sign: 1, u: 2, v: 1 },
  { axis: 0, sign: -1, u: 2, v: 1 },
  { axis: 1, sign: 1, u: 0, v: 2 },
  { axis: 1, sign: -1, u: 0, v: 2 },
  { axis: 2, sign: 1, u: 0, v: 1 },
  { axis: 2, sign: -1, u: 0, v: 1 },
] as const;
type Triple = [number, number, number];

const WHITE: Rgb = [1, 1, 1];
/** In a texture's place, for the shader: a flat colour, a bush with berries, and what belongs to no block. */
const PLAIN = -1;
const BERRIES = -2;
const BODY = -3;
/** The side of a bush's crossed pictures: its colour says where on the picture a corner is. */
const CROSSED = 6;

class Builder {
  private readonly corners: number[] = [];
  private readonly indices: number[] = [];

  /** One rectangle on `side`, from `low` and as far as `high` along its two axes. */
  face(side: number, low: Triple, high: Triple, colour: Rgb, tile: number) {
    const one = SIDES[side];
    if (one === undefined) {
      return;
    }
    const first = this.corners.length / PER_CORNER;
    const at = one.sign === 1 ? high[one.axis] : low[one.axis];
    for (const [u, v] of [
      [low[one.u], low[one.v]],
      [high[one.u], low[one.v]],
      [high[one.u], high[one.v]],
      [low[one.u], high[one.v]],
    ] as const) {
      const corner: Triple = [0, 0, 0];
      corner[one.axis] = at;
      corner[one.u] = u;
      corner[one.v] = v;
      this.corners.push(...corner, ...colour, side, tile);
    }
    // Its front is the outside, so what's seen from behind is never drawn.
    const isTurned = (one.axis === 2) !== (one.sign === 1);
    const order = isTurned ? [0, 2, 1, 0, 3, 2] : [0, 1, 2, 0, 2, 3];
    this.indices.push(...order.map((corner) => first + corner));
  }

  box(low: Triple, high: Triple, top: Rgb, side: Rgb, tiles: readonly [number, number]) {
    for (let at = 0; at < SIDES.length; at += 1) {
      const isFlat = at === 2 || at === 3;
      this.face(at, low, high, isFlat ? top : side, isFlat ? tiles[0] : tiles[1]);
    }
  }

  mesh(): Mesh {
    return { corners: new Float32Array(this.corners), indices: new Uint32Array(this.indices) };
  }
}

const ends = (x: number, y: number, z: number, box: Box): [Triple, Triple] => [
  [x + box[0] / 16, y + box[1] / 16, z + box[2] / 16],
  [x + box[3] / 16, y + box[4] / 16, z + box[5] / 16],
];

/** What a block's top and side are painted with: its texture and what colours it, or a flat colour. */
function paintOf(block: Block, tileAt: TileAt) {
  const look = LOOKS[block];
  if (look === null) {
    return null;
  }
  const [top, side] = look.tiles === undefined ? [PLAIN, PLAIN] : look.tiles.map(tileAt);
  const has = top !== undefined && top >= 0;
  return {
    look,
    top: has ? (look.tint?.top ?? WHITE) : look.top,
    side: has ? (look.tint?.side ?? WHITE) : look.side,
    tiles: [top ?? PLAIN, side ?? PLAIN] as const,
  };
}

/** A fence's rails to the fences and walls beside it. */
function rails(
  build: Builder,
  land: Land,
  x: number,
  y: number,
  z: number,
  now: number,
  at: ReturnType<typeof paintOf>,
) {
  if (at === null) {
    return;
  }
  for (const [dx, dz] of [
    [1, 0],
    [0, 1],
  ] as const) {
    if (land.blockAt(x + dx, y, z + dz, now) !== B.fence) {
      continue;
    }
    for (const low of [6, 12]) {
      const [from, to] = ends(
        x,
        y,
        z,
        dx === 1 ? [10, low, 7, 22, low + 3, 9] : [7, low, 10, 9, low + 3, 22],
      );
      build.box(from, to, at.top, at.side, at.tiles);
    }
  }
}

/** The chunk whose first block is (`west`, `north`), at the time `now`. */
export function meshOf(land: Land, west: number, north: number, now: number, tileAt: TileAt): Mesh {
  const build = new Builder();
  const high = land.to - land.from + 1;
  // Every block once, with one more all around: whether a face is seen depends on what's beside it.
  const wide = CHUNK + 2;
  const blocks = new Uint8Array(wide * wide * (high + 2));
  const place = (x: number, y: number, z: number) => (y * wide + z) * wide + x;
  for (let y = 0; y < high + 2; y += 1) {
    for (let z = 0; z < wide; z += 1) {
      for (let x = 0; x < wide; x += 1) {
        blocks[place(x, y, z)] = land.blockAt(west + x - 1, land.from + y - 1, north + z - 1, now);
      }
    }
  }
  const blockAt = (x: number, y: number, z: number) =>
    (blocks[place(x + 1, y + 1, z + 1)] ?? B.air) as Block;
  const long: Triple = [CHUNK, high, CHUNK];
  for (const [side, { axis, sign, u, v }] of SIDES.entries()) {
    if (side === 3) {
      // Nobody looks at the world from below.
      roofsBelow(build, blockAt, long, [west, land.from, north], tileAt);
      continue;
    }
    const mask = new Uint8Array(long[u] * long[v]);
    for (let slice = 0; slice < long[axis]; slice += 1) {
      const at: Triple = [0, 0, 0];
      at[axis] = slice;
      for (let along = 0; along < long[v]; along += 1) {
        for (let across = 0; across < long[u]; across += 1) {
          at[u] = across;
          at[v] = along;
          const block = blockAt(at[0], at[1], at[2]);
          const next: Triple = [at[0], at[1], at[2]];
          next[axis] += sign;
          const isSeen = isSolid(block) && !isSolid(blockAt(next[0], next[1], next[2]));
          mask[along * long[u] + across] = isSeen ? block : B.air;
        }
      }
      rectangles(mask, long[u], long[v], (block, from, to) => {
        const paint = paintOf(block, tileAt);
        if (paint === null) {
          return;
        }
        const origin: Triple = [west, land.from, north];
        const [low, top]: [Triple, Triple] = [[...origin], [...origin]];
        low[axis] += slice;
        top[axis] += slice + 1;
        low[u] += from[0];
        low[v] += from[1];
        top[u] += to[0];
        top[v] += to[1];
        const isTop = axis === 1;
        build.face(side, low, top, isTop ? paint.top : paint.side, paint.tiles[isTop ? 0 : 1]);
      });
    }
  }
  // What doesn't fill its block, one by one.
  for (let y = 0; y < high; y += 1) {
    for (let z = 0; z < CHUNK; z += 1) {
      for (let x = 0; x < CHUNK; x += 1) {
        const paint = paintOf(blockAt(x, y, z), tileAt);
        for (const box of paint?.look.boxes ?? []) {
          if (paint !== null) {
            const [low, top] = ends(west + x, land.from + y, north + z, box);
            build.box(low, top, paint.top, paint.side, paint.tiles);
          }
        }
        if (blockAt(x, y, z) === B.fence) {
          rails(build, land, west + x, land.from + y, north + z, now, paint);
        }
      }
    }
  }
  return build.mesh();
}

/** The undersides somebody under a roof or a tree sees. */
function roofsBelow(
  build: Builder,
  blockAt: (x: number, y: number, z: number) => Block,
  [wide, high, deep]: Triple,
  [west, from, north]: Triple,
  tileAt: TileAt,
) {
  for (let y = 1; y < high; y += 1) {
    const mask = new Uint8Array(wide * deep);
    for (let z = 0; z < deep; z += 1) {
      for (let x = 0; x < wide; x += 1) {
        const block = blockAt(x, y, z);
        mask[z * wide + x] = isSolid(block) && !isSolid(blockAt(x, y - 1, z)) ? block : B.air;
      }
    }
    rectangles(mask, wide, deep, (block, low, top) => {
      const paint = paintOf(block, tileAt);
      if (paint !== null) {
        build.face(
          3,
          [west + low[0], from + y, north + low[1]],
          [west + top[0], from + y + 1, north + top[1]],
          paint.top,
          paint.tiles[0],
        );
      }
    });
  }
}

/** Puts what's alike and lies beside each other in `mask` together, and names each such rectangle once. */
function rectangles(
  mask: Uint8Array,
  wide: number,
  high: number,
  found: (block: Block, from: [number, number], to: [number, number]) => void,
) {
  for (let y = 0; y < high; y += 1) {
    for (let x = 0; x < wide; ) {
      const block = (mask[y * wide + x] ?? B.air) as Block;
      if (block === B.air) {
        x += 1;
        continue;
      }
      let right = x + 1;
      while (right < wide && mask[y * wide + right] === block) {
        right += 1;
      }
      let below = y + 1;
      const isAlike = (row: number) => {
        for (let at = x; at < right; at += 1) {
          if (mask[row * wide + at] !== block) {
            return false;
          }
        }
        return true;
      };
      while (below < high && isAlike(below)) {
        below += 1;
      }
      for (let row = y; row < below; row += 1) {
        mask.fill(B.air, row * wide + x, row * wide + right);
      }
      found(block, [x, y], [right, below]);
      x = right;
    }
  }
}

/** One bush: two crossed pictures of it, or a box of our own that shows its berries. */
export interface Plant {
  x: number;
  y: number;
  z: number;
  wide: number;
  high: number;
  colour: Rgb;
  tile: number;
  ripe: boolean;
}

export function plantsMesh(plants: readonly Plant[]): Mesh {
  const build = new Builder();
  const crossed: number[] = [];
  const order: number[] = [];
  for (const { x, y, z, wide, high, colour, tile, ripe } of plants) {
    if (tile < 0) {
      // Not all alike, or a row would look like a wall.
      const off = (chanceAt(x, z) - 0.5) * 2;
      const low = (16 - wide) / 2;
      const [from, to] = ends(x, y, z, [
        low + off,
        0,
        low - off,
        low + wide + off,
        high + off,
        low + wide - off,
      ]);
      build.box(from, to, colour, colour, ripe ? [BERRIES, BERRIES] : [PLAIN, PLAIN]);
      continue;
    }
    for (const [x0, z0, x1, z1] of [
      [0.15, 0.15, 0.85, 0.85],
      [0.85, 0.15, 0.15, 0.85],
    ] as const) {
      const first = crossed.length / PER_CORNER;
      for (const [part, up] of [
        [0, 0],
        [1, 0],
        [1, 1],
        [0, 1],
      ] as const) {
        crossed.push(
          x + x0 + (x1 - x0) * part,
          y + up,
          z + z0 + (z1 - z0) * part,
          part,
          up,
          0,
          CROSSED,
          tile,
        );
      }
      // From both sides.
      for (const corner of [0, 1, 2, 0, 2, 3, 0, 2, 1, 0, 3, 2]) {
        order.push(first + corner);
      }
    }
  }
  return crossed.length === 0
    ? build.mesh()
    : { corners: new Float32Array(crossed), indices: new Uint32Array(order) };
}

/** A player's, an animal's or a mob's boxes. */
export function bodyMesh(parts: readonly { box: Box; colour: Rgb }[]): Mesh {
  const build = new Builder();
  for (const { box, colour } of parts) {
    const [low, high] = ends(0, 0, 0, box);
    build.box(low, high, colour, colour, [BODY, BODY]);
  }
  return build.mesh();
}

/** The mark on the ground where the job's spot is: a frame, so what stands on it is still seen. */
export function markMesh(colour: Rgb): Mesh {
  const build = new Builder();
  for (const box of [
    [-13, 0, -13, 13, 1.4, -10],
    [-13, 0, 10, 13, 1.4, 13],
    [-13, 0, -10, -10, 1.4, 10],
    [10, 0, -10, 13, 1.4, 10],
  ] as const) {
    const [low, high] = ends(0, 0, 0, box);
    build.box(low, high, colour, colour, [BODY, BODY]);
  }
  return build.mesh();
}
