import { beforeEach, describe, expect, it } from "vitest";
import { AIR, HIDDEN, MARKS, MISSING } from "../form/caps";
import type { Name, OutlineBox } from "../form/message";
import { ALL_AIR, CELLS, type Section, sectionOf } from "../form/section";
import type { SectionPos } from "../form/viewer";
import { Pack } from "../pack/pack";
import { MADE_UP, MADE_UP_STATES, WITHOUT_A_JAR } from "../testing/packs";
import { bounds, type Quad, quadsOf } from "../testing/quads";
import { Random } from "../testing/random";
import { there } from "../testing/there";
import { across, Looks } from "./looks";
import { Mesher, type World } from "./mesher";
import { FLAT, MAX_SECTION_QUADS, UNKNOWN, UNSEEN } from "./quads";

const CUBE: OutlineBox = [0, 0, 0, 32, 32, 32];
const SLAB: OutlineBox = [0, 0, 0, 32, 16, 32];
const HERE = { x: 0, y: 0, z: 0 };
const [DOWN, UP, NORTH, SOUTH, WEST, EAST] = [0, 1, 2, 3, 4, 5];
const SIDES = [DOWN, UP, NORTH, SOUTH, WEST, EAST] as const;
const STEPS = [
  [0, -1, 0],
  [0, 1, 0],
  [0, 0, -1],
  [0, 0, 1],
  [-1, 0, 0],
  [1, 0, 0],
] as const;

const cellAt = (x: number, y: number, z: number) => (y << 8) | (z << 4) | x;

/** A section of air with some blocks in it. */
function withBlocks(blocks: readonly (readonly [number, number, number, number])[]): Section {
  const codes = new Uint16Array(CELLS).fill(AIR);
  for (const [x, y, z, code] of blocks) {
    codes[cellAt(x, y, z)] = code;
  }
  return sectionOf(codes);
}

/** A world of one section, with others where they're named. */
function alone(
  section: Section,
  others: Record<string, Section | "missing" | "outside"> = {},
): World {
  return {
    around: ({ x, y, z }: SectionPos) =>
      x === 0 && y === 0 && z === 0 ? section : (others[`${x},${y},${z}`] ?? ALL_AIR),
  };
}

const flat = (names: readonly Name[]) => {
  const looks = new Looks(MARKS);
  looks.start(names);
  return looks;
};
const STONE = MARKS;
const DIRT = MARKS + 1;
const NAMES: readonly Name[] = [
  { text: "minecraft:stone", outline: [CUBE] },
  { text: "minecraft:dirt", outline: [CUBE] },
  { text: "minecraft:smooth_stone_slab", outline: [SLAB] },
  { text: "minecraft:mystery", outline: [] },
  { text: "", outline: [CUBE] },
];
const ONE_SLAB = MARKS + 2;
const SHAPELESS = MARKS + 3;
const NAMELESS = MARKS + 4;

function mesh(looks: Looks, world: World, pictures = 2048) {
  const meshed = new Mesher(looks, pictures).mesh(world, HERE);
  if (meshed === undefined) {
    throw new Error("there's no section");
  }
  return { ...meshed, solid: quadsOf(meshed.solid), blended: quadsOf(meshed.blended) };
}

/** The unit squares a whole-sided quad lies on: its side, and the block in front of or behind it. */
function squares(quad: Quad): string[] {
  const [low, high] = bounds(quad);
  const list: string[] = [];
  const end = (axis: 0 | 1 | 2) => Math.max(high[axis], low[axis] + 1);
  for (let x = low[0]; x < end(0); x += 1) {
    for (let y = low[1]; y < end(1); y += 1) {
      for (let z = low[2]; z < end(2); z += 1) {
        list.push(`${quad.side} ${x},${y},${z} ${quad.picture} ${quad.colour.join()}`);
      }
    }
  }
  return list;
}

