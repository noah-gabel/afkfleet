import { describe, expect, it } from "vitest";

import { someMessage } from "../testing/messages";
import { Random } from "../testing/random";
import { encode, Telling } from "../testing/writer";
import { AIR, HIDDEN, MARKS, MAX_BLOCK_ENTITIES, MAX_ENTITIES, MAX_NAMES, MISSING } from "./caps";
import { type Area, decode, type Entity, type Message, type Name } from "./message";
import { CELLS, type Section } from "./section";
import { sectionKey, Viewer } from "./viewer";

const AREA: Area = { center: { x: 0, z: 0 }, radius: 1, lowest: -4, sections: 24 };
const DIMENSION = { name: "minecraft:overworld", lowest: -4, sections: 24 };
const STONE: Name = { text: "minecraft:stone", outline: [[0, 0, 0, 32, 32, 32]] };
const COW: Name = { text: "minecraft:cow", outline: [] };
const SPOT = { x: 64, y: 64, z: 64, body: 1, head: 2, pitch: 3 };
const BEGIN: Message = { kind: "begin", dimension: DIMENSION, area: AREA };
const NAMES: Message = { kind: "names", names: [STONE, COW] };
const STONE_CODE = MARKS;
const COW_CODE = MARKS + 1;

const filled = (code: number): Section => ({ kind: "one", code });
const chunk = (x: number, z: number, code = STONE_CODE, y = 0): Message => ({
  kind: "chunk",
  at: { x, z },
  sections: [[y, filled(code)]],
});
const cow = (id: number): Entity => ({
  id,
  kind: COW_CODE,
  name: "",
  width: 58,
  height: 90,
  spot: SPOT,
  details: new Map(),
});
const moves = (more: Partial<Extract<Message, { kind: "moves" }>> = {}): Message => ({
  kind: "moves",
  bot: { id: 1, x: 0.5, y: 64, z: 0.5, yaw: 0, pitch: 0 },
  jumped: false,
  whole: true,
  leftOut: 0,
  gone: [],
  seen: [],
  moved: [],
  ...more,
});
const cells = (...pairs: [number, number][]) => ({
  cells: Uint16Array.from(pairs, ([cell]) => cell),
  codes: Uint16Array.from(pairs, ([, code]) => code),
});

/** A viewer and what tells it, after some messages it took. */
function told(...messages: Message[]): { viewer: Viewer; telling: Telling } {
  const viewer = new Viewer();
  const telling = new Telling();
  for (const message of messages) {
    expect(viewer.take(telling.tell(message))).toEqual({ ok: true, value: "following" });
  }
  return { viewer, telling };
}

/** Everything a viewer holds, for a comparison; its blocks as they'd be drawn. */
function held(viewer: Viewer): unknown {
  const sections = [];
  for (let x = -3; x <= 3; x += 1) {
    for (let z = -3; z <= 3; z += 1) {
      for (let y = -5; y <= 21; y += 1) {
        const section = viewer.section({ x, y, z });
        if (section !== undefined) {
          sections.push([x, y, z, structuredClone(section)]);
        }
      }
    }
  }
  return {
    sections,
    dimension: viewer.dimension,
    area: viewer.area,
    bot: viewer.bot,
    jumped: viewer.jumped,
    whole: viewer.whole,
    leftOut: viewer.leftOut,
    names: [...viewer.names],
    entities: [...viewer.entities.values()],
    blockEntities: viewer.blockEntities,
  };
}

