// What an agent hides (ADR-0076, F10): every place that no way leads to from the bot and that has
// no open sky over it, a closed cave as well as rock. The pictures are the same with and without
// it: nothing that's hidden covers what one sees, and nothing says that there is a cave.
import { describe, expect, it } from "vitest";

import { MARKS } from "../form/caps";
import type { Entity } from "../form/message";
import { SPOT_GROUND, SPOT_HIDDEN, SPOT_MISSING, spotAt } from "../map/raster";
import { UNSEEN } from "../mesh/quads";
import { FARM_NAMES } from "../testing/farm";
import { packFor } from "../testing/packs";
import { Page } from "../testing/page";
import { Random } from "../testing/random";
import { there } from "../testing/there";
import { changesOf, type MadeUpWorld, movesOf, tellWorld } from "../testing/world";
import { Telling } from "../testing/writer";

const STONE = "minecraft:stone";
const GRASS = "minecraft:grass_block[snowy=false]";
const SLAB = "minecraft:oak_slab[type=bottom,waterlogged=true]";
const GLASS = "minecraft:glass";
const LAVA = "minecraft:lava[level=0]";
const LEAVES = "minecraft:oak_leaves[distance=1,persistent=false,waterlogged=false]";

type Place = readonly [number, number, number];
/** A block in every place from one corner to the other. */
type Box = readonly [from: Place, to: Place, state: string];

const COW = MARKS + FARM_NAMES.findIndex(({ text }) => text === "minecraft:cow");
const cow = (id: number, [x, y, z]: Place): Entity => ({
  id,
  kind: COW,
  name: "",
  width: 58,
  height: 90,
  spot: { x: x * 64 + 32, y: y * 64, z: z * 64 + 32, body: 0, head: 0, pitch: 0 },
  details: new Map(),
});

/** Two sections of rock with air from 20 on, and boxes in it, the last one on top. */
function worldOf(boxes: readonly Box[], [x, y, z]: Place, cows: readonly Place[]): MadeUpWorld {
  const has = ([a, b]: Box, at: Place) =>
    at.every((part, axis) => part >= (a[axis] ?? 0) && part <= (b[axis] ?? 0));
  const last = [...boxes].reverse();
  return {
    dimension: "minecraft:overworld",
    lowest: 0,
    sections: 2,
    center: { x: 0, z: 0 },
    radius: 1,
    names: FARM_NAMES,
    state: (...at) => last.find((box) => has(box, at))?.[2] ?? (at[1] < 20 ? STONE : "air"),
    bot: { id: 1, x: x + 0.5, y, z: z + 0.5, yaw: 0, pitch: 0 },
    entities: cows.map((at, n) => cow(n + 2, at)),
    blockEntities: [],
  };
}

/** The page of whoever opens the view on a world, with the bot's eyes or with the map alone. */
function shown(world: MadeUpWorld, telling = new Telling(), mapAlone = false): Page {
  const page = mapAlone ? new Page(undefined, 0) : new Page();
  page.take(...tellWorld(world, telling));
  page.work();
  page.dress(packFor(page.last("names")?.names ?? []));
  page.work();
  return page;
}

/** The map, and who's on it. */
function onMap(page: Page) {
  const { map } = there(page.last("map"));
  const on = page.scene?.entities.filter(({ open }) => open !== undefined);
  return { ...map, on: on?.map(({ id, open }) => [id, open]) };
}

/** The places in which a face says that nobody can see on. */
const unseen = (page: Page) =>
  page.faces.filter(({ quad }) => quad.picture === UNSEEN).map(({ low }) => low);

/** A field at 20 with all that hides something under it, or doesn't. */
const FIELD: readonly Box[] = [
  [[-16, 19, -16], [31, 19, 31], GRASS],
  // A hill with a cave, whose mouth is in the field.
  [[-16, 20, -16], [-8, 25, 31], STONE],
  [[-14, 20, 0], [-8, 22, 3], "air"],
  // A shaft, and a hall at its side.
  [[20, 8, 20], [20, 19, 20], "air"],
  [[21, 8, 18], [28, 11, 24], "air"],
  [[25, 7, 21], [25, 7, 21], "minecraft:bell"],
  // A closed hall, which is the bot's or nobody's.
  [[0, 4, 0], [8, 8, 8], "air"],
  [[3, 4, 3], [3, 4, 3], "minecraft:chest[facing=north]"],
  // A house with a roof of slabs, one of glass, and a tree.
  [[12, 20, 0], [18, 24, 6], STONE],
  [[13, 20, 1], [17, 23, 5], "air"],
  [[12, 24, 0], [18, 24, 6], SLAB],
  [[22, 20, 0], [28, 24, 6], STONE],
  [[23, 20, 1], [27, 23, 5], "air"],
  [[22, 24, 0], [28, 24, 6], GLASS],
  [[10, 20, 14], [10, 24, 14], "minecraft:oak_log[axis=y]"],
  [[8, 23, 12], [12, 25, 16], LEAVES],
];
const WHO: readonly Place[] = [
  [5, 20, 10],
  [-12, 20, 2],
  [25, 8, 20],
  [6, 4, 6],
  [14, 20, 3],
  [25, 20, 3],
];

