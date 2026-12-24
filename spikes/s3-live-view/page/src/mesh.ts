// From sections to quads: a face behind an opaque cube is left out, and (greedy) equal faces of
// plain cubes next to each other become one.
import type { World } from "./world";

/** The jar's part (textures/src/main.rs): a quad is
 * [layer, side that hides it or -1, facing, tinted, blend, 12 corner and 8 texture numbers]. */
export type Quad = [number, number, number, number, number, number[]];
export interface Pack {
  layers: number;
  water: number;
  lava: number;
  states: { [name: string]: [number[], number] };
  lists: Quad[][];
}

/** What the mesher needs to know of a state. */
interface Look {
  /** Hides the face of a neighbour behind it. */
  solid: boolean;
  quads: Quad[];
  /** One plain face a side, for greedy meshing: layer * 4 + tint per side; or nothing. */
  plain: number[] | undefined;
  fluid: 0 | 1 | 2;
  /** Hides the faces between two of its own kind (glass, leaves). */
  own: boolean;
  empty: boolean;
}

/** Down, up, north, south, west, east, as in textures/src/models.rs. */
const STEPS = [
  [0, -1, 0],
  [0, 1, 0],
  [0, 0, -1],
  [0, 0, 1],
  [-1, 0, 0],
  [1, 0, 0],
] as const;

/** What a quad takes: four corners of eight signed 16-bit numbers. */
const NUMBERS = 32;

export class Quads {
  data = new Int16Array(NUMBERS * 256);
  count = 0;
  /** A corner is x, y, z in 1/256 of a block and the facing; u, v in 1/256, the layer, the tint. */
  push(corner: number[], facing: number, layer: number, tint: number): void {
    if ((this.count + 1) * NUMBERS > this.data.length) {
      const larger = new Int16Array(this.data.length * 2);
      larger.set(this.data);
      this.data = larger;
    }
    let at = this.count * NUMBERS;
    for (let c = 0; c < 4; c += 1) {
      this.data[at] = (corner[c * 3] ?? 0) * 16;
      this.data[at + 1] = (corner[c * 3 + 1] ?? 0) * 16;
      this.data[at + 2] = (corner[c * 3 + 2] ?? 0) * 16;
      this.data[at + 3] = facing;
      this.data[at + 4] = (corner[12 + c * 2] ?? 0) * 16;
      this.data[at + 5] = (corner[13 + c * 2] ?? 0) * 16;
      this.data[at + 6] = layer;
      this.data[at + 7] = tint;
      at += 8;
    }
    this.count += 1;
  }
}

export interface Meshed {
  solid: Quads;
  blended: Quads;
}

/** Which tint a block takes: 1 grass, 2 leaves, 3 water, 4 redstone and the rest as they are. */
function tintOf(name: string): number {
  if (/^(water|bubble_column|water_cauldron)/.test(name)) return 3;
  if (/^redstone_wire/.test(name)) return 4;
  if (/leaves|vine/.test(name)) return 2;
  return 1;
}

export class Mesher {
  private readonly looks: Look[] = [];
  constructor(
    private readonly world: World,
    private readonly pack: Pack,
    readonly greedy: boolean,
  ) {}

