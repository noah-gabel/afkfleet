import { describe, expect, it } from "vitest";

import type { Scene, SceneEntity } from "./core/protocol";
import type { Rest } from "./rest";
import { shapeOf } from "./shapes";
import { AT_FIRST, isLive, isWatched, type LiveViewState, needsPicture } from "./state";
import {
  calledOf,
  eyesNotice,
  howDrawn,
  nobodyNear,
  noticeOf,
  shortened,
  standsAt,
  swapTo,
  wayOf,
  whoIsNear,
} from "./texts";

const COW: SceneEntity = {
  id: 2,
  kind: "minecraft:cow",
  name: "",
  x: 0,
  y: 64,
  z: 5,
  width: 1,
  height: 1,
  yaw: 0,
  open: "sky",
};
const scene = (entities: SceneEntity[], yaw = 0): Scene => ({
  moves: 1,
  world: "minecraft:the_nether",
  area: { center: { x: 0, z: 0 }, radius: 2, lowest: 0, sections: 16 },
  bot: { id: 1, x: 0.5, y: 64, z: -0.5, yaw, pitch: 40 },
  eyes: 1.62,
  covered: undefined,
  jumped: false,
  entities,
});
const state = (more: Partial<LiveViewState>): LiveViewState => ({ ...AT_FIRST, ...more });

