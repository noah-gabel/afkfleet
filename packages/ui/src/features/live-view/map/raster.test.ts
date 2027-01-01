import { describe, expect, it } from "vitest";

import { AIR, HIDDEN, MARKS, MISSING } from "../form/caps";
import type { Area } from "../form/message";
import { ALL_AIR, CELLS, type Section, sectionOf } from "../form/section";
import { Looks } from "../mesh/looks";
import {
  raster,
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
const AREA: Area = { center: { x: 0, z: 0 }, radius: 1, lowest: -1, sections: 3 };

const looks = new Looks(MARKS);
looks.start([
  { text: "minecraft:stone", outline: [[0, 0, 0, 32, 32, 32]] },
  { text: "minecraft:dirt", outline: [[0, 0, 0, 32, 32, 32]] },
  { text: "minecraft:poppy", outline: [[10, 0, 10, 20, 20, 20]] },
]);

/** The area with columns of blocks in the middle chunk; everything else there is air. */
function columns(
  blocks: Record<string, number>,
): (at: { x: number; y: number; z: number }) => Section {
  return ({ x, y, z }) => {
    if (x !== 0 || z !== 0) {
      return ALL_AIR;
    }
    const codes = new Uint16Array(CELLS).fill(AIR);
    for (const [place, code] of Object.entries(blocks)) {
      const [bx = 0, by = 0, bz = 0] = place.split(",").map(Number);
      if (by >> 4 === y) {
        codes[((by & 15) << 8) | (bz << 4) | bx] = code;
      }
    }
    return sectionOf(codes);
  };
}

const at = (blocks: Record<string, number>, cut: number, x = 0, z = 0) => {
  const map = raster(columns(blocks), looks, AREA, cut);
  const pixel = (z - map.z) * map.size + (x - map.x);
  return { ...spotAt(map, x, z), rgba: [...map.pixels.slice(pixel * 4, pixel * 4 + 4)] };
};

describe("raster", () => {
  it("shows what one sees looking down from the bot's head, and no roof above it", () => {
    const blocks = { "0,3,0": STONE, "0,9,0": DIRT };
    expect(at(blocks, 5)).toMatchObject({ spot: SPOT_GROUND, height: 3 });
    expect(at(blocks, 12)).toMatchObject({ spot: SPOT_GROUND, height: 9 });
  });

  it("shows a block that's cut at that height as a wall, darker than its top", () => {
    const wall = at({ "0,5,0": STONE }, 5);
    const ground = at({ "0,5,0": STONE }, 6);
    expect([wall.spot, ground.spot]).toEqual([SPOT_WALL, SPOT_GROUND]);
    expect(wall.rgba[0]).toBeLessThan((ground.rgba[0] ?? 0) / 2);
    // One that isn't all of its place is no wall: the bot can stand in it.
    expect(at({ "0,5,0": FLOWER }, 5).spot).toBe(SPOT_GROUND);
  });

  it.each([
    ["a block nobody can see", HIDDEN, SPOT_HIDDEN],
    ["what isn't known", MISSING, SPOT_MISSING],
  ])("gives %s no colour, cut or looked down on", (_, code, spot) => {
    expect(at({ "0,5,0": code }, 5)).toMatchObject({ spot, rgba: [0, 0, 0, 0] });
    expect(at({ "0,2,0": code, "0,1,0": STONE }, 5)).toMatchObject({ spot, rgba: [0, 0, 0, 0] });
  });

  it("doesn't know a chunk that isn't there, and nothing of it is ground", () => {
    const map = raster(({ x }) => (x === 1 ? undefined : ALL_AIR), looks, AREA, 5);
    expect(spotAt(map, 16, 0)?.spot).toBe(SPOT_MISSING);
    expect(spotAt(map, 15, 0)?.spot).toBe(SPOT_EMPTY);
  });

  it("looks down through several sections", () => {
    expect(at({ "0,-16,0": STONE }, 31)).toMatchObject({ spot: SPOT_GROUND, height: -16 });
    expect(at({ "0,-16,0": STONE }, 400)).toMatchObject({ spot: SPOT_GROUND, height: -16 });
  });

  it("is cut below the world too, where there's nothing", () => {
    expect(at({ "0,-16,0": STONE }, -40).spot).toBe(SPOT_EMPTY);
  });

  it("gets darker with the depth, and lights a step", () => {
    const light = (blocks: Record<string, number>, x = 0, z = 1) =>
      at(blocks, 20, x, z).rgba[0] ?? 0;
    const level = light({ "0,10,0": STONE, "0,10,1": STONE });
    expect(light({ "0,-5,0": STONE, "0,-5,1": STONE })).toBeLessThan(level);
    expect(light({ "0,9,0": STONE, "0,10,1": STONE })).toBeGreaterThan(level);
    expect(light({ "0,11,0": STONE, "0,10,1": STONE })).toBeLessThan(level);
  });

  it("has its north-west corner first, and nothing past its edge", () => {
    const map = raster(columns({ "3,0,7": STONE }), looks, AREA, 5);
    expect([map.x, map.z, map.size]).toEqual([-16, -16, 48]);
    expect(map.spots[(7 + 16) * 48 + 3 + 16]).toBe(SPOT_GROUND);
    expect(spotAt(map, 32, 0)).toBeUndefined();
    expect(spotAt(map, 0, -17)).toBeUndefined();
  });
});