  private look(index: number): Look {
    const known = this.looks[index];
    if (known !== undefined) {
      return known;
    }
    const name = this.world.names[index] ?? "air";
    const row = this.pack.states[name];
    const quads = (row?.[0] ?? []).flatMap((list) => this.pack.lists[list] ?? []);
    const tint = tintOf(name);
    // `hidden`: a block of the feed's masked form that no eye can reach.
    const solid = row?.[1] === 1 || name === "hidden";
    let plain: number[] | undefined;
    if (solid && quads.length === 6 && quads.every((quad) => quad[1] === quad[2])) {
      plain = [0, 0, 0, 0, 0, 0];
      for (const quad of quads) {
        plain[quad[2]] = quad[0] * 8 + (quad[3] === 1 ? tint : 0);
      }
    }
    const fluid =
      /^(water|bubble_column)/.test(name) ||
      name.includes("waterlogged=true") ||
      /^(kelp|seagrass|tall_seagrass)/.test(name)
        ? 1
        : name.startsWith("lava")
          ? 2
          : 0;
    const look: Look = {
      solid,
      quads: quads.map((quad) => [
        quad[0],
        quad[1],
        quad[2],
        quad[3] === 1 ? tint : 0,
        quad[4],
        quad[5],
      ]),
      plain,
      fluid,
      own: /glass|leaves|ice$/.test(name),
      empty: quads.length === 0 && fluid === 0,
    };
    this.looks[index] = look;
    return look;
  }

  /** The quads of the section with `key`. */
  section(key: number): Meshed {
    const { world } = this;
    const out: Meshed = { solid: new Quads(), blended: new Quads() };
    const blocks = world.sections.get(key);
    if (blocks === undefined) {
      return out;
    }
    const { side, height } = world;
    const section = key % height;
    const chunk = (key - section) / height;
    const cx = chunk % side;
    const cz = (chunk - cx) / side;
    // The six neighbours, so that no lookup in the map is made a block.
    const beside = STEPS.map(([dx, dy, dz]) => {
      const inside = cx + dx >= 0 && cx + dx < side && cz + dz >= 0 && cz + dz < side;
      return inside && section + dy >= 0 && section + dy < height
        ? world.sections.get(world.key(cx + dx, cz + dz, section + dy))
        : undefined;
    });
    const air = world.air();
    const at = (x: number, y: number, z: number, facing: number): number => {
      if (x >= 0 && x < 16 && y >= 0 && y < 16 && z >= 0 && z < 16) {
        return blocks[(y << 8) | (z << 4) | x] ?? air;
      }
      return beside[facing]?.[((y & 15) << 8) | ((z & 15) << 4) | (x & 15)] ?? air;
    };
    const greedy = this.greedy ? STEPS.map(() => new Int32Array(4096)) : undefined;
    for (let place = 0; place < 4096; place += 1) {
      const state = blocks[place] ?? air;
      const look = this.look(state);
      if (look.empty) {
        continue;
      }
      const x = place & 15;
      const z = (place >> 4) & 15;
      const y = place >> 8;
      // Once a block: what each side has behind it.
      let hidden = 0;
      let same = 0;
      for (let facing = 0; facing < 6; facing += 1) {
        const step = STEPS[facing] ?? STEPS[0];
        const other = at(x + step[0], y + step[1], z + step[2], facing);
        const behind = this.look(other);
        if (behind.solid || (look.own && other === state)) {
          hidden |= 1 << facing;
        }
        if (behind.fluid === look.fluid) {
          same |= 1 << facing;
        }
      }
      if (hidden === 63 && look.solid) {
        continue;
      }
      if (greedy !== undefined && look.plain !== undefined) {
        for (let facing = 0; facing < 6; facing += 1) {
          const faces = greedy[facing];
          if ((hidden & (1 << facing)) === 0 && faces !== undefined) {
            faces[place] = (look.plain[facing] ?? 0) + 1;
          }
        }
        continue;
      }
      for (const [layer, cull, facing, tint, blend, numbers] of look.quads) {
        if (cull >= 0 && (hidden & (1 << cull)) !== 0) {
          continue;
        }
        (blend === 2 ? out.blended : out.solid).push(moved(numbers, x, y, z), facing, layer, tint);
      }
      if (look.fluid !== 0) {
        this.fluid(out, look.fluid, x, y, z, hidden, same);
      }
    }
    if (greedy !== undefined) {
      greedy.forEach((faces, facing) => {
        merge(out.solid, faces, facing);
      });
    }
    return out;
  }