describe("the mesher, without a pack", () => {
  let looks: Looks;
  beforeEach(() => {
    looks = flat(NAMES);
  });

  it("gives a block its six sides, each looking out, brighter above than below", () => {
    const { solid, blended } = mesh(looks, alone(withBlocks([[3, 4, 5, STONE]])));
    expect(blended).toEqual([]);
    expect(solid.map(({ side }) => side).sort()).toEqual([...SIDES]);
    for (const quad of solid) {
      const [low, high] = bounds(quad);
      const axis = [1, 1, 2, 2, 0, 0][quad.side] as 0 | 1 | 2;
      expect(low[axis]).toBe(there([3, 4, 5][axis]) + (quad.side % 2));
      expect(high[axis]).toBe(low[axis]);
      expect(quad.picture).toBe(FLAT);
    }
    const bright = (side: number) => solid.find((quad) => quad.side === side)?.colour[0] ?? 0;
    expect(bright(UP)).toBeGreaterThan(bright(NORTH));
    expect(bright(NORTH)).toBeGreaterThan(bright(EAST));
    expect(bright(EAST)).toBeGreaterThan(bright(DOWN));
  });

  it("makes one of equal sides next to each other, and not of different blocks'", () => {
    const floor = Array.from({ length: 256 }, (_, n) => [n & 15, 0, n >> 4, STONE] as const);
    expect(mesh(looks, alone(withBlocks(floor))).quads).toBe(6);
    const half = floor.map(([x, y, z]) => [x, y, z, x < 8 ? STONE : DIRT] as const);
    expect(mesh(looks, alone(withBlocks(half))).quads).toBe(10);
  });

  // The whole rule at once, against the plainest way to say it.
  it("draws exactly the sides an open place shows, whatever is where", () => {
    const random = new Random(77);
    for (let round = 0; round < 12; round += 1) {
      const kinds = random.pick([
        [AIR, STONE],
        [AIR, STONE, DIRT, MISSING, HIDDEN],
        [AIR, AIR, AIR, AIR, AIR, AIR, STONE, HIDDEN, NAMELESS],
      ]);
      const any = (): Section =>
        sectionOf(Uint16Array.from({ length: CELLS }, () => random.pick(kinds)));
      const others = Object.fromEntries(
        STEPS.map((step) => [
          step.join(),
          random.pick(["missing", "outside", ALL_AIR, any()] as const),
        ]),
      );
      const own = any();
      const world = alone(own, others);
      const codeAt = (x: number, y: number, z: number): number | "outside" => {
        const section = world.around({ x: x >> 4, y: y >> 4, z: z >> 4 });
        if (typeof section === "string") {
          return section === "missing" ? MISSING : "outside";
        }
        const cell = cellAt(x & 15, y & 15, z & 15);
        return section.kind === "one"
          ? section.code
          : section.kind === "few"
            ? (section.palette[section.cells[cell] ?? 0] ?? 0)
            : (section.codes[cell] ?? 0);
      };
      const isBlock = (code: number | "outside") => code === STONE || code === DIRT;
      const expected: string[] = [];
      for (let cell = 0; cell < CELLS; cell += 1) {
        const [x, y, z] = [cell & 15, cell >> 8, (cell >> 4) & 15];
        const code = codeAt(x, y, z);
        STEPS.forEach(([dx, dy, dz], side) => {
          const beside = codeAt(x + dx, y + dy, z + dz);
          const plane = [x + Math.max(dx, 0), y + Math.max(dy, 0), z + Math.max(dz, 0)];
          if (isBlock(code) && beside === AIR) {
            const shade = [0.5, 1, 0.8, 0.8, 0.6, 0.6][side] ?? 1;
            const look = looks.of(code as number);
            const grey = look.kind === "block" ? (look.colour[0] * shade) | 0 : -1;
            expected.push(`${side} ${plane} ${FLAT} ${[grey, grey, grey]}`);
          } else if (code === AIR && !isBlock(beside) && beside !== AIR && beside !== "outside") {
            const picture = beside === HIDDEN ? UNSEEN : UNKNOWN;
            const white = ([0.5, 1, 0.8, 0.8, 0.6, 0.6][across(side)] ?? 1) * 255;
            const tone = white | 0;
            expected.push(`${across(side)} ${plane} ${picture} ${[tone, tone, tone]}`);
          }
        });
      }
      const drawn = mesh(looks, world);
      expect(drawn.solid.flatMap(squares).sort()).toEqual(expected.sort());
    }
  });

  it("says where a chunk isn't there yet, and nothing at the picture's edge", () => {
    const missing = mesh(looks, alone(ALL_AIR, { "1,0,0": "missing" }));
    expect(missing.solid.map(({ side, picture }) => [side, picture])).toEqual([[WEST, UNKNOWN]]);
    expect(bounds(there(missing.solid[0]))).toEqual([
      [16, 0, 0],
      [16, 16, 16],
    ]);
    expect(mesh(looks, alone(ALL_AIR, { "1,0,0": "outside" })).quads).toBe(0);
  });

  it("says it under half a block too, which doesn't cover what's above it", () => {
    const { solid } = mesh(
      looks,
      alone(withBlocks([[0, 15, 0, ONE_SLAB]]), { "0,1,0": "missing" }),
    );
    const borders = solid.filter(({ picture }) => picture === UNKNOWN).flatMap(squares);
    expect(borders.length).toBe(256);
  });

  it("draws a part of a block as large as its boxes, and hides only what they cover", () => {
    const { solid } = mesh(
      looks,
      alone(
        withBlocks([
          [1, 1, 1, ONE_SLAB],
          [1, 0, 1, STONE],
        ]),
      ),
    );
    const of = (side: number) => solid.filter((quad) => quad.side === side).map(bounds);
    // The stone's top and the slab's bottom lie on each other, and neither is drawn.
    expect(of(DOWN)).toEqual([
      [
        [1, 0, 1],
        [2, 0, 2],
      ],
    ]);
    expect(of(UP)).toEqual([
      [
        [1, 1.5, 1],
        [2, 1.5, 2],
      ],
    ]);
    expect(of(WEST)).toContainEqual([
      [1, 1, 1],
      [1, 1.5, 2],
    ]);
  });

  it("draws something where a block has a name and no shape, and never nothing", () => {
    expect(mesh(looks, alone(withBlocks([[1, 1, 1, SHAPELESS]]))).quads).toBe(6);
  });

  it("takes a code it has no name for as missing, never as air", () => {
    expect(looks.of(MARKS + NAMES.length).kind).toBe("missing");
    const { solid } = mesh(looks, alone(withBlocks([[1, 1, 1, MARKS + NAMES.length]])));
    expect(solid.map(({ picture }) => picture)).toEqual(SIDES.map(() => UNKNOWN));
  });

  it("is nothing where nothing is known", () => {
    const world: World = { around: () => "missing" };
    expect(new Mesher(looks, 1).mesh(world, HERE)).toBeUndefined();
  });

  it("draws plain cubes where a section would have more faces than it may", () => {
    const outline = Array.from(
      { length: 16 },
      (_, n): OutlineBox => [n, n, n, n + 2, n + 2, n + 2],
    );
    const many = flat([{ text: "minecraft:bristles", outline }]);
    const meshed = mesh(many, alone({ kind: "one", code: MARKS }));
    expect(meshed.quads).toBeLessThan(MAX_SECTION_QUADS);
    expect(meshed.solid.flatMap(squares).length).toBeGreaterThanOrEqual(6 * 256);
    expect(meshed.solid.every((quad) => bounds(quad).flat().every(Number.isInteger))).toBe(true);
  });

  it("knows the highest code it looked at, in the sections beside it too", () => {
    const world = alone(withBlocks([[1, 1, 1, STONE]]), {
      "0,0,1": withBlocks([
        [1, 1, 0, ONE_SLAB],
        [1, 1, 9, SHAPELESS],
      ]),
    });
    expect(mesh(looks, world).highest).toBe(ONE_SLAB);
  });

  it("draws water by its name, a flat colour one sees through", () => {
    const water = flat([{ text: "minecraft:water[level=0]", outline: [] }]);
    const { solid, blended } = mesh(water, alone(withBlocks([[1, 1, 1, MARKS]])));
    expect(solid).toEqual([]);
    expect(blended.length).toBe(6);
    expect(blended.every(({ alpha, picture }) => alpha < 255 && picture === FLAT)).toBe(true);
  });
});

