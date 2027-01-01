import { describe, expect, it } from "vitest";

import { AIR, HIDDEN, MARKS, MISSING } from "../form/caps";
import type { Area } from "../form/message";
import { ALL_AIR, CELLS, type Section, sectionOf } from "../form/section";
import { Looks } from "../mesh/looks";
import {
  type Onto,
  raster,
  type Sections,
  SPOT_EMPTY,
  SPOT_GROUND,
  SPOT_HIDDEN,
  SPOT_MISSING,
  SPOT_WALL,
  spotAt,
} from "./raster";

const STONE = MARKS;
const DIRT = MARKS + 1;
const FLOWER = MARKS + 2;
const SLAB = MARKS + 3;
const WATER = MARKS + 4;
const DIAMOND = MARKS + 5;
const DOOR = MARKS + 6;
const AREA: Area = { center: { x: 0, z: 0 }, radius: 1, lowest: -1, sections: 3 };
const LOWEST = -16;
const TOP = 31;

const looks = new Looks(MARKS);
looks.start([
  { text: "minecraft:stone", outline: [[0, 0, 0, 32, 32, 32]] },
  { text: "minecraft:dirt", outline: [[0, 0, 0, 32, 32, 32]] },
  { text: "minecraft:poppy", outline: [[10, 0, 10, 20, 20, 20]] },
  { text: "minecraft:smooth_stone_slab", outline: [[0, 0, 0, 32, 16, 32]] },
  { text: "minecraft:water[level=0]", outline: [] },
  { text: "minecraft:diamond_ore", outline: [[0, 0, 0, 32, 32, 32]] },
  { text: "minecraft:oak_door", outline: [[0, 0, 0, 32, 32, 6]] },
]);

/** A world by what's at each place. */
function worldOf(codeAt: (x: number, y: number, z: number) => number): Sections {
  const known = new Map<string, Section>();
  return ({ x, y, z }) => {
    const key = `${x},${y},${z}`;
    let section = known.get(key);
    if (section === undefined) {
      const codes = new Uint16Array(CELLS);
      for (let cell = 0; cell < CELLS; cell += 1) {
        codes[cell] = codeAt(
          x * 16 + (cell & 15),
          y * 16 + (cell >> 8),
          z * 16 + ((cell >> 4) & 15),
        );
      }
      section = sectionOf(codes);
      known.set(key, section);
    }
    return section;
  };
}

/** Air with some blocks in it. */
const blocks = (places: Record<string, number>) =>
  worldOf((x, y, z) => places[`${x},${y},${z}`] ?? AIR);

/** A map of a world for a bot whose feet are there. */
const mapped = (sections: Sections, feet: readonly [number, number, number], more = {}): Onto =>
  raster({
    sections,
    looks,
    area: AREA,
    toTheSky: true,
    bot: { x: feet[0], feet: feet[1], head: feet[1] + 1, z: feet[2] },
    ...more,
  });

const at = ({ map }: Onto, x = 0, z = 0) => {
  const pixel = (z - map.z) * map.size + (x - map.x);
  return { ...spotAt(map, x, z), rgba: [...map.pixels.slice(pixel * 4, pixel * 4 + 4)] };
};
/** Far from everything, under the open sky. */
const AWAY = [-16, 20, -16] as const;

