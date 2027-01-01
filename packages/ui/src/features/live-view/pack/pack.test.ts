import { describe, expect, it } from "vitest";

import { MADE_UP, MADE_UP_STATES, WITHOUT_A_JAR } from "../testing/packs";
import { Random } from "../testing/random";
import { NO_SIDE, Pack } from "./pack";

// What the crate's own tests say is in the golden packs, as text.
const SNAPSHOTS = import.meta.glob<string>(
  "../../../../../../crates/fleet-textures/src/tests/snapshots/*golden*.snap",
  { query: "?raw", import: "default", eager: true },
);
function snapshot(pattern: RegExp): string {
  const found = Object.entries(SNAPSHOTS).filter(([path]) => pattern.test(path));
  expect(found.length).toBe(1);
  return found[0]?.[1].split("\n---\n")[1]?.trim() ?? "";
}

const SIDES = ["down", "up", "north", "south", "west", "east"];

/** A line of the snapshot as far as this reader says it: why a state is an outline isn't used. */
function asRead(line: string): string {
  return line
    .replace(/: outline: [^,]+,/, ": outline,")
    .replace(/ (opaque|cut out)\b/, " solid")
    .replace(/, plain$/, ", plain");
}

/** A pack as the crate's tests write it, from what this reader says. */
function describePack(pack: Pack, bytes: Uint8Array, names: readonly string[]): string[] {
  const hex = (values: readonly number[]) =>
    `[${values.map((value) => value.toString(16).padStart(2, "0")).join(", ")}]`;
  const colours = Array.from({ length: 8 }, (_, n) => pack.colour(n));
  const tints = ["", " grass", " leaves", " water", " redstone", " dry leaves"];
  const lines = [
    `water ${pack.water} lava ${pack.lava}`,
    `colours [${colours.map((colour) => hex([...colour, 255])).join(", ")}]`,
  ];
  names.forEach((name, state) => {
    const look = pack.look(state);
    const hides = SIDES.filter((_, side) => (look.hides >> side) & 1).map((side) => `"${side}"`);
    const fluid = [["none", "water", "lava"].indexOf(look.fluid), look.height];
    lines.push(
      `${name}: ${look.drawn}, colour ${hex(look.colour)}, hides [${hides.join(", ")}], ` +
        `see-through ${look.seeThrough ? 1 : 0}, fluid (${fluid.join(", ")}), ` +
        `group ${look.group}, from face ${look.first}`,
    );
    for (let face = look.first; face < look.first + look.count; face += 1) {
      const numbers = [...pack.corners(face)];
      const pairs = (from: number, size: number) =>
        [0, 1, 2, 3].map(
          (c) => `[${numbers.slice(from + c * size, from + (c + 1) * size).join(", ")}]`,
        );
      const tint = tints[colours.findIndex((one) => one.join() === pack.tint(face).join())];
      const cull = pack.cull(face);
      lines.push(
        `  [${pairs(0, 3).join(", ")}] at [${pairs(12, 2).join(", ")}], picture ` +
          `${pack.picture(face)} ${pack.translucent(face) ? "translucent" : "solid"}${tint}, ` +
          `lit ${SIDES[pack.shade(face)]}, hidden by ${cull === NO_SIDE ? "nothing" : SIDES[cull]}` +
          (pack.plain(face) ? ", plain" : ""),
      );
    }
  });
  const pixels = pack.pixels(pack.pictures);
  for (let picture = 0; picture < pack.pictures; picture += 1) {
    const pixel = (n: number) =>
      `[${[...pixels.subarray(picture * 1024 + n * 4, picture * 1024 + n * 4 + 4)].join(", ")}]`;
    lines.push(`picture ${picture}: ${pixel(0)} then ${pixel(1)}, the last ${pixel(255)}`);
  }
  expect(bytes.length % 16).toBe(0);
  return lines;
}

function read(bytes: Uint8Array, states: number): Pack {
  const pack = Pack.read(bytes, states);
  if (pack === undefined) {
    throw new Error("it's no pack");
  }
  return pack;
}

/** The pack of made-up blocks with something else at a place. */
function changed(at: number, ...bytes: number[]): Uint8Array {
  const copy = MADE_UP.slice();
  copy.set(bytes, at);
  return copy;
}
const STATES = MADE_UP_STATES.length;
const FACES = 64 + STATES * 16;
const u32 = (value: number) => [0, 8, 16, 24].map((shift) => (value >>> shift) & 255);