describe("the mesher, with the pack of made-up blocks", () => {
  const code = (state: string) => MARKS + MADE_UP_STATES.indexOf(state as "minecraft:air");
  const dressed = (bytes = MADE_UP) => {
    const looks = new Looks(MARKS);
    looks.start(MADE_UP_STATES.map((text) => ({ text, outline: [CUBE] })));
    const pack = Pack.read(bytes, MADE_UP_STATES.length);
    if (pack === undefined) {
      throw new Error("it's no pack");
    }
    looks.dress(pack);
    return looks;
  };
  const GRASS = code("minecraft:grass_block[snowy=false]");
  const WATER = code("minecraft:water[level=0]");
  const LOW_WATER = code("minecraft:water[level=3]");
  const GLASS = code("minecraft:glass");
  const ROCK = code("minecraft:stone");

  it("draws a block by its faces, each with its picture and its tint", () => {
    const { solid } = mesh(dressed(), alone(withBlocks([[2, 2, 2, GRASS]])));
    const up = solid.find(({ side }) => side === UP);
    expect([up?.picture, up?.colour]).toEqual([3, [0x66, 0xb2, 0x33]]);
    expect(solid.filter(({ side }) => side === NORTH).map(({ picture }) => picture)).toEqual([
      2, 4,
    ]);
  });

  it("lifts a second face off the first, so that the two don't flicker", () => {
    const { solid } = mesh(dressed(), alone(withBlocks([[2, 2, 2, GRASS]])));
    const [first, second] = solid
      .filter(({ side }) => side === NORTH)
      .map((quad) => bounds(quad)[0][2]);
    expect(first).toBe(2);
    expect(second).toBeLessThan(2);
    expect(second).toBeGreaterThan(1.99);
  });

  it("draws every face of a block that has more than two on a side", () => {
    // Stone with the faces of all the states up to grass, behind each other.
    const bytes = MADE_UP.slice();
    const states = new DataView(bytes.buffer, 64);
    const last = (GRASS - MARKS) * 16;
    const count = states.getUint32(last, true) + states.getUint16(last + 4, true);
    states.setUint32((ROCK - MARKS) * 16, 0, true);
    states.setUint16((ROCK - MARKS) * 16 + 4, count, true);
    const looks = dressed(bytes);
    const sides = Array.from({ length: count }, (_, face) => looks.pack?.cull(face));
    const { solid } = mesh(looks, alone(withBlocks([[2, 2, 2, ROCK]])));
    for (const side of SIDES) {
      const faces = sides.filter((one) => one === side).length;
      expect(faces).toBeGreaterThan(2);
      expect(solid.filter((quad) => quad.side === side)).toHaveLength(faces);
    }
  });

  it("repeats the picture over sides that became one", () => {
    const row = Array.from({ length: 5 }, (_, n) => [n, 0, 0, ROCK] as const);
    const { solid } = mesh(dressed(), alone(withBlocks(row)));
    expect(solid.length).toBe(6);
    const spans = (side: number) => {
      const places = solid.find((quad) => quad.side === side)?.places ?? [];
      return [0, 1].map((n) => Math.max(...places.map((place) => place[n as 0] ?? 0)));
    };
    expect(spans(UP)).toEqual([5, 1]);
    expect(spans(NORTH)).toEqual([5, 1]);
    expect(spans(EAST)).toEqual([1, 1]);
  });

  it("leaves out a face whose neighbour covers it, and keeps one inside the block", () => {
    const stairs = code("minecraft:oak_stairs[facing=east,half=bottom]");
    const free = mesh(dressed(), alone(withBlocks([[1, 1, 1, stairs]])));
    const beside = mesh(
      dressed(),
      alone(
        withBlocks([
          [1, 1, 1, stairs],
          [1, 0, 1, ROCK],
          [2, 1, 1, ROCK],
        ]),
      ),
    );
    expect(free.quads).toBe(5);
    // Its bottom and its back are covered; the stone below loses its top, the one behind nothing.
    expect(beside.quads).toBe(5 - 2 + 5 + 6);
  });

  it("draws no side between two panes of glass, and leaves one sees through apart", () => {
    const { solid, blended } = mesh(
      dressed(),
      alone(
        withBlocks([
          [1, 1, 1, GLASS],
          [2, 1, 1, GLASS],
        ]),
      ),
    );
    expect(solid).toEqual([]);
    expect(blended.length).toBe(6);
  });

  it("draws what has no faces as its outline, in the pack's colour", () => {
    const chest = code("minecraft:chest[facing=north]");
    const { solid } = mesh(dressed(), alone(withBlocks([[1, 1, 1, chest]])));
    expect(solid.find(({ side }) => side === UP)).toMatchObject({
      picture: FLAT,
      colour: [0xa0, 0x80, 0x40],
    });
  });

  it("draws every block flat where there's no jar, and water as water", () => {
    const { solid, blended } = mesh(
      dressed(WITHOUT_A_JAR),
      alone(
        withBlocks([
          [1, 1, 1, GRASS],
          [5, 5, 5, WATER],
          [9, 9, 9, GLASS],
        ]),
      ),
    );
    expect(solid.every(({ picture }) => picture === FLAT)).toBe(true);
    expect(solid.find(({ side }) => side === UP)?.colour).toEqual([0x40, 0x80, 0x20]);
    expect(blended.length).toBe(12);
    expect(blended.every(({ alpha }) => alpha < 255)).toBe(true);
  });

  it("draws a face flat whose picture the graphics card has no room for", () => {
    const { solid } = mesh(dressed(), alone(withBlocks([[1, 1, 1, ROCK]])), 0);
    expect(solid.every(({ picture }) => picture === FLAT)).toBe(true);
    expect(solid.find(({ side }) => side === UP)?.colour.every((part) => part > 60)).toBe(true);
  });

  describe("fluids", () => {
    const heights = (quads: readonly Quad[], side: number) =>
      quads.filter((quad) => quad.side === side).map((quad) => bounds(quad).map(([, y]) => y));

    it("stand as high as their level, and lie as one over a lake", () => {
      const lake = Array.from({ length: 256 }, (_, n) => [n & 15, 3, n >> 4, WATER] as const);
      const { blended } = mesh(dressed(), alone(withBlocks(lake)));
      const up = blended.filter(({ side }) => side === UP);
      expect(up.length).toBe(1);
      expect(up[0]?.picture).toBe(7);
      expect(bounds(there(up[0]))[0][1]).toBeCloseTo(3 + 8 / 9, 2);
      expect(up[0]?.places.flat().reduce((one, next) => Math.max(one, next))).toBe(16);
    });

    it("show a side only down to a lower neighbour's surface", () => {
      const { blended } = mesh(
        dressed(),
        alone(
          withBlocks([
            [1, 0, 1, WATER],
            [2, 0, 1, LOW_WATER],
          ]),
        ),
      );
      const [low, high] = heights(blended, EAST).find(([, top]) => (top ?? 0) > 0.8) ?? [];
      expect(low).toBeCloseTo(5 / 9, 2);
      expect(high).toBeCloseTo(8 / 9, 2);
      expect(heights(blended, WEST).length).toBe(1);
    });

    it("have no sides inside, in deep water over a section's border too", () => {
      const deep: Section = { kind: "one", code: WATER };
      const around = Object.fromEntries(
        [-1, 0, 1].flatMap((x) =>
          [-1, 0, 1].flatMap((y) => [-1, 0, 1].map((z) => [`${x},${y},${z}`, deep] as const)),
        ),
      );
      expect(
        mesh(dressed(), { around: ({ x, y, z }) => around[`${x},${y},${z}`] ?? deep }).quads,
      ).toBe(0);
    });

    it("are in a block that isn't all of its place", () => {
      const slab = code("minecraft:oak_slab[type=bottom,waterlogged=true]");
      const { solid, blended } = mesh(dressed(), alone(withBlocks([[1, 1, 1, slab]])));
      expect(solid.length).toBe(2);
      // No side below, which the slab covers.
      expect(blended.map(({ side }) => side).sort()).toEqual([UP, NORTH, SOUTH, WEST, EAST]);
    });

    it("say what borders on them and isn't known", () => {
      const { solid } = mesh(
        dressed(),
        alone({ kind: "one", code: WATER }, { "0,1,0": "missing" }),
      );
      expect(solid.map(({ picture, side }) => [picture, side])).toEqual([[UNKNOWN, DOWN]]);
    });
  });
});
