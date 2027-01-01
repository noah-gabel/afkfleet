import { describe, expect, it } from "vitest";

import { AIR, HIDDEN, MARKS, WHOLE_WITHIN } from "../form/caps";
import type { Message } from "../form/message";
import { SPOT_GROUND, SPOT_HIDDEN, SPOT_MISSING, SPOT_WALL, spotAt } from "../map/raster";
import { UNKNOWN, UNSEEN } from "../mesh/quads";
import { MAX_STATES } from "../pack/pack";
import { farm } from "../testing/farm";
import { MADE_UP, packFor, WITHOUT_A_JAR } from "../testing/packs";
import { bounds, type Quad, quadsOf } from "../testing/quads";
import { Random } from "../testing/random";
import { there } from "../testing/there";
import { CUBE, type MadeUpWorld, movesOf, tellWorld } from "../testing/world";
import { Telling } from "../testing/writer";
import { Core } from "./core";
import type { FromCore, MadeSection, Scene } from "./protocol";

/** A page that keeps what a core tells it, as the real one does. */
class Page {
  now = 0;
  readonly heard: FromCore[] = [];
  /** The made sections by their picture's number. */
  readonly turns = new Map<number, Map<string, MadeSection>>();
  shown = -1;
  readonly core: Core;
  constructor(most?: number, pictures = 2048) {
    const send = (message: FromCore) => {
      this.heard.push(message);
      if (message.kind === "sections") {
        const sections = this.turns.get(message.turn) ?? new Map<string, MadeSection>();
        this.turns.set(message.turn, sections);
        // In the order of `Eyes.sections`: what goes first, then what's made.
        for (const key of message.gone) {
          expect(sections.delete(key), `${key} went, and was never there`).toBe(true);
        }
        for (const one of message.made) {
          sections.set(one.key, one);
        }
      } else if (message.kind === "show") {
        this.shown = message.turn;
      }
    };
    this.core = new Core({ now: () => this.now, send }, { pictures }, most);
  }
  take(...messages: Uint8Array[]): void {
    for (const bytes of messages) {
      this.core.handle({ kind: "message", bytes: bytes.slice() });
    }
  }
  work(): void {
    while (this.core.work(this.now)) {
      // One section a slice: the clock stands still, and every slice is over at once.
    }
  }
  dress(bytes: Uint8Array | null): void {
    this.core.handle({ kind: "pack", bytes: bytes?.slice() ?? null });
  }
  last<K extends FromCore["kind"]>(kind: K): Extract<FromCore, { kind: K }> | undefined {
    const backwards = [...this.heard].reverse();
    return backwards.find((one): one is Extract<FromCore, { kind: K }> => one.kind === kind);
  }
  count(kind: FromCore["kind"]): number {
    return this.heard.filter((one) => one.kind === kind).length;
  }
  get sections(): ReadonlyMap<string, MadeSection> {
    return this.turns.get(this.shown) ?? new Map();
  }
  /** Every face that's shown, at its place in the world. */
  get faces(): readonly { quad: Quad; low: readonly number[] }[] {
    return [...this.sections.values()].flatMap(({ x, y, z, solid, blended }) =>
      [...quadsOf(solid), ...quadsOf(blended)].map((quad) => ({
        quad,
        low: bounds(quad)[0].map((part, axis) => part + ([x, y, z][axis] ?? 0) * 16),
      })),
    );
  }
  get scene(): Scene | undefined {
    return this.last("scene")?.scene;
  }
  get standing(): string | undefined {
    return this.last("standing")?.picture.kind;
  }
}

/** A flat world of stone with its top at 15, one chunk to every side. */
function plain(more: Partial<MadeUpWorld> = {}): MadeUpWorld {
  return {
    dimension: "minecraft:overworld",
    lowest: 0,
    sections: 2,
    center: { x: 0, z: 0 },
    radius: 1,
    names: [
      { text: "minecraft:stone", outline: [CUBE] },
      { text: "minecraft:cow", outline: [] },
    ],
    state: (_, y) => (y < 16 ? "minecraft:stone" : "air"),
    bot: { id: 1, x: 8, y: 16, z: 8, yaw: 0, pitch: 0 },
    entities: [],
    blockEntities: [],
    ...more,
  };
}

/** The messages of a world the bot gets into while its picture is told. */
function enterWorld(world: MadeUpWorld, telling: Telling): Uint8Array[] {
  const tell = (message: Message) =>
    telling.tell(message.kind === "begin" ? { ...message, kind: "enter" } : message);
  return tellWorld(world, { tell } as unknown as Telling, MARKS);
}

const change = (y: number, cells: [number, number][]): Message => ({
  kind: "changes",
  changes: [
    {
      chunk: { x: 0, z: 0 },
      y,
      now: {
        cells: Uint16Array.from(cells, ([cell]) => cell),
        codes: Uint16Array.from(cells, ([, code]) => code),
      },
    },
  ],
});