describe("raster, under the open sky", () => {
  it("shows the highest block of every place, however much higher than the bot it is", () => {
    const world = blocks({ "0,3,0": STONE, "0,9,0": DIRT, "1,-16,0": STONE, "2,31,0": DIRT });
    for (const feet of [AWAY, [-16, -10, -16] as const]) {
      const map = mapped(world, feet);
      expect(at(map)).toMatchObject({ spot: SPOT_GROUND, height: 9 });
      expect(at(map, 1)).toMatchObject({ spot: SPOT_GROUND, height: LOWEST });
      expect(at(map, 2)).toMatchObject({ spot: SPOT_GROUND, height: TOP });
      expect(at(map, 3).spot).toBe(SPOT_EMPTY);
    }
  });

  it("shows a field and nothing of the closed cave below it, though all of it was told", () => {
    // A hall of ores under the bot's field, lit as day to whoever reads the stream.
    const world = worldOf((x, y, z) => {
      const cave = Math.max(Math.abs(x), Math.abs(z)) < 9 && y > -10 && y < -4;
      return y > 0 ? AIR : cave ? AIR : y === 0 ? DIRT : DIAMOND;
    });
    const map = mapped(world, [0, 1, 0]);
    const ground = at(map);
    expect(ground).toMatchObject({ spot: SPOT_GROUND, height: 0 });
    for (let z = -16; z < 32; z += 1) {
      for (let x = -16; x < 32; x += 1) {
        expect(at(map, x, z), `${x}, ${z}`).toEqual(ground);
      }
    }
    expect(map.openAt(0, -9, 0, 1.8)).toBeUndefined();
    expect(map.openAt(0, 1, 0, 1.8)).toBe("sky");
  });

  it.each([
    ["a block nobody can see", HIDDEN, SPOT_HIDDEN],
    ["what isn't known", MISSING, SPOT_MISSING],
  ])("gives %s no colour, and doesn't look past it", (_, code, spot) => {
    const map = mapped(blocks({ "0,2,0": code, "0,1,0": STONE }), AWAY);
    expect(at(map)).toMatchObject({ spot, rgba: [0, 0, 0, 0] });
  });

  it("doesn't know a chunk that isn't there, and nothing of it is ground", () => {
    const map = mapped(({ x }) => (x === 1 ? undefined : ALL_AIR), AWAY);
    expect(at(map, 16).spot).toBe(SPOT_MISSING);
    expect(at(map, 15).spot).toBe(SPOT_EMPTY);
    expect(map.openAt(16, 20, 0, 1.8)).toBeUndefined();
  });

  it("knows nothing of the sky in a world that's higher than the picture", () => {
    // Over the picture's highest block may be rock: what lies below it may be a cave's floor.
    const map = mapped(blocks({ "0,3,0": STONE }), AWAY, { toTheSky: false });
    expect(at(map, -3, -3).spot).not.toBe(SPOT_GROUND);
    expect(map.openAt(0, 4, 0, 1.8)).not.toBe("sky");
  });

  it("gets darker with the depth, and lights a step", () => {
    const light = (places: Record<string, number>) =>
      at(mapped(blocks(places), [-16, 20, -16]), 0, 1).rgba[0] ?? 0;
    const level = light({ "0,10,0": STONE, "0,10,1": STONE });
    expect(light({ "0,-5,0": STONE, "0,-5,1": STONE })).toBeLessThan(level);
    expect(light({ "0,9,0": STONE, "0,10,1": STONE })).toBeGreaterThan(level);
    expect(light({ "0,11,0": STONE, "0,10,1": STONE })).toBeLessThan(level);
  });

  it("has its north-west corner first, and nothing past its edge", () => {
    const { map } = mapped(blocks({ "3,0,7": STONE }), AWAY);
    expect([map.x, map.z, map.size]).toEqual([-16, -16, 48]);
    expect(map.spots[(7 + 16) * 48 + 3 + 16]).toBe(SPOT_GROUND);
    expect(spotAt(map, 32, 0)).toBeUndefined();
    expect(spotAt(map, 0, -17)).toBeUndefined();
  });
});