  private fluid(
    out: Meshed,
    fluid: 1 | 2,
    x: number,
    y: number,
    z: number,
    hidden: number,
    same: number,
  ): void {
    const top = (same & 2) !== 0 ? 16 : 14;
    const layer = fluid === 1 ? this.pack.water : this.pack.lava;
    for (let facing = 0; facing < 6; facing += 1) {
      if ((same & (1 << facing)) !== 0 || (facing !== 1 && (hidden & (1 << facing)) !== 0)) {
        continue;
      }
      const quad = box(facing, x * 16, y * 16, z * 16, x * 16 + 16, y * 16 + top, z * 16 + 16);
      (fluid === 1 ? out.blended : out.solid).push(quad, facing, layer, fluid === 1 ? 3 : 0);
    }
  }
}

function moved(numbers: number[], x: number, y: number, z: number): number[] {
  const out = numbers.slice();
  for (let c = 0; c < 12; c += 3) {
    out[c] = (out[c] ?? 0) + x * 16;
    out[c + 1] = (out[c + 1] ?? 0) + y * 16;
    out[c + 2] = (out[c + 2] ?? 0) + z * 16;
  }
  return out;
}

/** One side of a box in sixteenths, its texture repeated a block. */
function box(
  facing: number,
  x0: number,
  y0: number,
  z0: number,
  x1: number,
  y1: number,
  z1: number,
): number[] {
  const w = facing < 4 ? x1 - x0 : z1 - z0;
  const h = facing < 2 ? z1 - z0 : y1 - y0;
  const uv = [0, 0, 0, h, w, h, w, 0];
  switch (facing) {
    case 0:
      return [x0, y0, z1, x0, y0, z0, x1, y0, z0, x1, y0, z1, ...uv];
    case 1:
      return [x0, y1, z0, x0, y1, z1, x1, y1, z1, x1, y1, z0, ...uv];
    case 2:
      return [x1, y1, z0, x1, y0, z0, x0, y0, z0, x0, y1, z0, ...uv];
    case 3:
      return [x0, y1, z1, x0, y0, z1, x1, y0, z1, x1, y1, z1, ...uv];
    case 4:
      return [x0, y1, z0, x0, y0, z0, x0, y0, z1, x0, y1, z1, ...uv];
    default:
      return [x1, y1, z1, x1, y0, z1, x1, y0, z0, x1, y1, z0, ...uv];
  }
}

/** Joins equal faces of one facing into rectangles, a slice at a time. */
function merge(out: Quads, faces: Int32Array, facing: number): void {
  // The strides of a slice's rows, its columns and the slices.
  const [du, dv, dn] = facing < 2 ? [1, 16, 256] : facing < 4 ? [1, 256, 16] : [16, 256, 1];
  for (let n = 0; n < 16; n += 1) {
    for (let v = 0; v < 16; v += 1) {
      for (let u = 0; u < 16; u += 1) {
        const at = n * dn + v * dv + u * du;
        const face = faces[at] ?? 0;
        if (face === 0) {
          continue;
        }
        let w = 1;
        while (u + w < 16 && faces[at + w * du] === face) {
          w += 1;
        }
        let h = 1;
        grow: while (v + h < 16) {
          for (let i = 0; i < w; i += 1) {
            if (faces[at + h * dv + i * du] !== face) {
              break grow;
            }
          }
          h += 1;
        }
        for (let j = 0; j < h; j += 1) {
          for (let i = 0; i < w; i += 1) {
            faces[at + j * dv + i * du] = 0;
          }
        }
        const [a, b, c] = [u * 16, v * 16, n * 16];
        const [d, e, f] = [a + w * 16, b + h * 16, c + 16];
        const quad =
          facing < 2
            ? box(facing, a, c, b, d, f, e)
            : facing < 4
              ? box(facing, a, b, c, d, e, f)
              : box(facing, c, b, a, f, e, d);
        out.push(quad, facing, (face - 1) >> 3, (face - 1) & 7);
        u += w - 1;
      }
    }
  }
}