describe("Core", () => {
  it("waits at first, and says so", () => {
    const page = new Page();
    page.work();
    expect(page.heard).toEqual([
      {
        kind: "standing",
        picture: { kind: "waiting" },
        leftOut: { entities: 0, blockEntities: 0, sections: 0 },
      },
    ]);
  });

  it("makes the first picture's sections as they come, the bot's first, and a map and a scene", () => {
    const page = new Page();
    page.take(...tellWorld(plain(), new Telling(), MARKS));
    expect(page.core.work(0)).toBe(true);
    expect([...page.sections.keys()]).toEqual(["0,0,0"]);
    page.work();
    expect(page.standing).toBe("current");
    // The ground is one side a section, and nothing of the rock below it.
    expect(page.sections.size).toBe(9);
    expect(page.faces.every(({ quad }) => quad.side === 1)).toBe(true);
    expect(page.last("map")?.map).toMatchObject({ x: -16, z: -16, size: 48 });
    expect(page.scene).toMatchObject({ world: "minecraft:overworld", jumped: true, entities: [] });
  });

  it("never shows a chunk that isn't there as air", () => {
    const page = new Page();
    page.take(...tellWorld(plain({ without: [[1, 0]] }), new Telling(), MARKS));
    page.work();
    const borders = page.faces.filter(({ quad }) => quad.picture === UNKNOWN);
    // From the north, the west and the south, as high as the open air is.
    expect(borders.map(({ low }) => low.join()).sort()).toEqual(
      ["16,16,0", "16,16,16", "16,16,0"].sort(),
    );
    expect(spotAt(there(page.last("map")).map, 20, 5)?.spot).toBe(SPOT_MISSING);
    expect(spotAt(there(page.last("map")).map, 5, 5)?.spot).toBe(SPOT_GROUND);
  });

  it("makes only what may look different anew after a change", () => {
    const page = new Page();
    const telling = new Telling();
    page.take(...tellWorld(plain(), telling, MARKS));
    page.work();
    const before = page.heard.length;
    // The block at 5, 15, 5 goes: what was under it and beside it is told with it.
    const at = (x: number, y: number, z: number) => (y << 8) | (z << 4) | x;
    page.take(
      telling.tell(
        change(0, [
          [at(5, 14, 5), MARKS],
          [at(5, 15, 4), MARKS],
          [at(4, 15, 5), MARKS],
          [at(5, 15, 5), AIR],
          [at(6, 15, 5), MARKS],
          [at(5, 15, 6), MARKS],
        ]),
      ),
    );
    page.work();
    const made = page.heard.slice(before).filter((one) => one.kind === "sections");
    expect(made.flatMap((one) => one.made.map(({ key }) => key))).toEqual(["0,0,0"]);
    const hole = page.faces.filter(({ low }) => low[1] === 14 || low[1] === 15);
    expect(hole.length).toBe(5);
    expect(page.faces.some(({ quad }) => quad.picture === UNSEEN)).toBe(false);
  });

  it("shows a hidden block that came to lie open as one nobody has told yet", () => {
    const page = new Page();
    const telling = new Telling();
    page.take(...tellWorld(plain(), telling, MARKS));
    page.take(telling.tell(change(0, [[(15 << 8) | (5 << 4) | 5, AIR]])));
    page.work();
    expect(page.faces.filter(({ quad }) => quad.picture === UNSEEN).length).toBe(1);
    expect(spotAt(there(page.last("map")).map, 5, 5)?.spot).toBe(SPOT_HIDDEN);
  });

  it("lets a section go that has nothing to show any more", () => {
    const page = new Page();
    const telling = new Telling();
    page.take(...tellWorld(plain(), telling, MARKS));
    page.work();
    page.take(telling.tell({ kind: "chunks_gone", gone: [{ x: 1, z: 1 }] }));
    page.work();
    expect(page.sections.has("1,0,1")).toBe(false);
    expect(page.sections.size).toBeGreaterThan(8);
  });

  it("keeps the old picture whole until all of the next is made, and then has no more of it", () => {
    const page = new Page();
    page.take(...tellWorld(plain(), new Telling(1), MARKS));
    page.work();
    const old = page.sections;
    const moved = plain({
      bot: { ...plain().bot, x: 1 },
      state: (_, y) => (y < 9 ? "minecraft:stone" : "air"),
    });
    const messages = tellWorld(moved, new Telling(2), MARKS);
    page.take(...messages.slice(0, -1));
    page.work();
    expect(page.standing).toBe("renewing");
    expect(page.sections).toBe(old);
    expect(page.scene?.bot.x).toBe(8);
    page.take(...messages.slice(-1));
    page.core.work(0);
    // All of it was told, and not all is made: the page still shows the old one, and says so.
    expect([page.sections, page.standing, page.scene?.bot.x]).toEqual([old, "renewing", 8]);
    page.work();
    expect(page.standing).toBe("current");
    expect(page.scene?.bot.x).toBe(1);
    expect(page.faces.every(({ low }) => low[1] === 9)).toBe(true);
  });

  it("drops the old world at once when the bot enters another", () => {
    const page = new Page();
    const telling = new Telling();
    page.take(...tellWorld(plain(), telling, MARKS));
    page.work();
    const area = { center: { x: 9, z: 9 }, radius: 1, lowest: 0, sections: 2 } as const;
    const dimension = { name: "minecraft:the_end", lowest: 0, sections: 16 };
    page.take(telling.tell({ kind: "enter", dimension, area }));
    expect(page.sections.size).toBe(0);
    expect(page.standing).toBe("building");
  });

  it("keeps the picture behind a loss", () => {
    const page = new Page();
    const telling = new Telling();
    page.take(...tellWorld(plain(), telling, MARKS));
    page.work();
    telling.tell(change(0, [[0, AIR]]));
    page.take(telling.tell(change(0, [[1, AIR]])));
    page.work();
    expect(page.standing).toBe("behind");
    expect(page.sections.size).toBe(9);
  });

  it("measures its half minute with the clock it's given", () => {
    const page = new Page();
    page.take(...tellWorld(plain(), new Telling(1), MARKS));
    page.work();
    const next = new Telling(2);
    const messages = tellWorld(plain(), next, MARKS);
    page.take(...messages.slice(0, -1));
    page.now = WHOLE_WITHIN;
    page.take(next.tell({ kind: "skipped" }));
    page.work();
    expect(page.shown).toBe(2);
  });

  describe("textures", () => {
    it("sends no more pictures than the graphics card takes", () => {
      const page = new Page(undefined, 4);
      page.take(...tellWorld(plain(), new Telling(), MARKS));
      page.dress(packFor(page.last("names")?.names ?? []));
      page.work();
      // The pack has nine.
      expect(page.last("textures")).toMatchObject({ textures: "shown", count: 4 });
      expect(page.last("textures")?.pixels).toEqual(
        packFor(page.last("names")?.names ?? []).slice(-9 * 1024, -5 * 1024),
      );
    });

    it("never takes a pack for the list of names it asked with for another list", () => {
      const page = new Page();
      // No game has so many names: after such a picture the list begins anew.
      const names = [
        { text: "minecraft:grass_block[snowy=false]", outline: [CUBE] },
        ...Array.from({ length: MAX_STATES / 2 }, (_, n) => ({
          text: `example:b${n}`,
          outline: [],
        })),
      ];
      const state = (_: number, y: number) =>
        y < 16 ? "minecraft:grass_block[snowy=false]" : "air";
      page.take(...tellWorld(plain({ names, state }), new Telling(1), MARKS));
      page.work();
      const old = page.last("names")?.names ?? [];
      page.take(...tellWorld(plain(), new Telling(2), MARKS));
      page.dress(packFor(old));
      page.work();
      expect(page.shown).toBe(2);
      // It's asked for the new names, and until that's answered stone has no grass's picture.
      expect(page.count("textures")).toBe(0);
      expect(page.faces.every(({ quad }) => quad.picture === -1)).toBe(true);
      expect(page.last("names")?.names).toEqual(["minecraft:stone", "minecraft:cow"]);
      page.dress(packFor(page.last("names")?.names ?? []));
      page.work();
      expect(page.last("textures")?.textures).toBe("shown");
      expect(page.faces.every(({ quad }) => quad.picture === 0)).toBe(true);
    });

    it("asks again for another jar while an answer is on its way, which then counts for nothing", () => {
      const page = new Page();
      page.take(...tellWorld(plain(), new Telling(), MARKS));
      const names = page.last("names")?.names ?? [];
      page.core.handle({ kind: "ask_again" });
      // One question at a time: the first answer ends the first question.
      expect(page.count("names")).toBe(1);
      page.dress(packFor(names, WITHOUT_A_JAR));
      expect(page.count("textures")).toBe(0);
      expect(page.count("names")).toBe(2);
      page.dress(packFor(names));
      expect(page.last("textures")).toMatchObject({ textures: "shown", count: 9 });
      expect(page.count("names")).toBe(2);
    });

    it("asks for all names once, and for the longer list when more came meanwhile", () => {
      const page = new Page();
      const telling = new Telling();
      page.take(...tellWorld(plain(), telling, MARKS));
      expect(page.count("names")).toBe(1);
      expect(page.last("names")?.names).toEqual(["minecraft:stone", "minecraft:cow"]);
      const names = [{ text: "minecraft:glass", outline: [CUBE] }];
      page.take(telling.tell({ kind: "names", names }), telling.tell({ kind: "names", names }));
      expect(page.count("names")).toBe(1);
      page.dress(packFor(["minecraft:stone", "minecraft:cow"]));
      expect(page.count("names")).toBe(2);
      expect(page.last("names")?.names).toEqual([
        "minecraft:stone",
        "minecraft:cow",
        "minecraft:glass",
      ]);
      page.dress(packFor(page.last("names")?.names ?? []));
      expect(page.count("names")).toBe(2);
    });

    it("draws flat until the pack comes, and then with its pictures, in place", () => {
      const page = new Page();
      page.take(...tellWorld(plain(), new Telling(), MARKS));
      page.work();
      expect(page.faces.every(({ quad }) => quad.picture === -1)).toBe(true);
      page.dress(packFor(page.last("names")?.names ?? []));
      page.work();
      expect(page.last("textures")).toMatchObject({ textures: "shown", count: 9 });
      expect(page.faces.every(({ quad }) => quad.picture === 0)).toBe(true);
      expect(page.count("show")).toBe(1);
    });

    it("keeps the pack for the next picture, which has its textures from the first moment", () => {
      const page = new Page();
      page.take(...tellWorld(plain(), new Telling(1), MARKS));
      page.dress(packFor(page.last("names")?.names ?? []));
      page.work();
      const names = [...plain().names].reverse();
      page.take(...tellWorld(plain({ names }), new Telling(2), MARKS));
      page.work();
      expect(page.count("names")).toBe(1);
      expect(page.shown).toBe(2);
      expect(page.faces.every(({ quad }) => quad.picture === 0)).toBe(true);
    });

    it("makes only the sections anew whose blocks the longer pack is for", () => {
      const page = new Page();
      const telling = new Telling();
      page.take(...tellWorld(plain(), telling, MARKS));
      page.dress(packFor(page.last("names")?.names ?? []));
      page.take(
        telling.tell({ kind: "names", names: [{ text: "minecraft:glass", outline: [CUBE] }] }),
        telling.tell(change(1, [[(5 << 8) | 0x55, MARKS + 2]])),
      );
      page.work();
      const before = page.heard.length;
      page.dress(packFor(page.last("names")?.names ?? []));
      page.work();
      const made = page.heard
        .slice(before)
        .flatMap((one) => (one.kind === "sections" ? one.made : []));
      expect(made.map(({ key }) => key)).toEqual(["0,1,0"]);
      expect(quadsOf(made[0]?.blended ?? new Int16Array()).length).toBe(6);
    });

    it.each([
      ["a pack it can't read", MADE_UP.slice(0, 64), "refused"],
      ["a pack for other names", MADE_UP, "refused"],
      ["no pack", null, "none"],
    ])("goes on without textures after %s, and says so", (_, bytes, textures) => {
      const page = new Page();
      page.take(...tellWorld(plain(), new Telling(), MARKS));
      page.dress(bytes);
      page.work();
      expect(page.last("textures")).toMatchObject({ textures, count: 0 });
      expect(page.sections.size).toBe(9);
      expect(page.count("names")).toBe(1);
    });

    it("turns to another jar's pack all at once: no face is ever shown with a wrong picture", () => {
      const page = new Page();
      page.take(...tellWorld(plain(), new Telling(), MARKS));
      const names = page.last("names")?.names ?? [];
      page.dress(packFor(names));
      page.work();
      page.core.handle({ kind: "ask_again" });
      expect(page.count("names")).toBe(2);
      const old = page.sections;
      page.dress(packFor(names, WITHOUT_A_JAR));
      // Its pictures come with the faces that are made for them, never before.
      expect(page.last("textures")?.count).toBe(9);
      page.core.work(0);
      expect(page.sections).toBe(old);
      page.work();
      expect(page.last("textures")?.count).toBe(0);
      const kinds = page.heard.map(({ kind }) => kind);
      expect(kinds.lastIndexOf("textures")).toBe(kinds.lastIndexOf("show") - 1);
      expect(page.sections.size).toBe(9);
      expect(page.faces.every(({ quad }) => quad.picture === -1)).toBe(true);
    });
  });

  describe("entities", () => {
    it("are told without the bot, and without one nobody could see", () => {
      const page = new Page();
      page.take(...tellWorld(farm(MARKS), new Telling(), MARKS));
      page.work();
      const named = page.scene?.entities.map(({ id, kind, name }) => [id, kind, name]);
      expect(named).toEqual([
        [2, "minecraft:player", "AfkBot2"],
        [3, "minecraft:cow", "Bessie ❤"],
        [4, "minecraft:cow", ""],
        [5, "minecraft:cow", ""],
        [6, "minecraft:item", ""],
      ]);
      expect(page.scene?.entities[1]).toMatchObject({ x: -2.5, y: 64, z: 15.5, yaw: 168.75 });
    });

    it("come once their chunk is there, without a word about them", () => {
      const page = new Page();
      const telling = new Telling();
      const world = farm(MARKS);
      const messages = tellWorld({ ...world, without: [[0, 1]] }, telling, MARKS);
      page.take(...messages);
      page.work();
      expect(page.scene?.entities.map(({ id }) => id)).toEqual([2, 3, 5, 6]);
      const moves = page.scene?.moves;
      const chunk = tellWorld(world, new Telling(), MARKS).find(
        (bytes) => bytes[0] === 5 && bytes[9] === 0 && bytes[10] === 2,
      );
      const renumbered = chunk?.slice() ?? new Uint8Array();
      renumbered.set(telling.tell({ kind: "skipped" }).slice(1, 9), 1);
      page.take(renumbered);
      page.work();
      expect(page.scene?.entities.map(({ id }) => id)).toEqual([2, 3, 4, 5, 6]);
      expect(page.scene?.moves).toBe(moves);
      // The map came a moment after them, and they're on it all the same.
      expect(page.scene?.entities.every(({ open }) => open === "sky")).toBe(true);
    });

    it("count a message of positions, so that the view glides only when something moved", () => {
      const page = new Page();
      const telling = new Telling();
      page.take(...tellWorld(plain(), telling, MARKS));
      page.work();
      const first = page.scene?.moves ?? 0;
      page.take(telling.tell(movesOf(plain(), { jumped: false })));
      page.work();
      expect(page.scene).toMatchObject({ moves: first + 1, jumped: false });
    });
  });

  describe("the bot's eyes", () => {
    const at = (x: number, y: number, z: number) => {
      const page = new Page();
      const world = farm(MARKS);
      page.take(...tellWorld({ ...world, bot: { ...world.bot, x, y, z } }, new Telling(), MARKS));
      page.work();
      page.dress(packFor(page.last("names")?.names ?? []));
      page.work();
      return page.scene;
    };

    it.each([
      ["in the open", 0.5, 64, 1.5, undefined],
      ["over the highest block there is", 0.5, 200, 1.5, undefined],
      ["in a block it can see", 8.5, 62, 1.5, "block"],
      ["in rock nobody can see into", 8.5, 50, 1.5, "block"],
      ["behind a window's glass", 4.5, 64, 0.5, undefined],
      ["where nothing is known", 200, 64, 0.5, "unknown"],
    ])("are %s", (_, x, y, z, covered) => {
      expect(at(x, y, z)).toMatchObject({ eyes: 1.62, covered });
    });

    it.each([
      [1.8, 1.62],
      [1.5, 1.27],
      [0.6, 0.4],
      [0, 1.62],
    ])("are as high as a player's that's %s blocks tall", (tall, eyes) => {
      const page = new Page();
      const world = farm(MARKS);
      const [own, ...others] = world.entities;
      const entities = [{ ...there(own), height: Math.round(tall * 64) }, ...others];
      page.take(...tellWorld({ ...world, entities }, new Telling(), MARKS));
      page.work();
      expect(page.scene?.eyes).toBe(eyes);
    });
  });

  it("draws less far when it's told to, as if the picture ended there", () => {
    const page = new Page();
    page.take(...tellWorld(farm(MARKS), new Telling(), MARKS));
    page.work();
    const chunks = () =>
      Math.max(
        ...[...page.sections.values()].map(({ x, z }) => Math.max(Math.abs(x), Math.abs(z))),
      );
    expect(chunks()).toBe(2);
    page.core.handle({ kind: "reach", chunks: 1 });
    page.work();
    expect(chunks()).toBe(1);
    expect(page.last("map")?.map.size).toBe(48);
    expect(page.scene?.area.radius).toBe(1);
    // Nothing is said of what's past it, neither that it's missing nor that it's air.
    const edge = page.faces.filter(({ quad }) => quad.picture === UNKNOWN);
    expect(edge).toEqual([]);
    page.core.handle({ kind: "reach", chunks: 2 });
    page.work();
    expect(chunks()).toBe(2);
    expect(page.standing).toBe("current");
  });

  it("is behind once its stream was given back, and keeps what it shows until the next", () => {
    const page = new Page();
    page.core.handle({ kind: "left" });
    expect(page.standing).toBe("waiting");
    page.take(...tellWorld(plain(), new Telling(), MARKS));
    page.work();
    const before = page.faces.length;
    page.core.handle({ kind: "left" });
    expect(page.standing).toBe("behind");
    expect(page.faces).toHaveLength(before);
    page.take(...tellWorld(plain(), new Telling(2), MARKS));
    page.work();
    expect(page.standing).toBe("current");
  });

  it("tells of someone who stands over the highest block there is", () => {
    const page = new Page();
    const world = farm(MARKS);
    const [, other] = world.entities;
    const above = { ...there(other), spot: { ...there(other).spot, y: 200 * 64 } };
    page.take(...tellWorld({ ...world, entities: [above] }, new Telling(), MARKS));
    page.work();
    expect(page.scene?.entities.map(({ id }) => id)).toEqual([2]);
  });

  describe("the map", () => {
    it("shows the hut's floor under its roof, its walls, and the trees from above", () => {
      const page = new Page();
      page.take(...tellWorld(farm(MARKS), new Telling(), MARKS));
      page.work();
      const at = (x: number, z: number) => spotAt(there(page.last("map")).map, x, z);
      expect(at(1, 1)).toEqual({ spot: SPOT_GROUND, height: 63 });
      expect(at(4, 2)).toEqual({ spot: SPOT_WALL, height: 65 });
      expect(at(-20, 0)).toEqual({ spot: SPOT_GROUND, height: 70 });
      // Whoever is in the rock isn't on it, and neither is anyone past a door from under the roof.
      expect(page.scene?.entities.map(({ id, open }) => [id, open])).toEqual([
        [2, "sky"],
        [3, "sky"],
        [4, "sky"],
        [5, "sky"],
        [6, "sky"],
      ]);
    });

    it("shows nothing of a closed cave under the bot's field, nor who is in it, told or not", () => {
      const cave = (x: number, y: number, z: number) =>
        y > 2 && y < 7 && Math.abs(x - 8) < 6 && Math.abs(z - 8) < 6;
      const world = plain({
        names: [
          { text: "minecraft:stone", outline: [CUBE] },
          { text: "minecraft:diamond_ore", outline: [CUBE] },
          { text: "minecraft:cow", outline: [] },
        ],
        state: (x, y, z) => {
          if (y > 15 || cave(x, y, z)) return "air";
          return y === 15 ? "minecraft:stone" : "minecraft:diamond_ore";
        },
        tellsAll: true,
      });
      const [, , cow] = farm(MARKS).entities;
      const spot = (y: number) => ({ ...there(cow).spot, x: 8 * 64, y: y * 64, z: 8 * 64 });
      const entities = [
        { ...there(cow), id: 7, kind: MARKS + 2, spot: spot(3) },
        { ...there(cow), id: 8, kind: MARKS + 2, spot: spot(16) },
      ];
      const page = new Page();
      page.take(...tellWorld({ ...world, entities }, new Telling(), MARKS));
      page.work();
      const { map } = there(page.last("map"));
      expect(new Set(map.heights)).toEqual(new Set([15]));
      expect(new Set(map.spots)).toEqual(new Set([SPOT_GROUND]));
      expect(page.scene?.entities.map(({ id, open }) => [id, open])).toEqual([
        [7, undefined],
        [8, "sky"],
      ]);
    });

    it("is made anew when the bot's height changes, and not when it only walks", () => {
      const page = new Page();
      const telling = new Telling();
      page.take(...tellWorld(plain(), telling, MARKS));
      page.work();
      const maps = page.count("map");
      const bot = plain().bot;
      page.take(telling.tell(movesOf({ bot: { ...bot, x: 3 }, entities: [] })));
      page.work();
      expect(page.count("map")).toBe(maps);
      page.take(telling.tell(movesOf({ bot: { ...bot, y: 19 }, entities: [] })));
      page.work();
      expect(page.count("map")).toBe(maps + 1);
    });

    it("is another world's at once, before anyone is told of who's in it", () => {
      const page = new Page();
      const telling = new Telling();
      page.take(...tellWorld(plain(), telling, MARKS));
      page.work();
      const maps = page.count("map");
      const [, other] = farm(MARKS).entities;
      // In the last world that place was under the sky; here it's in a hall of its own.
      const hall = (y: number) => y > 2 && y < 7;
      const spot = { ...there(other).spot, x: 512, y: 192, z: 512 };
      const world = plain({
        dimension: "minecraft:the_end",
        state: (_, y) => (y > 15 || hall(y) ? "air" : "minecraft:stone"),
        entities: [{ ...there(other), kind: MARKS + 1, spot }],
        tellsAll: true,
      });
      page.take(...enterWorld(world, telling));
      page.core.work(0);
      expect(page.count("map")).toBe(maps + 1);
      expect(page.scene?.entities.map(({ open }) => open)).toEqual([undefined]);
    });

    it("is made anew when the bot goes under a roof and out again", () => {
      const page = new Page();
      const telling = new Telling();
      const world = farm(MARKS);
      page.take(...tellWorld(world, telling, MARKS));
      page.work();
      const spots = [0, 1, 2].map((_, n) => {
        const z = [3.5, 8.5, 2.5][n] ?? 0;
        page.take(telling.tell(movesOf({ bot: { ...world.bot, z }, entities: [] })));
        page.work();
        return spotAt(there(page.last("map")).map, 1, 1)?.height;
      });
      expect(spots).toEqual([63, 68, 63]);
      expect(page.count("map")).toBe(3);
    });
  });

  describe("a world with more faces than a picture may have", () => {
    /** Every other block: each shows all its sides. */
    const board = (high: number) =>
      plain({
        sections: 1,
        state: (x, y, z) => ((x + y + z) & 1 && y < high ? "minecraft:stone" : "air"),
      });

    it("shows what's farthest as not known, says how much, and ends", () => {
      const page = new Page(40_000);
      page.take(...tellWorld(board(16), new Telling(), MARKS));
      page.work();
      const { leftOut } = page.last("standing") ?? {};
      expect(leftOut?.sections).toBeGreaterThan(3);
      expect(page.sections.has("0,0,0")).toBe(true);
      const quads = [...page.sections.values()].reduce(
        (sum, { solid }) => sum + solid.length / 32,
        0,
      );
      expect(quads).toBeLessThanOrEqual(40_000);
      expect(page.faces.some(({ quad }) => quad.picture === UNKNOWN)).toBe(true);
    });

    /** How far each section is from the bot, the left-out ones and the ones that are shown. */
    const farOf = (page: Page, { x, y, z }: MadeUpWorld["bot"], area: number) => {
      const far = { shown: [] as number[], leftOut: [] as number[] };
      for (let cx = -area; cx <= area; cx += 1) {
        for (let cz = -area; cz <= area; cz += 1) {
          const shown = page.sections.has(`${cx},0,${cz}`);
          const way = (cx * 16 + 8 - x) ** 2 + (8 - y) ** 2 + (cz * 16 + 8 - z) ** 2;
          far[shown ? "shown" : "leftOut"].push(way);
        }
      }
      return far;
    };

    /** Makes everything anew, which changes nothing if all of it was up to date. */
    const upToDate = (page: Page) => {
      const before = new Map(page.sections);
      page.core.handle({ kind: "reach", chunks: 2 });
      page.work();
      expect([...page.sections.keys()].sort()).toEqual([...before.keys()].sort());
      for (const [key, { solid }] of page.sections) {
        // By hand: `toEqual` takes seconds for so many numbers.
        const was = before.get(key)?.solid;
        expect(solid.length, key).toBe(was?.length);
        expect(
          solid.findIndex((number, n) => number !== was?.[n]),
          key,
        ).toBe(-1);
      }
    };

    it("lets none go for another that's as near", () => {
      const page = new Page(40_000);
      page.take(...tellWorld(board(16), new Telling(), MARKS));
      page.work();
      // The four beside the bot's are all as near, and not all of them have room.
      const gone = page.heard.flatMap((one) => (one.kind === "sections" ? one.gone : []));
      expect(gone).toEqual([]);
      upToDate(page);
    });

    it("leaves out the farthest when one beside the bot is made anew, never that one", () => {
      const page = new Page(40_000);
      const telling = new Telling();
      page.take(...tellWorld(board(16), telling, MARKS));
      page.work();
      const first = [...page.sections.keys()];
      // All beside the bot goes, so that there's room for a farther one; and then it comes back.
      page.take(telling.tell({ kind: "chunk", at: { x: 0, z: 0 }, sections: [] }));
      page.work();
      expect([...page.sections.keys()].filter((key) => !first.includes(key))).not.toEqual([]);
      const cells = Array.from({ length: 4096 }, (_, cell): [number, number] => [cell, MARKS]);
      const odd = ([cell]: [number, number]) => ((cell >> 8) + (cell >> 4) + cell) & 1;
      page.take(telling.tell(change(0, cells.filter(odd))));
      page.work();
      const { shown, leftOut } = farOf(page, board(16).bot, 1);
      expect(Math.max(...shown)).toBeLessThanOrEqual(Math.min(...leftOut));
      expect(page.sections.has("0,0,0")).toBe(true);
      upToDate(page);
    });

    it("shows what the bot walks to, and leaves out what it walks away from", () => {
      const page = new Page(40_000);
      const telling = new Telling();
      const world = board(16);
      page.take(...tellWorld(world, telling, MARKS));
      page.work();
      for (const [x, z] of [
        [-8, -8],
        [24, -8],
        [24, 24],
        [-15, 31],
      ] as const) {
        const bot = { ...world.bot, x, z };
        page.take(telling.tell(movesOf({ bot, entities: [] })));
        page.work();
        const { shown, leftOut } = farOf(page, bot, 1);
        expect(shown.length).toBeGreaterThan(2);
        expect(Math.max(...shown)).toBeLessThanOrEqual(Math.min(...leftOut));
        expect(page.last("standing")?.leftOut.sections).toBe(leftOut.length);
        upToDate(page);
      }
    });

    /** Every other block of a chunk's lowest section, or none but the first. */
    const filled = (x: number, z: number, full: boolean) => {
      const cells = Array.from({ length: 4096 }, (_, cell) => cell);
      const odd = (cell: number) => ((cell >> 8) + (cell >> 4) + cell) & 1;
      const codes = cells.map((cell) => ((full ? odd(cell) : cell === 0) ? MARKS : AIR));
      const now = { cells: Uint16Array.from(cells), codes: Uint16Array.from(codes) };
      return { chunk: { x, z }, y: 0, now };
    };

    it("tells of none that came and went in one turn of work", () => {
      // Beside the bot's stands N; M is farther, and Z, beside N, the farthest. M grows, so that Z
      // goes; then N borders on something unknown and grows, so that M goes.
      const [n, m, z] = ["1,0,0", "-1,0,0", "1,0,1"];
      const state = (x: number, y: number, z: number) => {
        const [cx, cz] = [x >> 4, z >> 4];
        const full = (cx === 1 && cz >= 0) || (cx === 0 && cz === 0);
        const only = x === -16 && y === 0 && z === 0;
        return only || (full && (x + y + z) & 1) ? "minecraft:stone" : "air";
      };
      const world = plain({ sections: 1, state, bot: { ...plain().bot, x: 9 } });
      const grows: Message = { kind: "changes", changes: [filled(-1, 0, true)] };
      const open = (most?: number) => {
        const page = new Page(most);
        const telling = new Telling();
        page.take(...tellWorld(world, telling, MARKS));
        page.work();
        expect([...page.sections.keys()].sort()).toEqual([m, "0,0,0", n, z].sort());
        page.take(telling.tell(grows));
        return page;
      };
      const roomy = open();
      roomy.work();
      const faces = (key: string) => there(roomy.sections.get(key)).solid.length / 32;
      // Room for all of it but the farthest, and for no face more.
      const page = open(faces(n) + faces(m) + faces("0,0,0"));
      const before = page.count("sections");
      page.core.work(1);
      expect(page.count("sections")).toBe(before + 1);
      const shown = ["0,0,0", n, m, z].map((key) => page.sections.has(key));
      expect(shown).toEqual([true, true, false, false]);
      expect(page.last("standing")?.leftOut.sections).toBe(2);
    });

    it("tries what it left out again only when the agent told something more", () => {
      const page = new Page(40_000);
      const telling = new Telling();
      page.take(...tellWorld(board(16), telling, MARKS));
      page.work();
      page.take(telling.tell({ kind: "changes", changes: [filled(0, 0, false)] }));
      page.work();
      const around = [...page.sections.keys()].filter((key) => key !== "0,0,0");
      expect(around).toHaveLength(3);
      const shown = () => around.filter((key) => page.sections.has(key)).length;
      // The bot's is full again, and the three beside it are nearly empty from now on. One goes for
      // the bot's all the same: who goes is settled by what's shown, so that it always ends.
      const changes = around.map((key) => {
        const [x = 0, , z = 0] = key.split(",").map(Number);
        return filled(x, z, false);
      });
      page.take(telling.tell({ kind: "changes", changes: [filled(0, 0, true), ...changes] }));
      page.work();
      expect([page.sections.has("0,0,0"), shown()]).toEqual([true, 2]);
      page.take(telling.tell(movesOf({ bot: { ...board(16).bot, yaw: 9 }, entities: [] })));
      page.work();
      expect([page.sections.has("0,0,0"), shown()]).toEqual([true, 3]);
    });

    it("holds its bound and ends, whatever changes and wherever the bot goes", () => {
      const random = new Random(7);
      const page = new Page(20_000);
      const telling = new Telling();
      const world = board(16);
      page.take(...tellWorld(world, telling, MARKS));
      page.work();
      for (let n = 0; n < 40; n += 1) {
        if (random.chance(0.5)) {
          const bot = { ...world.bot, x: random.from(-16, 31), z: random.from(-16, 31) };
          page.take(telling.tell(movesOf({ bot, entities: [] })));
        } else {
          const code = random.chance(0.5) ? AIR : MARKS;
          const cells = new Map(
            Array.from({ length: random.from(1, 900) }, () => [random.below(4096), code] as const),
          );
          const chunk = { x: random.from(-1, 1), z: random.from(-1, 1) };
          const sorted = [...cells].sort(([one], [other]) => one - other);
          const now = {
            cells: Uint16Array.from(sorted, ([cell]) => cell),
            codes: Uint16Array.from(sorted, ([, one]) => one),
          };
          page.take(telling.tell({ kind: "changes", changes: [{ chunk, y: 0, now }] }));
        }
        let slices = 0;
        // Now one section a turn, now all at once.
        const until = random.chance(0.5) ? 0 : 1;
        while (page.core.work(until) && slices < 500) {
          slices += 1;
        }
        expect(slices).toBeLessThan(500);
        const quads = [...page.sections.values()].reduce(
          (sum, { solid }) => sum + solid.length / 32,
          0,
        );
        expect(quads).toBeLessThanOrEqual(20_000);
        const empty = page.last("standing")?.leftOut.sections ?? 0;
        expect(page.sections.size + empty).toBe(9);
      }
      expect(page.standing).toBe("current");
    });

    it("shows it once there's room again", () => {
      const page = new Page(40_000);
      const telling = new Telling();
      page.take(...tellWorld(board(16), telling, MARKS));
      page.work();
      const empty = { kind: "one", code: AIR } as const;
      for (const [x, z] of [
        [0, 0],
        [1, 0],
        [0, 1],
        [-1, 0],
        [0, -1],
        [1, 1],
        [1, -1],
      ] as const) {
        page.take(telling.tell({ kind: "chunk", at: { x, z }, sections: [[0, empty]] }));
      }
      page.take(telling.tell({ kind: "chunks_gone", gone: [] }));
      page.work();
      page.take(telling.tell({ kind: "chunk", at: { x: 0, z: 0 }, sections: [] }));
      page.work();
      expect(page.last("standing")?.leftOut.sections).toBe(0);
      expect(page.faces.some(({ quad }) => quad.picture === UNKNOWN)).toBe(false);
    });
  });

  it("makes the map alone where no faces are drawn", () => {
    const page = new Page(undefined, 0);
    page.take(...tellWorld(plain(), new Telling(), MARKS));
    page.work();
    expect(page.count("sections")).toBe(0);
    expect(page.standing).toBe("current");
    expect(spotAt(there(page.last("map")).map, 5, 5)?.spot).toBe(SPOT_GROUND);
  });

  it("draws hidden rock where a shaft's wall wasn't told, and never air", () => {
    const page = new Page();
    const world = farm(MARKS);
    page.take(...tellWorld(world, new Telling(), MARKS));
    page.work();
    expect(page.faces.some(({ quad }) => quad.picture === UNSEEN)).toBe(false);
    expect(HIDDEN).toBe(2);
  });
});