describe("raster, where the bot is under a roof", () => {
  /** A hut on dirt: inside from -2 to 2, its walls of stone, its roof at 4, a field around it. */
  const hut = (x: number, y: number, z: number) => {
    const far = Math.max(Math.abs(x), Math.abs(z));
    if (y <= 0) return y === 0 ? DIRT : STONE;
    return (far === 3 && y < 4) || (far <= 3 && y === 4) ? STONE : AIR;
  };

  it("shows its floor in place of its roof, its walls cut, and the field around it", () => {
    const map = mapped(worldOf(hut), [0, 1, 0]);
    expect(at(map)).toMatchObject({ spot: SPOT_GROUND, height: 0 });
    expect(at(map, 2, -2)).toMatchObject({ spot: SPOT_GROUND, height: 0 });
    expect(at(map, 3, 0)).toMatchObject({ spot: SPOT_WALL, height: 2 });
    expect(at(map, 5, 0)).toMatchObject({ spot: SPOT_GROUND, height: 0 });
    // A wall is darker than any ground.
    expect(at(map, 3, 0).rgba[0]).toBeLessThan((at(map).rgba[0] ?? 0) / 2);
    // From outside the roof is what one sees.
    expect(at(mapped(worldOf(hut), [5, 1, 0]))).toMatchObject({ spot: SPOT_GROUND, height: 4 });
  });

  it("says who is in there, who is on the roof, and no word of who is in the hut beside it", () => {
    // Another hut, 10 blocks to the east.
    const map = mapped(
      worldOf((x, y, z) => hut(x > 6 ? x - 10 : x, y, z)),
      [0, 1, 0],
    );
    expect(map.openAt(1, 1, 1, 1.8)).toBe("space");
    expect(map.openAt(1, 5, 1, 1.8)).toBe("roof");
    expect(map.openAt(5, 1, 1, 1.8)).toBe("sky");
    expect(map.openAt(10, 1, 0, 1.8)).toBeUndefined();
    expect(at(map, 10)).toMatchObject({ spot: SPOT_GROUND, height: 4 });
  });

  it("ends at the roof's outline: the next roof stays one, also where air joins the two", () => {
    const door = (x: number, y: number, z: number) =>
      x === 3 && z === 0 && y > 0 && y < 3 ? AIR : hut(x, y, z);
    const two = worldOf((x, y, z) => (x > 6 ? hut(x - 10, y, z) : door(x, y, z)));
    const map = mapped(two, [0, 1, 0]);
    // Through the door one sees its sill, and outside it's the field under the sky.
    expect(at(map, 3, 0)).toMatchObject({ spot: SPOT_GROUND, height: 0 });
    expect(at(map, 4, 0)).toMatchObject({ spot: SPOT_GROUND, height: 0 });
    expect(at(map, 10)).toMatchObject({ spot: SPOT_GROUND, height: 4 });
  });

  it("goes on through what doesn't fill its place, and not through what closes a side", () => {
    // A tunnel from -1 to 9 in rock, two high, with something in it at 3.
    const tunnel = (thing: number) =>
      worldOf((x, y, z) => {
        const inside = z === 0 && x > -2 && x < 10 && (y === 1 || y === 2);
        return y > 10 ? AIR : inside ? (x === 3 ? thing : AIR) : STONE;
      });
    const behind = (thing: number) => at(mapped(tunnel(thing), [0, 1, 0]), 6, 0).height;
    for (const thing of [AIR, FLOWER, SLAB, WATER]) {
      expect(behind(thing), `${thing}`).toBe(0);
    }
    // What's closed off by rock, or isn't known, shows the ground above it.
    for (const thing of [DIAMOND, HIDDEN, MISSING]) {
      expect(behind(thing), `${thing}`).toBe(10);
    }
    expect(at(mapped(tunnel(FLOWER), [0, 1, 0]), 3, 0)).toMatchObject({ height: 2 });
    // A closed door fills one side of its place alone: here the one to the north.
    const across = worldOf((x, y, z) => {
      const inside = x === 0 && z > -5 && z < 5 && (y === 1 || y === 2);
      return y > 10 ? AIR : inside ? (z === 0 ? DOOR : AIR) : STONE;
    });
    expect(at(mapped(across, [0, 1, 3]), 0, 1).height).toBe(0);
    expect(at(mapped(across, [0, 1, 3]), 0, -2).height).toBe(10);
    // From its other side one doesn't even get to where it stands.
    expect(at(mapped(across, [0, 1, -3]), 0, -1).height).toBe(0);
    expect(at(mapped(across, [0, 1, -3]), 0, 2).height).toBe(10);
  });

  it("shows a cave the bot is in, and not the one behind a block of rock", () => {
    const world = worldOf((x, y, z) => {
      const cave = z > -4 && z < 4 && y > -6 && y < 0 && ((x > -5 && x < 3) || (x > 3 && x < 9));
      return y > 8 ? AIR : cave ? AIR : y === 8 ? DIRT : DIAMOND;
    });
    const map = mapped(world, [0, -5, 0]);
    expect(at(map)).toMatchObject({ spot: SPOT_GROUND, height: -6 });
    expect(at(map, 3)).toMatchObject({ spot: SPOT_WALL, height: -4 });
    expect(at(map, 5)).toMatchObject({ spot: SPOT_GROUND, height: 8 });
    expect(map.openAt(5, -5, 0, 1.8)).toBeUndefined();
  });

  it("looks down from the bot's head, or from where the space is nearest to it", () => {
    // A hall with a gallery: in the east its floor is at 6, higher than the bot's head.
    const world = worldOf((x, y, z) => {
      const inside = Math.abs(z) < 3 && x > -3 && x < 8 && y > 0 && y < 9;
      return y > 12 ? AIR : inside && (x < 4 || y > 6) ? AIR : STONE;
    });
    const map = mapped(world, [0, 1, 0]);
    expect(at(map)).toMatchObject({ spot: SPOT_GROUND, height: 0 });
    expect(at(map, 5)).toMatchObject({ spot: SPOT_GROUND, height: 6 });
  });

  it("is the same map as long as the bot stays as high in its space, or under the sky", () => {
    const standing = (x: number, feet: number, z = 0) => ({ x, feet, head: feet + 1, z });
    const inside = mapped(worldOf(hut), [0, 1, 0]);
    expect(inside.isFor(standing(2, 1))).toBe(true);
    expect(inside.isFor(standing(2, 2))).toBe(false);
    expect(inside.isFor(standing(5, 1))).toBe(false);
    const outside = mapped(worldOf(hut), [5, 1, 0]);
    expect(outside.isFor(standing(-6, 1, 7))).toBe(true);
    expect(outside.isFor(standing(0, 1))).toBe(false);
    expect(outside.isFor(standing(5, 2))).toBe(false);
    expect(outside.isFor(standing(500, 1))).toBe(false);
    // Of a hall without end it has a part, which is another one from another place.
    const cut = mapped(worldOf(hut), [0, 1, 0], { most: 20 });
    expect(cut.isFor(standing(0, 1))).toBe(false);
  });

  it("has no space for a bot whose head and feet are in rock, and shows only the ground", () => {
    const map = mapped(
      worldOf((_, y) => (y > 5 ? AIR : STONE)),
      [0, -5, 0],
    );
    expect(at(map)).toMatchObject({ spot: SPOT_GROUND, height: 5 });
    expect(map.space).toBe(false);
  });

  it("ends somewhere in a hall without end, and never shows a wrong block for it", () => {
    const world = worldOf((_, y) => (y > 28 || (y > -14 && y < 26) ? AIR : STONE));
    const map = mapped(world, [0, -13, 0], { most: 500 });
    expect(at(map)).toMatchObject({ spot: SPOT_GROUND, height: -14 });
    expect(at(map, 31, 31)).toMatchObject({ spot: SPOT_GROUND, height: 28 });
  });
});
