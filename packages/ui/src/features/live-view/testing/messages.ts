// Messages put together by chance, every one of them in the form.
import type {
  Area,
  BlockEntity,
  ChunkPos,
  Details,
  Entity,
  Message,
  Name,
  OutlineBox,
  Spot,
} from "../form/message";
import { CELLS, type Section, sectionOf } from "../form/section";
import type { Random } from "./random";

const NAMES = ["minecraft:stone", "minecraft:oak_log[axis=y]", "minecraft:cow", "x:a/b-c.d", ""];

const int = (random: Random) => (random.below(2 ** 24) << 8) | random.below(256);

export function someSection(random: Random, codes: number): Section {
  if (random.chance(0.3)) {
    return { kind: "one", code: random.below(codes) };
  }
  const different = random.pick([2, 20, 400]);
  return sectionOf(Uint16Array.from({ length: CELLS }, () => random.below(different) % codes));
}

function someChunk(random: Random): ChunkPos {
  return { x: random.from(-2, 2), z: random.from(-2, 2) };
}

function someArea(random: Random): Area {
  return {
    center: someChunk(random),
    radius: random.pick([1, 2] as const),
    lowest: random.from(-4, 0),
    sections: random.from(1, 24),
  };
}

function someBox(random: Random): OutlineBox {
  const [a, b, c] = [random.from(-128, 100), random.from(-128, 100), random.from(-128, 100)];
  return [a, b, c, a + random.below(28), b + random.below(28), c + random.below(28)];
}

function someName(random: Random): Name {
  const text = random.pick(NAMES);
  return { text, outline: text === "" ? [] : random.some(3, () => someBox(random)) };
}

function someDetails(random: Random): Details {
  return new Map(
    random.some(2, (n) => [n * 7, Uint8Array.from(random.some(9, () => random.below(256)))]),
  );
}

function someSpot(random: Random): Spot {
  return {
    x: int(random),
    y: int(random),
    z: int(random),
    body: random.below(256),
    head: random.below(256),
    pitch: random.below(256),
  };
}

function someEntity(random: Random, codes: number): Entity {
  return {
    id: random.below(40),
    kind: random.below(codes),
    name: random.pick(["", "Bessie ❤", "AfkBot1"]),
    width: random.below(65_536),
    height: random.below(65_536),
    spot: someSpot(random),
    details: someDetails(random),
  };
}

function someBlockEntity(random: Random, codes: number): BlockEntity {
  return {
    at: { x: random.below(9), y: random.below(9), z: random.below(9) },
    kind: random.below(codes),
    details: someDetails(random),
  };
}

/** Strictly rising numbers below `below`. */
function rising(random: Random, most: number, below: number): number[] {
  const some = new Set(random.some(most, () => random.below(below)));
  return [...some].sort((one, next) => one - next);
}

/** A message of any kind whose codes are below `codes`. */
export function someMessage(random: Random, codes: number): Message {
  const dimension = { name: "minecraft:overworld", lowest: -4, sections: 24 };
  switch (random.below(10)) {
    case 0:
      return { kind: "begin", dimension, area: someArea(random) };
    case 1:
      return { kind: "enter", dimension, area: someArea(random) };
    case 2:
      return { kind: "area", area: someArea(random) };
    case 3:
      return { kind: "names", names: random.some(9, () => someName(random)) };
    case 4:
      return {
        kind: "chunk",
        at: someChunk(random),
        sections: rising(random, 5, 24).map((y) => [y - 4, someSection(random, codes)]),
      };
    case 5:
      return { kind: "chunks_gone", gone: random.some(4, () => someChunk(random)) };
    case 6:
      return {
        kind: "changes",
        changes: random.some(4, () => {
          const cells = Uint16Array.from(rising(random, 30, CELLS));
          const few = { cells, codes: cells.map(() => random.below(codes)) };
          const now = cells.length === 0 ? someSection(random, codes) : few;
          return { chunk: someChunk(random), y: random.from(-4, 19), now };
        }),
      };
    case 7:
      return {
        kind: "moves",
        bot: {
          id: int(random),
          x: int(random) / 1000,
          y: int(random) / 1000,
          z: int(random) / 1000,
          yaw: random.below(360),
          pitch: random.from(-90, 90),
        },
        jumped: random.chance(0.5),
        whole: random.chance(0.5),
        leftOut: int(random) >>> 0,
        gone: random.some(5, () => random.below(40)),
        seen: random.some(5, () => someEntity(random, codes)),
        moved: random.some(2, () => ({ id: random.below(40), spot: someSpot(random) })),
      };
    case 8:
      return {
        kind: "block_entities",
        leftOut: random.below(9),
        gone: random.some(3, () => ({ x: random.below(9), y: random.below(9), z: 1 })),
        seen: random.some(5, () => someBlockEntity(random, codes)),
      };
    default:
      return { kind: "skipped" };
  }
}