describe("Pack", () => {
  it.each([
    ["of made-up blocks", MADE_UP, /of_made_up_blocks/],
    ["without a jar", WITHOUT_A_JAR, /without_a_jar/],
  ])("says of the golden pack %s what the crate's tests say", (_, bytes, pattern) => {
    const expected = snapshot(pattern).split("\n").map(asRead);
    const names = MADE_UP_STATES;
    expect(describePack(read(bytes, names.length), bytes, names)).toEqual(expected);
  });

  it("reads a pack wherever it lies in its buffer, and keeps its own copy", () => {
    const moved = new Uint8Array(MADE_UP.length + 3);
    moved.set(MADE_UP, 3);
    const pack = read(moved.subarray(3), STATES);
    moved.fill(0);
    expect(pack.look(1)).toMatchObject({ drawn: "faces", count: 6 });
    expect([...pack.corners(0)].slice(0, 3)).toEqual([0, 0, 1024]);
  });

  it("knows a picture's colour from far away, without the pixels that don't cover", () => {
    const pack = read(MADE_UP, STATES);
    expect(pack.average(5)).toEqual([220, 30, 30]);
    expect(pack.average(3).every((part) => part > 190 && part <= 200)).toBe(true);
  });

  it.each([
    ["nothing", new Uint8Array(0)],
    ["less than a head", MADE_UP.slice(0, 48)],
    ["a pack that's cut short", MADE_UP.slice(0, -16)],
    ["a pack that goes on", Uint8Array.of(...MADE_UP, ...new Uint8Array(16))],
    ["another mark", changed(0, 0)],
    ["another version", changed(4, 2)],
    ["pictures of another size", changed(6, 32)],
    ["another length", changed(8, 0)],
    ["a state less", changed(12, STATES - 1)],
    ["more faces than it holds", changed(16, ...u32(53))],
    ["as many pictures as 32 bits can name", changed(20, ...u32(0xffff_ffff))],
    ["a picture of water that isn't there", changed(24, 9)],
    ["a picture of lava that isn't there", changed(26, 9)],
    ["a state whose faces aren't there", changed(64 + 16, ...u32(50))],
    ["a state whose faces are beyond 32 bits", changed(64 + 16, ...u32(0xffff_ffff))],
    ["faces of a state drawn as its outline", changed(64 + 16 + 6, 3)],
    ["a state drawn by faces it doesn't have", changed(64 + 6, 1)],
    ["a way of drawing that isn't one", changed(64 + 6, 8)],
    ["a seventh side", changed(64 + 7, 64)],
    ["a mark that's neither yes nor no", changed(64 + 11, 2)],
    ["a third fluid", changed(64 + 12, 3, 8)],
    ["a fluid without a height", changed(64 + 12, 1, 0)],
    ["a height without a fluid", changed(64 + 12, 0, 1)],
    ["a fluid above its block", changed(64 + 12, 1, 9)],
    ["a corner five blocks away", changed(FACES, 0, 20)],
    ["a picture that goes on for five", changed(FACES + 38, 0, 20)],
    ["a face without a picture", changed(FACES + 40, 9)],
    ["a face lit like no side", changed(FACES + 42, 6)],
    ["a face hidden by a seventh side", changed(FACES + 43, 6)],
    ["a face of a ninth colour", changed(FACES + 44, 8)],
    ["a face drawn in a fourth way", changed(FACES + 45, 3)],
    ["a face that's neither plain nor not", changed(FACES + 46, 2)],
  ])("refuses %s", (_, bytes) => {
    expect(Pack.read(bytes, STATES)).toBeUndefined();
  });

  it("refuses a pack of more than it was asked for", () => {
    expect(Pack.read(MADE_UP, STATES + 1)).toBeUndefined();
  });

  it("reads any damaged pack or refuses it, and every one it reads can be drawn from", () => {
    const random = new Random(9);
    let drawn = 0;
    for (let round = 0; round < 3000; round += 1) {
      const bytes = MADE_UP.slice();
      for (let hit = random.from(1, 3); hit > 0; hit -= 1) {
        bytes[random.below(4000)] = random.below(256);
      }
      const pack = Pack.read(bytes, STATES);
      if (pack === undefined) {
        continue;
      }
      drawn += 1;
      for (let state = 0; state < pack.states; state += 1) {
        const { first, count } = pack.look(state);
        for (let face = first; face < first + count; face += 1) {
          expect(pack.corners(face).length).toBe(20);
          expect(pack.picture(face)).toBeLessThan(pack.pictures);
        }
      }
    }
    expect(drawn).toBeGreaterThan(100);
  });
});