describe("what an agent hides", () => {
  it.each<[string, Place]>([
    ["on the field", [4, 20, 10]],
    ["in a closed hall under it", [1, 4, 1]],
    ["in the hall beside the shaft", [26, 8, 22]],
    ["in the cave with a mouth", [-13, 20, 1]],
    ["in the house of slabs", [14, 20, 2]],
    ["in the house of glass", [24, 20, 2]],
  ])("leaves no mark on the map of a bot %s, which is the one of the whole world", (_, at) => {
    const world = worldOf(FIELD, at, WHO);
    const map = onMap(shown(world));
    expect(map.spots).not.toContain(SPOT_HIDDEN);
    expect(map.spots).not.toContain(SPOT_MISSING);
    expect(map).toEqual(onMap(shown({ ...world, tellsAll: true })));
  });

  it("gives no cave away: the map is the same where there is none", () => {
    // All that's open below the field but the shaft, which one sees from above.
    const isCave = ([, [, top], state]: Box) => top < 20 && state !== GRASS;
    const solid = [...FIELD.filter((box) => !isCave(box)), ...FIELD.filter(([[x]]) => x === 20)];
    const at: Place = [4, 20, 10];
    expect(onMap(shown(worldOf(FIELD, at, [])))).toEqual(onMap(shown(worldOf(solid, at, []))));
  });

  it("is never beside anything a bot could see: no face says so around one", () => {
    expect(unseen(shown(worldOf(FIELD, [4, 20, 10], [])))).toEqual([]);
    // From its closed hall it sees that hall alone. Of the field's caves it's told the mouths.
    const inHall = unseen(shown(worldOf(FIELD, [1, 4, 1], [])));
    expect(inHall.filter(([x = 0, y = 0]) => x >= -1 && x < 12 && y < 20)).toEqual([]);
    expect(inHall).not.toEqual([]);
  });

  it("shows at a lava lake's bank alone, whose rock an agent can't tell", () => {
    // Lava lies in a hall's floor, up to its wall. The lava ends a little below the block's top.
    const world = worldOf(
      [
        [[0, 4, 0], [8, 7, 8], "air"],
        [[0, 3, 0], [2, 3, 8], LAVA],
      ],
      [6, 4, 4],
      [],
    );
    const places = unseen(shown(world));
    expect(places).not.toEqual([]);
    expect(places.every(([x = 0, y = 0]) => x <= 3 && y >= 2.99 && y < 4)).toBe(true);
    expect(onMap(shown(world))).toEqual(onMap(shown({ ...world, tellsAll: true })));
  });

  it("changes nothing on the map, whatever the world and wherever the bot is", () => {
    const random = new Random(11);
    const names = FARM_NAMES.slice(0, -4).map(({ text }) => text);
    const states = ["air", "air", "air", LAVA, LAVA, ...names];
    const place = (): Place => [random.from(-16, 31), random.from(0, 31), random.from(-16, 31)];
    const box = ([x, y, z]: Place, size: number): Box => {
      const to = [x, y, z].map((part) => part + random.from(0, size)) as unknown as Place;
      return [[x, y, z], to, random.pick(states)];
    };
    const inHall: number[] = [];
    for (let n = 0; n < 24; n += 1) {
      // The bot stands anywhere, or in a hall in the rock with all sorts of things in it; and
      // others stand wherever one has room for its feet and its head.
      const at: Place = n % 2 === 0 ? place() : [random.from(0, 15), random.from(3, 12), 8];
      const [x, y, z] = at;
      const near = (): Place => [
        x + random.from(-8, 8),
        y + random.from(-2, 3),
        z + random.from(-8, 8),
      ];
      const hall: readonly Box[] = [
        [[x - 8, y - 1, z - 8], [x + 8, y + 3, z + 8], "air"],
        ...Array.from({ length: 40 }, () => box(near(), 3)),
      ];
      const all: readonly Box[] = [
        ...Array.from({ length: n % 2 === 0 ? 60 : 20 }, () => box(place(), 9)),
        ...(n % 2 === 0 ? [] : hall),
        [at, at, "air"],
      ];
      const made = worldOf(all, at, []);
      const known = new Map<number, string | undefined>();
      const state: MadeUpWorld["state"] = (...where) => {
        const key = where.reduce((sum, part) => sum * 64 + part + 16, 0);
        if (!known.has(key)) {
          known.set(key, made.state(...where));
        }
        return known.get(key);
      };
      const others = [
        ...Array.from({ length: 100 }, place),
        ...Array.from({ length: 60 }, near),
      ].filter(([ox, oy, oz]) => [oy, oy + 1].every((high) => state(ox, high, oz) === "air"));
      const world = { ...worldOf(all, at, others), state };
      const map = onMap(shown(world, new Telling(), true));
      const whole = onMap(shown({ ...world, tellsAll: true }, new Telling(), true));
      expect(map, `world ${n}`).toEqual(whole);
      if (map.on?.some(([, open]) => open === "space")) {
        inHall.push(n);
      }
    }
    // Under the sky the map is easy: in many of them it showed a hall, with somebody in it.
    expect(inHall.length).toBeGreaterThan(8);
  });

  it.each([
    ["its feet", 20, 3.5, true],
    ["its head alone", 17, 3.5, true],
    ["nothing of it", 15, 3.5, false],
    ["nothing that the agent asks for", 15, 5, false],
  ])("leaves out nobody who has %s in the open", (_, y, tall, isThere) => {
    // In the field's rock, which is told down to 19.
    const wither = { ...cow(2, [5, y, 10]), height: tall * 64 };
    const page = shown({ ...worldOf(FIELD, [4, 20, 10], []), entities: [wither] });
    expect(page.scene?.entities.map(({ id }) => id)).toEqual(isThere ? [2] : []);
  });

  it("comes to a hall once its way is closed, and nothing of that is to be seen", () => {
    // The bot's room, a way out of it, and a hall behind that.
    const open: readonly Box[] = [
      [[0, 4, 0], [5, 7, 5], "air"],
      [[6, 4, 2], [6, 5, 2], "air"],
      [[7, 4, 0], [14, 7, 5], "air"],
    ];
    const wall: Box = [[6, 4, 2], [6, 5, 2], STONE];
    const at: Place = [1, 4, 1];
    const before = worldOf(open, at, [[10, 4, 3]]);
    const closed = worldOf([...open, wall], at, []);
    const telling = new Telling();
    const page = shown(before, telling);
    const height = (x: number, z: number) => spotAt(there(page.last("map")).map, x, z)?.height;
    expect([height(1, 1), height(10, 3)]).toEqual([3, 3]);
    const first = onMap(page);

    // The wall is told at once, and five seconds later what's behind it is hidden.
    const all = { ...closed, tellsAll: true };
    page.take(telling.tell(changesOf({ ...before, tellsAll: true }, all)));
    page.take(telling.tell(movesOf(closed, { jumped: false, gone: [2] })));
    page.work();
    const walled = onMap(page);
    expect([height(1, 1), height(10, 3)]).toEqual([3, 19]);
    expect(unseen(page)).toEqual([]);
    page.take(telling.tell(changesOf(all, closed)));
    page.work();
    expect(onMap(page)).toEqual(walled);
    expect(unseen(page)).toEqual([]);

    // Open again, all of it comes back with the one change.
    page.take(telling.tell(changesOf(closed, before)));
    page.take(telling.tell(movesOf(before, { jumped: false })));
    page.work();
    expect(onMap(page)).toEqual(first);
  });

  it("ends the bot's space at lava, as the agent does", () => {
    // Two rooms with lava in the way from one to the other.
    const world = worldOf(
      [
        [[0, 4, 0], [5, 7, 5], "air"],
        [[6, 4, 2], [6, 5, 2], LAVA],
        [[7, 4, 0], [14, 7, 5], "air"],
      ],
      [1, 4, 1],
      [],
    );
    for (const tellsAll of [false, true]) {
      const page = shown({ ...world, tellsAll });
      const spot = (x: number, z: number) => spotAt(there(page.last("map")).map, x, z);
      expect(spot(1, 1)).toEqual({ spot: SPOT_GROUND, height: 3 });
      expect(spot(10, 2)).toEqual({ spot: SPOT_GROUND, height: 19 });
    }
  });
});