describe("the view's words", () => {
  it.each([
    [0, "south"],
    [90, "west"],
    [180, "north"],
    [-90, "east"],
    [-45, "south-east"],
    [350, "south"],
    [765, "south-west"],
  ])("know where a yaw of %s looks", (yaw, way) => {
    expect(wayOf(yaw)).toBe(way);
  });

  it("say where the bot stands and where it looks", () => {
    expect(standsAt(scene([], 90), "AfkBot1")).toBe(
      "AfkBot1 stands at 0, 64, -1 in the nether and looks west and down.",
    );
  });

  describe("about who is near", () => {
    // The bot stands at 0.5, 64, -0.5 and looks south, unless a test turns it.
    const where = (x: number, y: number, z: number, yaw = 0) =>
      whoIsNear(scene([{ ...COW, x, y, z }], yaw)).near[0]?.where;

    it.each([
      [0.5, 64, 5.5, 0, "6 blocks ahead of it"],
      [0.5, 64, -6.5, 0, "6 blocks behind it"],
      // Who looks south has the west on their right.
      [-5.5, 64, -0.5, 0, "6 blocks to its right"],
      [6.5, 64, -0.5, 0, "6 blocks to its left"],
      [6.5, 64, -0.5, -90, "6 blocks ahead of it"],
      [6.5, 64, -0.5, 725, "6 blocks to its left"],
      [0.5, 64, 0.5, 0, "1 block ahead of it"],
      [1.5, 70, -0.5, 0, "6 blocks over it"],
      [1.5, 58, -0.5, 0, "6 blocks under it"],
      [0.6, 64, -0.5, 0, "right where it stands"],
    ])("say where %s, %s, %s is for one who looks to %s", (x, y, z, yaw, said) => {
      expect(where(x, y, z, yaw)).toBe(said);
    });

    it("name players first, four at most, and count the others", () => {
      const player = { ...COW, id: 9, name: "AfkBot2", kind: "minecraft:player", z: -20 };
      const cows = Array.from({ length: 9 }, (_, n) => ({ ...COW, id: 20 + n, z: n }));
      const { near, more } = whoIsNear(scene([...cows, player]));
      expect(near.map(({ called }) => called)).toEqual(["AfkBot2", "Cow", "Cow", "Cow"]);
      expect(near[0]).toMatchObject({ named: true, what: "player" });
      expect(near[1]).toMatchObject({ named: false, what: undefined });
      expect(more).toBe(6);
    });

    it("leave out who is farther than 32 blocks, and what's nobody", () => {
      const all = [
        { ...COW, x: 0.5, z: 31.5 },
        { ...COW, id: 3, x: 0.5, z: 31.6 },
        { ...COW, id: 4, kind: "minecraft:item" },
        { ...COW, id: 5, kind: "minecraft:armor_stand", name: "Shop" },
        // Nobody knows what it is: to say that nobody is there would be a guess.
        { ...COW, id: 6, kind: "" },
      ];
      const { near, more } = whoIsNear(scene(all));
      expect(near.map(({ id, called }) => [id, called])).toEqual([
        [6, "Something"],
        [2, "Cow"],
      ]);
      expect(more).toBe(0);
      expect(nobodyNear("AfkBot1")).toBe("AfkBot1 sees nobody within 32 blocks.");
    });

    it("cut a name at 32 letters", () => {
      const { near } = whoIsNear(scene([{ ...COW, name: "x".repeat(99) }]));
      expect(near[0]?.called).toHaveLength(32);
    });
  });

  it("call someone by their name, and otherwise by what they are", () => {
    expect(calledOf({ name: "Bessie", kind: "minecraft:cow" })).toBe("Bessie");
    expect(calledOf({ name: "", kind: "minecraft:iron_golem" })).toBe("Iron golem");
    expect(calledOf({ name: "", kind: "" })).toBe("Something");
  });

  it("cut a name that's too long between two characters", () => {
    expect(shortened("x".repeat(32))).toBe("x".repeat(32));
    expect(shortened("🐮".repeat(33))).toBe(`${"🐮".repeat(31)}…`);
  });

  it("have a notice for every state but the one in which all is well", () => {
    const kinds = ["waiting", "building", "behind", "renewing", "silent", "stopped"] as const;
    const told = kinds.map((kind) => noticeOf(state({ picture: { kind } })));
    expect(new Set(told).size).toBe(kinds.length);
    expect(told).not.toContain(undefined);
    expect(noticeOf(state({ picture: { kind: "other_version", version: 9 } }))).toMatch(/version/);
    expect(noticeOf(state({ picture: { kind: "current" } }))).toBeUndefined();
    expect(eyesNotice(state({ eyes: "lost" }), "AfkBot1")).toMatch(/map goes on/);
    expect(eyesNotice(state({ eyes: "covered" }), "AfkBot1")).toMatch(/^AfkBot1's head is in a/);
    expect(eyesNotice(state({ eyes: "shown" }), "AfkBot1")).toBeUndefined();
  });

  it("say how it's drawn, and nothing where all is there", () => {
    const leftOut = { entities: 3, blockEntities: 0, sections: 2 };
    expect(howDrawn(state({ leftOut }), "AfkBot1")).toBe(
      "Not shown: 3 farther creatures and things and some of the farther blocks.",
    );
    expect(howDrawn(state({ eyes: "unavailable" }), "AfkBot1")).toBe(
      "This PC can't draw what AfkBot1 sees, so the map has the whole room.",
    );
    expect(howDrawn(state({ slow: true }), "AfkBot1")).toMatch(/draws slowly, .* 16 blocks around/);
    expect(howDrawn(AT_FIRST, "AfkBot1")).toBe("");
  });

  it("name the picture that gets large", () => {
    expect([swapTo("map", "AfkBot1"), swapTo("eyes", "AfkBot1")]).toEqual([
      "Map: make it large",
      "Eyes: make what AfkBot1 sees large",
    ]);
  });
});

describe("shapeOf", () => {
  it.each([
    ["minecraft:player", "player", "player", true],
    ["minecraft:zombie", "hurts", "hurts", true],
    ["minecraft:wither_skeleton", "hurts", "hurts", true],
    ["minecraft:cow", "creature", "creature", true],
    ["minecraft:villager", "creature", "creature", true],
    ["minecraft:iron_golem", "creature", "creature", true],
    ["example:dragonfly", "creature", "creature", true],
    ["", "creature", "creature", true],
    ["minecraft:armor_stand", "stand", "stand", false],
    // It looks like a player, and is none.
    ["minecraft:mannequin", "stand", "stand", false],
    ["minecraft:item", "thing", undefined, false],
    ["minecraft:spectral_arrow", "thing", undefined, false],
    ["minecraft:wither_skull", "thing", undefined, false],
    ["minecraft:oak_chest_boat", "thing", undefined, false],
    ["minecraft:hopper_minecart", "thing", undefined, false],
    ["minecraft:glow_item_frame", "thing", undefined, false],
  ])("has a tone, a sign and maybe a label for %j", (kind, tone, sign, labelled) => {
    expect(shapeOf(kind)).toEqual({ kind: "box", tone, sign, labelled });
  });
});

describe("what a state asks of its holder", () => {
  const KINDS = ["waiting", "building", "current", "behind", "renewing", "silent"] as const;
  const where = (holds: (state: LiveViewState) => boolean, rest: Rest = { kind: "none" }) =>
    KINDS.filter((kind) => holds(state({ picture: { kind }, rest })));

  it("is a picture where there's none or it can't be followed, while somebody watches", () => {
    expect(where(needsPicture)).toEqual(["waiting", "behind"]);
    expect(where(needsPicture, { kind: "asks", endsAt: 1 })).toEqual(["waiting", "behind"]);
    expect(where(needsPicture, { kind: "paused" })).toEqual([]);
    expect(where(needsPicture, { kind: "ended" })).toEqual([]);
  });

  it("is its place on the machine while it's watched, and no longer", () => {
    expect(where(isWatched)).toEqual(KINDS);
    expect(where(isWatched, { kind: "paused" })).toEqual([]);
  });

  it("is to say that it's live only while all is there and the agent is heard", () => {
    expect(where(isLive)).toEqual(["current"]);
    expect(where(isLive, { kind: "ended" })).toEqual([]);
  });
});
