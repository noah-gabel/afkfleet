// The golden files tell this reader what they tell Rust's: the same story as
// `crates/fleet-core/src/live_view/tests/golden.rs`.
import { describe, expect, it } from "vitest";

import { GOLDEN, GOLDEN_MARKS, STORY } from "../testing/golden";
import { MARKS } from "./caps";
import { type Seen, Viewer } from "./viewer";

const FOLLOWING = { ok: true, value: "following" };

/** A viewer that took the first `count` messages. */
function having(count: number): Viewer {
  const viewer = new Viewer(GOLDEN_MARKS);
  for (const [name, bytes] of STORY.slice(0, count)) {
    expect(viewer.take(bytes), name).toEqual(FOLLOWING);
  }
  return viewer;
}

function golden(name: string): Uint8Array {
  const bytes = GOLDEN.get(name);
  if (bytes === undefined) {
    throw new Error(`there's no golden file ${name}`);
  }
  return bytes;
}

const said = (seen: Seen) => (seen.kind === "block" ? seen.name.text : seen.kind);
const names = (viewer: Viewer) =>
  [...viewer.entities.values()]
    .map(({ id, name }) => [id, name] as const)
    .sort(([one], [next]) => one - next);

const STAIRS = "minecraft:oak_stairs[facing=east,half=bottom,shape=straight,waterlogged=false]";

describe("the golden files", () => {
  it("are all here, and the numbered ones are twelve", () => {
    expect(STORY.length).toBe(12);
    expect(GOLDEN.size).toBeGreaterThanOrEqual(18);
  });

  it("were written with the marks this reader has, or with the ones named for them", () => {
    // Red once the form's "hidden" is merged: `GOLDEN_MARKS` goes then, and this test with it.
    const first = having(3).section({ x: 0, y: -4, z: 0 });
    const lowest = first?.kind === "one" ? first.code : undefined;
    expect(lowest).toBe(GOLDEN_MARKS);
    expect(GOLDEN_MARKS).toBeLessThan(MARKS);
  });

  it("tell blocks, and what's air, missing and outside", () => {
    const viewer = having(4);
    const at = (x: number, y: number, z: number) => said(viewer.block(x, y, z));
    expect(viewer.dimension).toEqual({ name: "minecraft:overworld", lowest: -4, sections: 24 });
    expect(at(7, -60, 7)).toBe("minecraft:stone");
    expect(at(7, 64, 0)).toBe(STAIRS);
    expect(at(7, 64, 1)).toBe("air");
    expect(at(3, 65, 2)).toBe("missing");
    expect([0, 1, 2].map((x) => at(x, 80, 0))).toEqual(["minecraft:stone", "air", "missing"]);
    expect(at(7, 100, 7)).toBe("air");
    expect(at(16, 100, 7)).toBe("missing");
    expect(at(7, 400, 7)).toBe("missing");
  });

  it("tell the bot and the entities, their names cleaned", () => {
    const viewer = having(4);
    expect([viewer.jumped, viewer.whole, viewer.leftOut.entities]).toEqual([true, true, 300]);
    expect(names(viewer)).toEqual([
      [-7, ""],
      [1234, "Bessie ❤"],
    ]);
  });

  it("tell changes, single ones and whole sections", () => {
    const viewer = having(6);
    const at = (x: number, y: number, z: number) => said(viewer.block(x, y, z));
    expect([0, 1, 2].map((x) => at(x, 64, 0))).toEqual(["air", "missing", STAIRS]);
    expect(at(15, 79, 15)).toBe("minecraft:stone");
    expect(at(7, 100, 7)).toBe("minecraft:stone");
    expect(viewer.blockEntities.length).toBe(2);
  });

  it("tell what moved, and go on over a later release's message", () => {
    const viewer = having(10);
    expect(said(viewer.block(7, -60, 7))).toBe("minecraft:stone");
    expect(viewer.jumped).toBe(false);
    expect(viewer.bot).toMatchObject({ x: 20.5, y: 64, z: 8.25 });
    expect(names(viewer).map(([id]) => id)).toEqual([-7]);
    expect(viewer.blockEntities.length).toBe(1);
    expect(viewer.leftOut).toEqual({ entities: 0, blockEntities: 5 });
  });

  it("tell that a chunk went, which is missing then, and that the bot is elsewhere", () => {
    expect(said(having(11).block(7, 100, 7))).toBe("missing");
    const elsewhere = having(12);
    expect(elsewhere.dimension?.name).toBe("minecraft:the_nether");
    expect([elsewhere.entities.size, elsewhere.bot]).toEqual([0, undefined]);
  });

  it.each([
    ["bad-other-version", 1, { kind: "other_version", version: 2 }],
    ["bad-cut-short", 1, { kind: "cut_short" }],
    ["bad-code", 2, { kind: "does_not_fit", part: "code" }],
  ])("%s is refused, and leaves the viewer behind", (name, before, error) => {
    const viewer = having(before);
    expect(viewer.take(golden(name))).toEqual({ ok: false, error });
    expect(viewer.standing).toBe("behind");
  });

  it("no bad file is read, and no odd one is refused", () => {
    for (const [name, bytes] of GOLDEN) {
      const viewer = having(name === "bad-code" || name === "bad-cut-short" ? 2 : 1);
      const taken = viewer.take(bytes);
      if (name.startsWith("bad-")) {
        expect(taken.ok, name).toBe(false);
      } else if (name.startsWith("odd-")) {
        expect(taken.ok, name).toBe(true);
      }
    }
  });

  it("a state's odd name is one nobody can draw, and the next is read", () => {
    const viewer = having(1);
    expect(viewer.take(golden("odd-state-name"))).toEqual(FOLLOWING);
    expect(viewer.names.map(({ text }) => text)).toEqual(["", "minecraft:stone"]);
  });

  it("an entity's odd name is cleaned again here", () => {
    const viewer = having(3);
    expect(viewer.take(golden("odd-entity-names"))).toEqual(FOLLOWING);
    expect(names(viewer).map(([, name]) => name)).toEqual(["Bessie", ""]);
  });

  it("a dimension's odd name is an unknown one", () => {
    const viewer = having(11);
    expect(viewer.take(golden("odd-dimension"))).toEqual(FOLLOWING);
    expect(viewer.dimension?.name).toBe("minecraft:unknown");
  });
});