describe("Viewer", () => {
  it("waits for a picture's beginning, whatever comes before it", () => {
    const viewer = new Viewer();
    const telling = new Telling();
    telling.tell(BEGIN);
    expect(viewer.take(telling.tell(NAMES))).toEqual({ ok: true, value: "waiting" });
    expect(viewer.take(Uint8Array.of(0))).toMatchObject({ ok: false });
    expect(viewer.standing).toBe("waiting");
  });

  it("has a mark for a place nobody can see into, which is no name and no air", () => {
    const { viewer } = told(BEGIN, NAMES, chunk(0, 0, HIDDEN), chunk(1, 0, MISSING), chunk(0, 1));
    expect(viewer.block(0, 0, 0)).toEqual({ kind: "hidden" });
    expect(viewer.block(16, 0, 0)).toEqual({ kind: "missing" });
    expect(viewer.block(0, 0, 16)).toEqual({ kind: "block", name: STONE });
    expect(viewer.block(0, 16, 16)).toEqual({ kind: "air" });
    expect(viewer.name(HIDDEN)).toBeUndefined();
  });

  it("is behind after a lost message, and ignores the rest until a picture begins", () => {
    const { viewer, telling } = told(BEGIN, NAMES);
    telling.tell(chunk(0, 0));
    expect(viewer.take(telling.tell(chunk(1, 0)))).toEqual({ ok: true, value: "behind" });
    expect(viewer.take(telling.tell(chunk(-1, 0)))).toEqual({ ok: true, value: "behind" });
    expect(viewer.hasChunks).toBe(false);
    expect(viewer.take(new Telling(2).tell(BEGIN))).toEqual({ ok: true, value: "following" });
  });

  it("is behind after another picture's message", () => {
    const { viewer } = told(BEGIN);
    const other = new Telling(2);
    other.tell(BEGIN);
    expect(viewer.take(other.tell(NAMES))).toEqual({ ok: true, value: "behind" });
  });

  it("goes on over the last place to the first", () => {
    const viewer = new Viewer();
    const at = (place: number, message: Message) => encode({ picture: 1, place, message });
    viewer.take(at(0xffff_ffff, BEGIN));
    expect(viewer.take(at(0, NAMES))).toEqual({ ok: true, value: "following" });
  });

  it("forgets a picture when the next begins, its names too", () => {
    const { viewer } = told(BEGIN, NAMES, chunk(0, 0), moves({ seen: [cow(1)] }));
    viewer.take(new Telling(2).tell(BEGIN));
    expect(held(viewer)).toEqual(held(told(BEGIN).viewer));
  });

  it("forgets a world on entering the next, and keeps the names", () => {
    const { viewer, telling } = told(BEGIN, NAMES, chunk(0, 0), moves({ seen: [cow(1)] }));
    viewer.take(telling.tell({ kind: "enter", dimension: DIMENSION, area: AREA }));
    expect(viewer.hasChunks).toBe(false);
    expect(viewer.entities.size).toBe(0);
    expect(viewer.bot).toBeUndefined();
    expect(viewer.take(telling.tell(chunk(0, 0))).ok).toBe(true);
  });

  it("keeps the chunks the area still holds, and none where its heights changed", () => {
    const moved = (area: Partial<Area>): boolean[] => {
      const { viewer, telling } = told(BEGIN, NAMES, chunk(1, 0), chunk(-1, 0));
      viewer.take(telling.tell({ kind: "area", area: { ...AREA, ...area } }));
      return [1, -1].map((x) => viewer.section({ x, y: 0, z: 0 }) !== undefined);
    };
    expect(moved({ center: { x: 1, z: 0 } })).toEqual([true, false]);
    expect(moved({ lowest: -3 })).toEqual([false, false]);
    expect(moved({ sections: 23 })).toEqual([false, false]);
  });

  it("changes single blocks, in a section that wasn't there too", () => {
    const { viewer, telling } = told(BEGIN, NAMES, chunk(0, 0));
    const change = (y: number, now: Section | ReturnType<typeof cells>): Message => ({
      kind: "changes",
      changes: [{ chunk: { x: 0, z: 0 }, y, now }],
    });
    viewer.take(telling.tell(change(0, cells([0, AIR], [4095, HIDDEN]))));
    viewer.take(telling.tell(change(1, cells([1, STONE_CODE]))));
    viewer.take(telling.tell(change(2, filled(MISSING))));
    expect([0, 1].map((x) => viewer.code(x, 0, 0))).toEqual([AIR, STONE_CODE]);
    expect(viewer.code(15, 15, 15)).toBe(HIDDEN);
    expect([0, 1, 2].map((x) => viewer.code(x, 16, 0))).toEqual([AIR, STONE_CODE, AIR]);
    expect(viewer.code(0, 32, 0)).toBe(MISSING);
  });

  it("moves an entity and keeps what it is", () => {
    const { viewer, telling } = told(BEGIN, NAMES, moves({ seen: [cow(1), cow(2)] }));
    const spot = { ...SPOT, x: 128 };
    viewer.take(telling.tell(moves({ gone: [2], moved: [{ id: 1, spot }] })));
    expect([...viewer.entities.values()]).toEqual([{ ...cow(1), spot }]);
  });

  const many = (from: number, count: number) =>
    Array.from({ length: count }, (_, n) => cow(from + n));
  const signs = (from: number, count: number) =>
    Array.from({ length: count }, (_, n) => ({
      at: { x: from + n, y: 0, z: 0 },
      kind: COW_CODE,
      details: new Map(),
    }));
  const blockEntities = (from: number, count: number, gone: number[] = []): Message => ({
    kind: "block_entities",
    leftOut: 9,
    gone: gone.map((x) => ({ x, y: 0, z: 0 })),
    seen: signs(from, count),
  });
  const filling = Array.from(
    { length: MAX_NAMES / 512 },
    (): Message => ({ kind: "names", names: Array.from({ length: 512 }, () => STONE) }),
  );
  const change = (x: number, y: number, now: Section | ReturnType<typeof cells>) => ({
    chunk: { x, z: 0 },
    y,
    now,
  });
  const UNKNOWN = COW_CODE + 1;

  // Each message begins with something that would change the picture, and ends with what it's
  // refused for: what was taken before the refusal would show.
  it.each<[string, Message[], Message, string]>([
    ["a name too many", filling, { kind: "names", names: [STONE] }, "name"],
    ["a chunk outside the area", [NAMES], chunk(2, 0), "chunk"],
    ["a chunk with a height that isn't shown", [NAMES], chunk(0, 0, STONE_CODE, 20), "chunk"],
    [
      "a chunk with a code without a name",
      [NAMES, chunk(0, 0)],
      {
        kind: "chunk",
        at: { x: 0, z: 0 },
        sections: [
          [0, filled(AIR)],
          [1, filled(UNKNOWN)],
        ],
      },
      "code",
    ],
    [
      "a change with a code without a name",
      [NAMES, chunk(0, 0)],
      {
        kind: "changes",
        changes: [change(0, 0, filled(AIR)), change(0, 1, cells([5, UNKNOWN]))],
      },
      "code",
    ],
    [
      "a change in a chunk that isn't there",
      [NAMES, chunk(0, 0)],
      { kind: "changes", changes: [change(0, 0, cells([5, AIR])), change(1, 0, filled(AIR))] },
      "section",
    ],
    [
      "a change at a height that isn't shown",
      [NAMES, chunk(0, 0)],
      { kind: "changes", changes: [change(0, 0, filled(AIR)), change(0, 20, filled(AIR))] },
      "section",
    ],
    [
      "an entity of a kind without a name",
      [NAMES, moves({ seen: [cow(1)] })],
      moves({ gone: [1], seen: [cow(2), { ...cow(3), kind: UNKNOWN }] }),
      "code",
    ],
    [
      "a move of an entity it doesn't know",
      [NAMES, moves({ seen: [cow(1)] })],
      moves({
        seen: [cow(2)],
        moved: [
          { id: 1, spot: { ...SPOT, x: 0 } },
          { id: 9, spot: SPOT },
        ],
      }),
      "entity",
    ],
    [
      "a move of an entity that goes with the same message",
      [NAMES, moves({ seen: [cow(1)] })],
      moves({ gone: [1], moved: [{ id: 1, spot: SPOT }] }),
      "entity",
    ],
    [
      "an entity too many",
      [NAMES, moves({ seen: many(0, MAX_ENTITIES) })],
      moves({ gone: [0], seen: many(MAX_ENTITIES, 2), leftOut: 4 }),
      "entity",
    ],
    [
      "a block entity of a kind without a name",
      [NAMES, blockEntities(0, 1)],
      {
        kind: "block_entities",
        leftOut: 1,
        gone: [{ x: 0, y: 0, z: 0 }],
        seen: [...signs(5, 1), { at: { x: 6, y: 0, z: 0 }, kind: UNKNOWN, details: new Map() }],
      },
      "code",
    ],
    [
      "a block entity too many",
      [NAMES, blockEntities(0, MAX_BLOCK_ENTITIES)],
      { ...blockEntities(MAX_BLOCK_ENTITIES, 2, [0]), leftOut: 1 } as Message,
      "block_entity",
    ],
  ])("refuses %s, and keeps all it had", (_, before, message, part) => {
    const { viewer, telling } = told(BEGIN, ...before);
    viewer.takeTouched();
    const had = held(viewer);
    expect(viewer.take(telling.tell(message))).toEqual({
      ok: false,
      error: { kind: "does_not_fit", part },
    });
    expect(viewer.standing).toBe("behind");
    expect(held(viewer)).toEqual(had);
    expect(viewer.takeTouched()).toEqual([]);
  });

  it("takes as many as its bounds allow, in the place of what goes", () => {
    const { viewer, telling } = told(
      BEGIN,
      NAMES,
      moves({ seen: many(0, MAX_ENTITIES) }),
      blockEntities(0, MAX_BLOCK_ENTITIES),
    );
    // One goes, one comes, and one that's there is told anew: none of it is too many.
    const fits = moves({ gone: [0, 0, 999], seen: [cow(600), cow(600), cow(1)] });
    expect(viewer.take(telling.tell(fits)).ok).toBe(true);
    expect(viewer.entities.size).toBe(MAX_ENTITIES);
    expect(viewer.take(telling.tell(blockEntities(MAX_BLOCK_ENTITIES, 1, [0]))).ok).toBe(true);
    expect(viewer.blockEntities.length).toBe(MAX_BLOCK_ENTITIES);
  });

  it("whatever it's told: a refusal changes nothing, and the bounds hold", () => {
    const random = new Random(21);
    for (let round = 0; round < 60; round += 1) {
      const { viewer, telling } = told(BEGIN, NAMES);
      for (let n = 0; n < 25; n += 1) {
        const had = held(viewer);
        const taken = viewer.take(telling.tell(someMessage(random, UNKNOWN + random.below(2))));
        if (!taken.ok) {
          expect(held(viewer)).toEqual(had);
          expect(viewer.standing).toBe("behind");
          break;
        }
        expect(viewer.entities.size).toBeLessThanOrEqual(MAX_ENTITIES);
      }
    }
  });

  describe("what may look different", () => {
    const touched = (viewer: Viewer) => viewer.takeTouched().map(sectionKey).sort();

    it("is a chunk's whole height and the chunks beside it", () => {
      const { viewer, telling } = told(BEGIN, NAMES);
      touched(viewer);
      viewer.take(telling.tell(chunk(0, 0)));
      const columns = new Set(touched(viewer).map((key) => key.replace(/,-?\d+,/, " ")));
      expect([...columns].sort()).toEqual(["-1 0", "0 -1", "0 0", "0 1", "1 0"]);
      viewer.take(telling.tell({ kind: "chunks_gone", gone: [{ x: 0, z: 0 }] }));
      expect(touched(viewer).length).toBe(5 * 24);
      viewer.take(telling.tell({ kind: "chunks_gone", gone: [{ x: 0, z: 0 }] }));
      expect(touched(viewer)).toEqual([]);
    });

    it.each([
      ["in the middle", 0x777, []],
      ["at the lowest corner", 0, ["-1,0,0", "0,-1,0", "0,0,-1"]],
      ["at the highest corner", CELLS - 1, ["0,0,1", "0,1,0", "1,0,0"]],
    ])("is a changed block's section, and for one %s its neighbours", (_, cell, beside) => {
      const { viewer, telling } = told(BEGIN, NAMES, chunk(0, 0));
      touched(viewer);
      const now = cells([cell, AIR]);
      viewer.take(telling.tell({ kind: "changes", changes: [change(0, 0, now)] }));
      expect(touched(viewer)).toEqual([...beside, "0,0,0"].sort());
    });
  });

  it("reads a picture's messages by their places alone, whatever number it has", () => {
    const read = decode(encode({ picture: 5, place: 77, message: BEGIN }));
    const viewer = new Viewer();
    expect(read.ok && viewer.apply(read.value)).toBeUndefined();
    expect(viewer.take(encode({ picture: 5, place: 78, message: NAMES }))).toEqual({
      ok: true,
      value: "following",
    });
  });
});
